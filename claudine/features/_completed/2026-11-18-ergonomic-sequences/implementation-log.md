---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/features/2026-11-18-ergonomic-sequences/spec.md
plan: claudine/features/2026-11-18-ergonomic-sequences/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/args.txt
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/notes.md
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/notes.md
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/seq.yaml
- claudine/cli/tests/l1/dry_run_body_sections.rs
- claudine/cli/tests/l1/dry_run_body_source.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_dropped_optionals.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/cli/tests/l1/error_guards/sequence-scope-allow.toml
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
- claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_exclusive_executable.snap
- claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_exclusive_executable.snap
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/document_class.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/sequence.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/sequence/declarations.rs
- claudine/lib/src/composition/sequence/declarations/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/model.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/reserved.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/tests/l1/diagnostic_detail_conformance.rs
- claudine/lib/tests/l1/main.rs
- claudine/lib/tests/l1/schema_key_parity.rs
- claudine/lib/tests/l1/task_grammar.rs
- claudine/registration/sequence.yaml
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/compose/expression/call_binding/translate.rs
- darkmatter/lib/src/markdown/schemas/about.rs
- darkmatter/lib/tests/l1/meta_schema_phase3.rs
- simplified-schema/lib/generated/shipped.json
- simplified-schema/lib/src/lib.rs
- simplified-schema/lib/src/resolve.rs
- simplified-schema/lib/src/resolve/recursive.rs
- simplified-schema/lib/src/schema/export.rs
- simplified-schema/lib/src/shipped/registry.rs
- simplified-schema/lib/src/simplified/convert.rs
- simplified-schema/lib/src/simplified/grammar.rs
- simplified-schema/lib/src/simplified/mod.rs
- simplified-schema/lib/src/simplified/narrowing.rs
- simplified-schema/lib/src/simplified/serialize.rs
- simplified-schema/lib/src/simplified/types.rs
- simplified-schema/lib/src/validate.rs
- simplified-schema/lib/tests/l1/isolated_constraint.rs
- simplified-schema/lib/tests/l1/main.rs
docs_updated_during_phase_1:
- claudine/docs/cli/sequence.md
- claudine/docs/topics/flow-control/sequences.md
- simplified-schema/docs/topics/language/objects-and-named-types.md
- simplified-schema/docs/topics/language/types.md
- simplified-schema/docs/topics/language/unions.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/claudine/cli-reference.md
- .claude/skills/claudine/module-map.md
- .claude/skills/claudine/SKILL.md
- .claude/skills/simplified-schema/SKILL.md
- claudine/docs/use-skills/use-claudine/sequences.md
packages:
- simplified-schema
- darkmatter
- claudine
- claudine-cli
- darkmatter-lsp
- darkmatter-cli
- sniff
decisions-for-review:
  - |-
    I added an extra error code, `composition.task_target_invalid`. It is
    for a `compose:`, `inline-compose:` or `prompt:` target that is not a plain
    file reference, for example one with a top-level `->` offset or `::`
    operator. The spec lists six new codes and does not name one for this. The
    repository rule forbids a catch-all code, and reusing
    `composition.operation_mismatch` would mix up "this file is the wrong kind
    of document" with "this reference is badly written." Alternative: fold it
    into an existing code. Redo if so: the registry entry, the `CompositionError`
    variant and its render arm, the dry-run code fixture and its two snapshots,
    and the docs table.
  - |-
    I regenerated all the shipped schema artifacts in Phase 1 (root
    `just shipped-schemas`). The plan says Phase 2 owns that write. The Phase 1
    revision bump (Simplified Schema 5 → 6) and the `sequence.yaml` edits make
    the checked-in artifacts stale, and the Phase 1 test gate cannot pass while
    they are. Phase 2 regenerates them again after its own schema edits.
    Alternative: leave them stale and accept a red Phase 1 gate. Nothing needs
    redoing either way.
  - |-
    Whether an option counts as written is decided by whether its key is
    present, so a forbidden option written as `with: null` beside `task:` is
    still `composition.task_option_invalid`. For the shape check of an allowed
    `default-values:`, Phase 1 initially counted explicit `null` as absent.
    This was superseded in Phase 7: a written declaration must be a mapping,
    so `default-values: null` is now refused. Alternative: ignore a
    null forbidden option, or accept a null `default-values`. Redo: the
    presence test in the shared option validator and the two
    `task_grammar.rs` cases.
  - |-
    The new `SequenceTaskOptionInvalid` variant
    (`composition.task_option_invalid`) replaces `SequenceInvalidTaskField` and
    `TaskLoopMisplaced`, so a misplaced `loop:` and any other misplaced option
    now share one code. The old hints are kept. Container events and
    declarations in the wrong place keep their existing errors
    (`RemovedGrammar` / `SequenceDeclarationMisplaced`). A row with two
    executables reports the exclusivity error first and skips the option check.
    Alternative: keep `TaskLoopMisplaced` as its own code. Redo: the error
    variants, render arms, and the moved snapshots.
  - |-
    A blank or non-string `prompt:`/`compose:`/`inline-compose:` value still
    reports the existing `SequenceReferenceInvalid`, because the dry-run report
    reconciles findings against it. The public `grammar::plain_target`
    validator refuses every invalid shape (arrays, mappings, empty strings,
    whole shell expansions) itself. Alternative: move those shapes onto
    `composition.task_target_invalid` too. Redo: the dry-run reconciliation for
    reference findings and the affected snapshots.
  - |-
    `with:` and `default-values:` beside `sequence:` (referenced or inline)
    are accepted and shape-checked now, but nothing reads them until Phase 4
    adds the caller value fold. The sequences topic page marks this
    **planned**. Alternative: refuse them until Phase 4. Redo: only the
    allowlist rows in `registration/sequence.yaml`.
  - |-
    The refusal of `isolated` in a root `$constraints` block happens when the
    schema is lowered to JSON Schema, through the existing
    `reject_block_constraints`, as for `required` and `generated`. Parsing
    accepts the text. The error names `<root>` and the key but has no byte
    span. Alternative: a parse-time check in `parse_schema_shape` with a
    located span; nothing else checks at parse time today. Redo: that check
    and the `a_root_constraints_block_refuses_it` assertion.
  - |-
    `kind` on `sequence-document.yaml` is declared `string(isolated)`, not
    `literal(sequence; isolated)`. The trigger already matches `kind: sequence`
    or a non-null `sequence`; a literal would add a new refusal for a Markdown
    sequence document that writes another `kind` beside `sequence:`, which the
    spec does not ask for. Alternative: `literal(sequence)`. Redo: the one
    declaration, the regenerated artifacts, and the `every_claudine_control…`
    expectations.
  - |-
    Union library types (`hash`, `allowed-tools`, `tools`, `skills`,
    `compatibility`, `argument-hint`) carry `isolated` at their use site in
    `shared.yaml` (`tools(isolated)@./linking.yaml`), not in their own
    definitions. A marker on a union arm makes the type unshareable, so it stops
    being stored once in `$defs` (`claudine_schemas::hash_imported_twice…`
    failed). Alternative: teach `is_shareable` to ignore property markers.
    Redo: the use-site markers, and the definitions instead.
  - |-
    The removed root `fail_fast` (`removed(…)`) carries no `isolated`: a
    removed declaration takes no constraint, and the key is refused anyway. The
    parity test excludes it by name. Alternative: allow constraints on
    `removed`. Redo: the declaration and the test's `REMOVED` list.
  - |-
    `formal-sequence-file.yaml` now `$extends: common-attributes@./shared.yaml`
    and drops its own `description` for the shared one. A YAML sequence root
    therefore also types `agent`, `model`, `default-values`, the lifecycle
    events, and the linking keys, as a Markdown document does (spec table
    allowed either this or a declared subset). Alternative: declare the
    sequence-valid subset by hand. Redo: the `$extends` line and the subset.
  - |-
    `DarkmatterSchemas::isolated_keys_for` is a separate, non-assembling read
    (document `$schema` JSON or template, matched registered and root triggers,
    baseline), memoized per document in `PreparedSchemas`. It never builds the
    merged schema, so each transclusion phase reads the set without a re-merge;
    `EffectiveSchema::isolated_keys()` gives the same set where the schema is
    already assembled, and the Claudine tests assert both agree. Alternative:
    read only `EffectiveSchema::isolated_keys()`, which needs a successful
    assembly and has no answer for a broken or deferred schema. Redo: the
    `PreparedSchemas` memo.
  - |-
    Data defaults are not passed to an included child:
    `directive_child_request` clears them, and the child inherits the value its
    parent took. The spec's nearer-wins default inheritance is Claudine's
    caller → callee fold (Phase 4), which re-supplies defaults per callee
    explicitly. Alternative: let Darkmatter children see the parent's defaults
    too. Redo: the two cleared fields and the child test.
  - |-
    `ignore_invalid` is now isolated (Decision 3.3), which changes behavior: a
    parent's `ignore_invalid: true` no longer tolerates a child's broken
    inclusions. Three tests encoded the old inheritance and were updated, and
    `claudine/docs/cli/sequence.md` was corrected. Alternative: leave
    `ignore_invalid` inheritable. Redo: one marker in `fm.yaml`, the artifacts,
    and those tests and the doc.
  - |-
    Each provider's default-model matrix is reached through a new required
    trait method, `ProviderBehavior::default_model_spec`, not through a
    `match Provider`. The dispatch-inventory guard therefore sees no new
    production site, and a new provider cannot compile without declaring its
    matrix. The specs themselves live together in
    `provider/default_model/plan.rs::specs`, so the audit can be read in one
    place. Alternative: a `match` in `default_model` with an allowlist entry.
    Redo: ten one-line trait impls and one call site.
  - |-
    Phase 3 departs from the spec's types in two places:
    - the spec's `InlineEnv` source is `DefaultModelSource::Env(&'static str)`;
    - the unreadable kinds add `InvalidPath` and `NotAFile`.
    `InvalidPath` is a relative or otherwise unusable path variable, and
    `NotAFile` is a directory, FIFO, or socket where a file belongs. Both
    appear in the info detail's `kind`.
    Alternative: fold both into `Io`. Redo: the enum and its `as_str`.
  - |-
    `UnreadableConfig` is a plain value with `detail()` and `message()`, not a
    `Diagnostic` implementor. `config.provider_default_unreadable` is
    registered as info with `dry_run_report: false`, because no dry run
    reports it yet. Phase 5 must flip `dry_run_report` and add the
    check-code fixtures when it wires the lookup into model selection.
  - |-
    Concurrent cache misses on one key collapse through a per-key
    `Arc<OnceLock>`. The map lock is held only to fetch the cell, never while
    files are read, so lookups for different providers or inputs do not wait
    on each other. Alternative: hold one global lock across the read.
  - |-
    The cold and reused lookup counters live on `DefaultModelCache`
    (`cold_lookups`, `reused_lookups`), not on `InvocationWorkSnapshot`. Phase 5
    can surface them there if a test or report needs them.
  - |-
    I settled five places where the audit was ambiguous:
    - Kilo checks the kilo file names before the opencode names in each
      project directory, and in its managed folder.
    - An invalid `GOOSE_PATH_ROOT`, or an invalid Gemini or Qwen system-settings
      path variable, is reported once, and the normal search continues as if
      the variable were unset. An invalid `KIMI_CODE_HOME` is the one exception:
      only the issue and `~/.kimi-code` remain.
    - An empty or `null` document names no model and is not an error.
    - A Gemini or Qwen `model` that is a string, not an object, is
      `InvalidType`. Only `model.name` is read.
    - The cache key includes the cwd for providers that read one project
      directory (Claude, Gemini, Qwen, Pi), not only for the walking providers.
    Redo: one line each in `plan.rs` or `read.rs`, plus the matching test
    rows.
  - |-
    The shared schema had isolated argv as if it were a document control.
    The existing CLI gives bare positional arguments to every sequence step
    and keeps them across a proxy. I made argv inheritable in the shared
    schema so the new uniform call rule preserves that behavior. Authors
    can still isolate argv in their document schema. Keeping shared
    isolation would make each child define or explicitly receive argv and
    would change existing calls. To choose that alternative, restore the
    schema's isolation, regenerate the shipped schema, and update the CLI
    documentation and positional argument tests.
  - |-
    The dry-run JSON report adds a models array in task order and keeps the
    existing failure outcome for warnings. The plan required the model
    source and the three exit statuses but did not specify their JSON shape.
    Adding the array preserves finding counts and lets scripts see each
    prediction. Using informational diagnostic rows instead would change
    counts and give each selected model a diagnostic code. To use that
    alternative, replace the array in the renderer and update its snapshots.
  - |-
    The Agent CLI and Reasoning Level coordinators stay unchanged. Their
    OpenCode dry-run fixtures supply assigned=opencode because the early
    discovery pass has no seq.index for the rotation expression. Letting
    the early pass read row bindings would exercise the rotation itself,
    but would change discovery and shell-approval behavior outside this
    phase. To take that route, define the early row scope, test approval
    with it, and remove the fixture setter.
  - |-
    The Agent Errors and Steering lifecycles use row fields in shell
    templates. The plan expected their dry runs to pass as written, but
    preview prepared the documents without the task's late-input rules.
    I reused those rules in preview preparation. Rewriting the research
    prompts would change the shipped lifecycle and leave other documents
    with the same preview failure. To take that route, revert the preview
    change and update the two prompts and their approval tests.
  - |-
    I used the Phase 7 requirement that a written default-values declaration
    be a mapping. The earlier task grammar treated a whole null declaration as
    absent, and the CLI could replace it with provider flags. Strict validation
    makes YAML mistakes visible and keeps flags from erasing them. Keeping the
    earlier interpretation would accept blank declarations in existing files
    but conflate an authored null with an omitted property. Restoring it would
    require changing the shared validator, flag handling, tests, and author
    documentation together.
  - |-
    I changed the stored message of the invalid TOC glob error from String
    to Box<str> to meet the plan's Windows lint gate. The Windows error
    measured 136 bytes, above Clippy's 128-byte limit. Boxing the whole TOC
    error would also reduce the return size but change how callers match
    every TOC failure. Compacting the message keeps the code, text, source
    location, and pattern matching for other variants. A reviewer who
    prefers to retain the String field must replace the size fix and rerun
    Windows lint and the diagnostic tests.
source_files_during_phase_2:
- claudine/cli/tests/l1/dry_run_independent_references.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/lifecycle/tests/nested_span.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/registration/document.yaml
- claudine/registration/formal-sequence-file.yaml
- claudine/registration/inline-composition.yaml
- claudine/registration/linking.yaml
- claudine/registration/sequence-document.yaml
- claudine/registration/shared.yaml
- darkmatter/dmls/src/diagnostics/nested_span/nested_span_tests.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/nested.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/pipeline/phases.rs
- darkmatter/lib/src/markdown/compose/preflight/collect.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/compose/transclusion/engine.rs
- darkmatter/lib/src/markdown/compose/util.rs
- darkmatter/lib/src/markdown/compose/value_origin.rs
- darkmatter/lib/src/markdown/reference/graph.rs
- darkmatter/lib/src/markdown/schemas/isolated.rs
- darkmatter/lib/src/markdown/schemas/mod.rs
- darkmatter/lib/tests/content_policy_fixtures/mod.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/l1/base_schema_end_to_end.rs
- darkmatter/lib/tests/l1/data_defaults.rs
- darkmatter/lib/tests/l1/isolated_inheritance.rs
- darkmatter/lib/tests/l1/isolated_keys.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/meta_schema_phase5.rs
- darkmatter/lib/tests/l1/reference_report.rs
- darkmatter/schemas/partials/fm.yaml
- simplified-schema/lib/src/simplified/types.rs
docs_updated_during_phase_2:
- claudine/docs/cli/sequence.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/composition.md
- darkmatter/docs/schemas/darkmatter-schema.md
- darkmatter/docs/topics/frontmatter-recursion.md
- darkmatter/docs/use-skills/use-darkmatter/authoring.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/compose.md
source_files_during_phase_3:
- claudine/docs/providers/catalog.json
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/providers/overrides/kilo.yaml
- claudine/docs/providers/overrides/pi.yaml
- claudine/gen/tests/fixtures/generated-artifact-baseline.json
- claudine/lib/src/composition/sequence/data.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/src/invocation_context.rs
- claudine/lib/src/invocation_context/document_environment.rs
- claudine/lib/src/json_duplicates.rs
- claudine/lib/src/lib.rs
- claudine/lib/src/provider/antigravity/behavior.rs
- claudine/lib/src/provider/behavior.rs
- claudine/lib/src/provider/claude/behavior.rs
- claudine/lib/src/provider/codex/behavior.rs
- claudine/lib/src/provider/default_model/cache.rs
- claudine/lib/src/provider/default_model/mod.rs
- claudine/lib/src/provider/default_model/plan.rs
- claudine/lib/src/provider/default_model/read.rs
- claudine/lib/src/provider/default_model/tests.rs
- claudine/lib/src/provider/gemini/behavior.rs
- claudine/lib/src/provider/goose/behavior.rs
- claudine/lib/src/provider/kilo/behavior.rs
- claudine/lib/src/provider/kilo/data.rs
- claudine/lib/src/provider/kimi/behavior.rs
- claudine/lib/src/provider/mod.rs
- claudine/lib/src/provider/opencode/behavior.rs
- claudine/lib/src/provider/pi/behavior.rs
- claudine/lib/src/provider/pi/data.rs
- claudine/lib/src/provider/qwen/behavior.rs
- claudine/lib/src/provider/tests.rs
- claudine/lib/src/provider_overlay/plan.rs
- claudine/lib/src/provider_overlay/tests.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/claudine/module-map.md
source_files_during_phase_4:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/document_check/keys.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/sequence/container.rs
- claudine/cli/src/commands/wrap/sequence/iterate.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/src/commands/wrap/sequence/jit/tests.rs
- claudine/cli/src/commands/wrap/sequence/mod.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/providers.rs
- claudine/cli/src/commands/wrap/sequence/resolve.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/ask.md
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/control/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/finding/seq.yaml
- claudine/cli/tests/l1/compose_caller_file_provenance.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_body_source.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_interactive_session.rs
- claudine/cli/tests/l1/dry_run_launch_hints.rs
- claudine/cli/tests/l1/main.rs
- claudine/cli/tests/l1/provider_tail_launch.rs
- claudine/cli/tests/l1/provider_tail_ownership.rs
- claudine/cli/tests/l1/sequence_frozen_graph.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/cli/tests/l1/sequence_planned_model.rs
- claudine/cli/tests/l1/sequence_referenced_state.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
- claudine/cli/tests/l1/supplied_launch_origin.rs
- claudine/cli/tests/l1/task_input_precedence.rs
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/lifecycle/executor.rs
- claudine/lib/src/composition/lifecycle/prewarm/sequence.rs
- claudine/lib/src/composition/looping/container.rs
- claudine/lib/src/composition/mismatch.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/preflight.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/resolve.rs
- claudine/lib/src/composition/runtime_state.rs
- claudine/lib/src/composition/sequence/caller_values.rs
- claudine/lib/src/composition/sequence/data.rs
- claudine/lib/src/composition/sequence/document/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/model.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/providers.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests/literal_hints.rs
- claudine/lib/src/composition/sequence/preflight/shape.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
- claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/task/group.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/registration/shared.yaml
docs_updated_during_phase_4:
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/providers/dispatch-inventory.json
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/claudine/SKILL.md
- claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_5:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/compose/ownership.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/compose/setters.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/outcome.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/selection.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/document_check/tests.rs
- claudine/cli/src/commands/exec_prep/mod.rs
- claudine/cli/src/commands/exec_prep/tests.rs
- claudine/cli/src/commands/prep_target.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/composition/mod.rs
- claudine/cli/src/commands/wrap/composition/pipeline.rs
- claudine/cli/src/commands/wrap/composition/runner.rs
- claudine/cli/src/commands/wrap/composition/target.rs
- claudine/cli/src/commands/wrap/flags.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
- claudine/cli/src/commands/wrap/harness_orch/mod.rs
- claudine/cli/src/commands/wrap/launch_plan.rs
- claudine/cli/src/commands/wrap/launch_plan/tests.rs
- claudine/cli/src/commands/wrap/mod.rs
- claudine/cli/src/commands/wrap/profile/mod.rs
- claudine/cli/src/commands/wrap/profile/opencode.rs
- claudine/cli/src/commands/wrap/profile/resolve.rs
- claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs
- claudine/cli/src/commands/wrap/sequence/container.rs
- claudine/cli/src/commands/wrap/sequence/iterate.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/src/commands/wrap/sequence/jit/tests.rs
- claudine/cli/src/commands/wrap/sequence/mod.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/providers.rs
- claudine/cli/src/commands/wrap/sequence/resolve.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/src/commands/wrap/wrapper_stages.rs
- claudine/cli/src/commands/wrap/wrapper_stages/tests.rs
- claudine/cli/src/main.rs
- claudine/cli/src/output/error_report/tests.rs
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/.claude/settings.json
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/args.txt
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/doc.md
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/.claude/settings.json
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/doc.md
- claudine/cli/tests/l1/context_construction_guard.rs
- claudine/cli/tests/l1/dry_run_authored_trails.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_collection_deferrals.rs
- claudine/cli/tests/l1/dry_run_dropped_optionals.rs
- claudine/cli/tests/l1/dry_run_file_choices.rs
- claudine/cli/tests/l1/dry_run_independent_references.rs
- claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
- claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
- claudine/cli/tests/l1/dry_run_occurrence_matrix.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/cli/tests/l1/dry_run_recovered_warnings.rs
- claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
- claudine/cli/tests/l1/dry_run_shared_observations.rs
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/level1_provider_overlay_home.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_planned_model.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
- claudine/cli/tests/l1/task_guards.rs
- claudine/cli/tests/l1/wrap_compose_exec.rs
- claudine/docs/providers/dispatch-inventory.json
- claudine/lib/src/composition/coordinator/invocation.rs
- claudine/lib/src/composition/hints.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/schema/tests.rs
- claudine/lib/src/composition/select.rs
- claudine/lib/src/composition/select/tests.rs
- claudine/lib/src/composition/sequence/caller_values.rs
- claudine/lib/src/composition/sequence/document.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/providers.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/context/runtime.rs
- darkmatter/lib/src/markdown/compose/mod.rs
- darkmatter/lib/src/markdown/compose/nested.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
docs_updated_during_phase_5:
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/output.md
- darkmatter/docs/topics/state-management/context-variables.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/claudine/SKILL.md
- .claude/skills/claudine/module-map.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/sequences.md
source_files_during_phase_6:
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
docs_updated_during_phase_6:
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/research/_TEMPLATE.md
- claudine/docs/research/hooks/_fleet.md
- claudine/docs/research/local-ai/local_runners/_fleet.md
- claudine/docs/research/providers/acp/_fleet.md
- claudine/docs/research/providers/agent-errors/_fleet.md
- claudine/docs/research/providers/agent-logging/_fleet.md
- claudine/docs/research/providers/agent-models/_fleet.md
- claudine/docs/research/providers/agent-permissions/_fleet.md
- claudine/docs/research/providers/mcp/_fleet.md
- claudine/docs/research/providers/memory/_fleet.md
- claudine/docs/research/providers/model-config/_fleet.md
- claudine/docs/research/providers/non-interactive-sessions/_fleet.md
- claudine/docs/research/providers/plugins/_fleet.md
- claudine/docs/research/providers/resume/_fleet.md
- claudine/docs/research/providers/signals/_fleet.md
- claudine/docs/research/providers/skills/_fleet.md
- claudine/docs/research/providers/slash-commands/_fleet.md
- claudine/docs/research/providers/steering/_fleet.md
- claudine/docs/research/providers/subagents/_fleet.md
- claudine/docs/research/providers/system-prompt/_fleet.md
- claudine/docs/research/providers/usage/_fleet.md
- claudine/docs/topics/argv-normalization.md
- claudine/docs/topics/cli-pre-parsing.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/execution-flow.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/frontmatter-properties.md
- claudine/docs/topics/non-interactive-sessions.md
- claudine/docs/topics/pre-flight-checks.md
- claudine/docs/topics/provider-metadata.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/SKILL.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/config.md
- claudine/docs/use-skills/use-claudine/sequences.md
- darkmatter/README.md
- darkmatter/docs/topics/compose-requests.md
- darkmatter/docs/topics/schemas/schema-constraints.md
- darkmatter/docs/topics/schemas/schema-triggers.md
- darkmatter/docs/transclusion/fm-transclusion.md
- darkmatter/docs/use-skills/use-darkmatter/authoring.md
- darkmatter/docs/use-skills/use-dmls/schemas.md
- simplified-schema/README.md
- simplified-schema/docs/topics/language/objects-and-named-types.md
- simplified-schema/docs/topics/language/types.md
- simplified-schema/docs/topics/language/unions.md
docs_created_during_phase_6:
- claudine/docs/topics/default-models.md
skills_files_updated_during_phase_6:
- .claude/skills/claudine/SKILL.md
- .claude/skills/claudine/architecture.md
- .claude/skills/claudine/module-map.md
- .claude/skills/darkmatter/frontmatter.md
- .claude/skills/darkmatter/schema.md
- .claude/skills/simplified-schema/SKILL.md
source_files_during_phase_7:
- claudine/cli/src/commands/compose/setters.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/tests/common/review_screen.rs
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/seq.yaml
- claudine/cli/tests/l1/context_command.rs
- claudine/cli/tests/l1/contextual_errors.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_shared_observations.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/cli/tests/l1/lifecycle_edit_action.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
- claudine/cli/tests/l1/sequence_dry_run_parity.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_json.snap
- claudine/cli/tests/l1/task_input_precedence.rs
- claudine/cli/tests/l1/with_file_provenance.rs
- claudine/cli/tests/level2/level2_sequence_review_screen.rs
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/task/tests/declaration_writes.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/src/doctor/permissions_tests.rs
- claudine/lib/src/doctor/registration_tests.rs
- claudine/lib/src/provider/default_model/mod.rs
- claudine/lib/src/provider/default_model/plan.rs
- claudine/lib/src/provider/default_model/read.rs
- claudine/lib/src/provider/default_model/tests.rs
- claudine/lib/tests/l1/diagnostic_detail_conformance.rs
- claudine/lib/tests/l1/installed_registration.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/task_grammar.rs
- darkmatter/cli/tests/l1/finding_identity_matrix.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/findings/identity.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/toc_linking/filter.rs
- darkmatter/lib/src/markdown/compose/toc_linking/types.rs
- darkmatter/lib/src/markdown/lists/tests.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/l1/config_init.rs
- darkmatter/lib/tests/l1/findings_portable_paths.rs
- darkmatter/lib/tests/l1/inclusion_target_sites.rs
- darkmatter/lib/tests/l1/reference_missing_target_class.rs
- darkmatter/schemas/partials/context-variables.yaml
- simplified-schema/lib/tests/l1/shipped_corpus.rs
- sniff/lib/src/programs/windows_shells.rs
docs_updated_during_phase_7:
- claudine/README.md
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/topics/composition.md
- claudine/docs/topics/default-models.md
- claudine/docs/topics/flow-control/sequences.md
- darkmatter/docs/cli/compose.md
docs_created_during_phase_7: []
skills_files_updated_during_phase_7:
- .claude/skills/claudine/SKILL.md
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/os/windows.md
- claudine/docs/use-skills/use-claudine/sequences.md
source-code:
- claudine/cli/src/commands/compose/mod.rs
- claudine/cli/src/commands/compose/ownership.rs
- claudine/cli/src/commands/compose/prep.rs
- claudine/cli/src/commands/compose/setters.rs
- claudine/cli/src/commands/document_check/keys.rs
- claudine/cli/src/commands/document_check/mod.rs
- claudine/cli/src/commands/document_check/outcome.rs
- claudine/cli/src/commands/document_check/preview.rs
- claudine/cli/src/commands/document_check/selection.rs
- claudine/cli/src/commands/document_check/tasks.rs
- claudine/cli/src/commands/document_check/tests.rs
- claudine/cli/src/commands/exec_prep/mod.rs
- claudine/cli/src/commands/exec_prep/tests.rs
- claudine/cli/src/commands/prep_target.rs
- claudine/cli/src/commands/sequence.rs
- claudine/cli/src/commands/wrap/composition/mod.rs
- claudine/cli/src/commands/wrap/composition/pipeline.rs
- claudine/cli/src/commands/wrap/composition/runner.rs
- claudine/cli/src/commands/wrap/composition/target.rs
- claudine/cli/src/commands/wrap/flags.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch.rs
- claudine/cli/src/commands/wrap/harness_orch/loop_control/target_launch/tests.rs
- claudine/cli/src/commands/wrap/harness_orch/mod.rs
- claudine/cli/src/commands/wrap/launch_plan.rs
- claudine/cli/src/commands/wrap/launch_plan/tests.rs
- claudine/cli/src/commands/wrap/mod.rs
- claudine/cli/src/commands/wrap/profile/mod.rs
- claudine/cli/src/commands/wrap/profile/opencode.rs
- claudine/cli/src/commands/wrap/profile/resolve.rs
- claudine/cli/src/commands/wrap/profile/tests/apply_yolo.rs
- claudine/cli/src/commands/wrap/sequence/container.rs
- claudine/cli/src/commands/wrap/sequence/iterate.rs
- claudine/cli/src/commands/wrap/sequence/jit.rs
- claudine/cli/src/commands/wrap/sequence/jit/tests.rs
- claudine/cli/src/commands/wrap/sequence/mod.rs
- claudine/cli/src/commands/wrap/sequence/phase1c.rs
- claudine/cli/src/commands/wrap/sequence/providers.rs
- claudine/cli/src/commands/wrap/sequence/resolve.rs
- claudine/cli/src/commands/wrap/sequence/review/tests.rs
- claudine/cli/src/commands/wrap/sequence/task_run.rs
- claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
- claudine/cli/src/commands/wrap/wrapper_stages.rs
- claudine/cli/src/commands/wrap/wrapper_stages/tests.rs
- claudine/cli/src/main.rs
- claudine/cli/src/output/error_report/tests.rs
- claudine/cli/tests/common/review_screen.rs
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/ask.md
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/agent_conditional_set/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/control/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/agent_unverifiable_target/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/.claude/settings.json
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/args.txt
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/control/doc.md
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/.claude/settings.json
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/config.provider_default_unreadable/finding/doc.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/default_values_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/args.txt
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/notes.md
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/notes.md
- claudine/cli/tests/fixtures/check/codes/operation_mismatch/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_option_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_target_invalid/finding/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/args.txt
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/ask.md
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/control/seq.yaml
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/args.txt
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/ask.md
- claudine/cli/tests/fixtures/check/codes/task_with_reserved/finding/seq.yaml
- claudine/cli/tests/l1/compose_caller_file_provenance.rs
- claudine/cli/tests/l1/context_command.rs
- claudine/cli/tests/l1/context_construction_guard.rs
- claudine/cli/tests/l1/contextual_errors.rs
- claudine/cli/tests/l1/dry_run_authored_trails.rs
- claudine/cli/tests/l1/dry_run_body_mode.rs
- claudine/cli/tests/l1/dry_run_body_sections.rs
- claudine/cli/tests/l1/dry_run_body_source.rs
- claudine/cli/tests/l1/dry_run_check.rs
- claudine/cli/tests/l1/dry_run_collection_deferrals.rs
- claudine/cli/tests/l1/dry_run_dropped_optionals.rs
- claudine/cli/tests/l1/dry_run_file_choices.rs
- claudine/cli/tests/l1/dry_run_independent_references.rs
- claudine/cli/tests/l1/dry_run_inline_prompt_declarations.rs
- claudine/cli/tests/l1/dry_run_interactive_session.rs
- claudine/cli/tests/l1/dry_run_invocation_prerequisites.rs
- claudine/cli/tests/l1/dry_run_launch_hints.rs
- claudine/cli/tests/l1/dry_run_occurrence_matrix.rs
- claudine/cli/tests/l1/dry_run_one_row_per_cause.rs
- claudine/cli/tests/l1/dry_run_recovered_warnings.rs
- claudine/cli/tests/l1/dry_run_schema_key_occurrences.rs
- claudine/cli/tests/l1/dry_run_shared_observations.rs
- claudine/cli/tests/l1/error_guards.rs
- claudine/cli/tests/l1/error_guards/sequence-scope-allow.toml
- claudine/cli/tests/l1/launch_trigger_schemas.rs
- claudine/cli/tests/l1/level1_provider_overlay_home.rs
- claudine/cli/tests/l1/lifecycle_edit_action.rs
- claudine/cli/tests/l1/main.rs
- claudine/cli/tests/l1/provider_tail_launch.rs
- claudine/cli/tests/l1/provider_tail_ownership.rs
- claudine/cli/tests/l1/research_sequence_artifacts.rs
- claudine/cli/tests/l1/sequence_dry_run_parity.rs
- claudine/cli/tests/l1/sequence_errors_cli.rs
- claudine/cli/tests/l1/sequence_frozen_graph.rs
- claudine/cli/tests/l1/sequence_initialize_include_preflight.rs
- claudine/cli/tests/l1/sequence_list_parity.rs
- claudine/cli/tests/l1/sequence_planned_model.rs
- claudine/cli/tests/l1/sequence_preflight_baselines.rs
- claudine/cli/tests/l1/sequence_referenced_state.rs
- claudine/cli/tests/l1/sequence_sources_cli.rs
- claudine/cli/tests/l1/sequence_task_providers.rs
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_conditional_set_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_agent_unverifiable_target_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_config.provider_default_unreadable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_default_values_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_file_choice_pending_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_interactive_unsupported_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_inline_sequence_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_interactive_timeout_conflict_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_invalid_arguments_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_list_not_runnable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_row_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_markdown_sequence_without_action_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_missing_properties_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_model_required_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_multiple_executables_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_no_executable_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_operation_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_optional_dropped_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_not_installed_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_tail_mismatch_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unknown_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_provider_unresolved_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_selection_key_as_data_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_shape_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_sequence_undefined_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_shell_approval_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_option_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_target_invalid_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__code_task_with_reserved_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run1_reports_every_problem_and_previews_the_composable_task.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_human.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__fleet_run2_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_exclusive_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_missing_prompt_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_unknown_field_json.snap
- claudine/cli/tests/l1/snapshots/l1__dry_run_check__seq_site_yaml_json.snap
- claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_block_exclusive_executable.snap
- claudine/cli/tests/l1/snapshots/l1__sequence_error_blocks__sequence_projection_exclusive_executable.snap
- claudine/cli/tests/l1/supplied_launch_origin.rs
- claudine/cli/tests/l1/task_guards.rs
- claudine/cli/tests/l1/task_input_precedence.rs
- claudine/cli/tests/l1/with_file_provenance.rs
- claudine/cli/tests/l1/wrap_compose_exec.rs
- claudine/cli/tests/level2/level2_sequence_review_screen.rs
- claudine/docs/providers/catalog.json
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/providers/overrides/kilo.yaml
- claudine/docs/providers/overrides/pi.yaml
- claudine/gen/tests/fixtures/generated-artifact-baseline.json
- claudine/lib/generated/globals.lifecycle.json
- claudine/lib/generated/shipped.json
- claudine/lib/src/composition/coordinator/invocation.rs
- claudine/lib/src/composition/document_class.rs
- claudine/lib/src/composition/error/mod.rs
- claudine/lib/src/composition/error/render/mod.rs
- claudine/lib/src/composition/error/render/sequence.rs
- claudine/lib/src/composition/error/tests.rs
- claudine/lib/src/composition/hints.rs
- claudine/lib/src/composition/lifecycle/executor.rs
- claudine/lib/src/composition/lifecycle/prewarm/sequence.rs
- claudine/lib/src/composition/lifecycle/tests/nested_span.rs
- claudine/lib/src/composition/looping/container.rs
- claudine/lib/src/composition/mismatch.rs
- claudine/lib/src/composition/mod.rs
- claudine/lib/src/composition/preflight.rs
- claudine/lib/src/composition/prepare.rs
- claudine/lib/src/composition/resolve.rs
- claudine/lib/src/composition/runtime_state.rs
- claudine/lib/src/composition/schema/tests.rs
- claudine/lib/src/composition/select.rs
- claudine/lib/src/composition/select/tests.rs
- claudine/lib/src/composition/sequence/caller_values.rs
- claudine/lib/src/composition/sequence/data.rs
- claudine/lib/src/composition/sequence/declarations.rs
- claudine/lib/src/composition/sequence/declarations/tests.rs
- claudine/lib/src/composition/sequence/document.rs
- claudine/lib/src/composition/sequence/document/tests.rs
- claudine/lib/src/composition/sequence/grammar.rs
- claudine/lib/src/composition/sequence/mod.rs
- claudine/lib/src/composition/sequence/model.rs
- claudine/lib/src/composition/sequence/normalize.rs
- claudine/lib/src/composition/sequence/preflight/check.rs
- claudine/lib/src/composition/sequence/preflight/inputs.rs
- claudine/lib/src/composition/sequence/preflight/inputs/tests.rs
- claudine/lib/src/composition/sequence/preflight/mod.rs
- claudine/lib/src/composition/sequence/preflight/providers.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests.rs
- claudine/lib/src/composition/sequence/preflight/providers/tests/literal_hints.rs
- claudine/lib/src/composition/sequence/preflight/shape.rs
- claudine/lib/src/composition/sequence/preflight/tests.rs
- claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
- claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
- claudine/lib/src/composition/sequence/preflight/tests/provider_dependencies.rs
- claudine/lib/src/composition/sequence/reserved.rs
- claudine/lib/src/composition/sequence/source.rs
- claudine/lib/src/composition/sequence/task/group.rs
- claudine/lib/src/composition/sequence/task/mod.rs
- claudine/lib/src/composition/sequence/task/sequence.rs
- claudine/lib/src/composition/sequence/task/tests.rs
- claudine/lib/src/composition/sequence/task/tests/declaration_writes.rs
- claudine/lib/src/composition/sequence/tests.rs
- claudine/lib/src/composition/types.rs
- claudine/lib/src/diagnostics/registry.rs
- claudine/lib/src/diagnostics/registry/codes.rs
- claudine/lib/src/doctor/permissions_tests.rs
- claudine/lib/src/doctor/registration_tests.rs
- claudine/lib/src/invocation_context.rs
- claudine/lib/src/invocation_context/document_environment.rs
- claudine/lib/src/json_duplicates.rs
- claudine/lib/src/lib.rs
- claudine/lib/src/provider/antigravity/behavior.rs
- claudine/lib/src/provider/behavior.rs
- claudine/lib/src/provider/claude/behavior.rs
- claudine/lib/src/provider/codex/behavior.rs
- claudine/lib/src/provider/default_model/cache.rs
- claudine/lib/src/provider/default_model/mod.rs
- claudine/lib/src/provider/default_model/plan.rs
- claudine/lib/src/provider/default_model/read.rs
- claudine/lib/src/provider/default_model/tests.rs
- claudine/lib/src/provider/gemini/behavior.rs
- claudine/lib/src/provider/goose/behavior.rs
- claudine/lib/src/provider/kilo/behavior.rs
- claudine/lib/src/provider/kilo/data.rs
- claudine/lib/src/provider/kimi/behavior.rs
- claudine/lib/src/provider/mod.rs
- claudine/lib/src/provider/opencode/behavior.rs
- claudine/lib/src/provider/pi/behavior.rs
- claudine/lib/src/provider/pi/data.rs
- claudine/lib/src/provider/qwen/behavior.rs
- claudine/lib/src/provider/tests.rs
- claudine/lib/src/provider_overlay/plan.rs
- claudine/lib/src/provider_overlay/tests.rs
- claudine/lib/tests/l1/claudine_schemas.rs
- claudine/lib/tests/l1/diagnostic_detail_conformance.rs
- claudine/lib/tests/l1/installed_registration.rs
- claudine/lib/tests/l1/list_sequence_routes.rs
- claudine/lib/tests/l1/main.rs
- claudine/lib/tests/l1/schema_key_parity.rs
- claudine/lib/tests/l1/sequence_schema.rs
- claudine/lib/tests/l1/task_grammar.rs
- claudine/registration/document.yaml
- claudine/registration/formal-sequence-file.yaml
- claudine/registration/inline-composition.yaml
- claudine/registration/linking.yaml
- claudine/registration/sequence-document.yaml
- claudine/registration/sequence.yaml
- claudine/registration/shared.yaml
- darkmatter/cli/tests/l1/finding_identity_matrix.rs
- darkmatter/dmls/src/diagnostics/nested_span/nested_span_tests.rs
- darkmatter/dmls/tests/l1/registered_error_codes.rs
- darkmatter/lib/generated/shipped.json
- darkmatter/lib/src/findings/identity.rs
- darkmatter/lib/src/markdown/compose/context/options.rs
- darkmatter/lib/src/markdown/compose/context/report.rs
- darkmatter/lib/src/markdown/compose/context/runtime.rs
- darkmatter/lib/src/markdown/compose/expression/call_binding/translate.rs
- darkmatter/lib/src/markdown/compose/mod.rs
- darkmatter/lib/src/markdown/compose/nested.rs
- darkmatter/lib/src/markdown/compose/pipeline/mod.rs
- darkmatter/lib/src/markdown/compose/pipeline/phases.rs
- darkmatter/lib/src/markdown/compose/preflight/collect.rs
- darkmatter/lib/src/markdown/compose/report_diagnostics.rs
- darkmatter/lib/src/markdown/compose/schema_validation.rs
- darkmatter/lib/src/markdown/compose/toc_linking/filter.rs
- darkmatter/lib/src/markdown/compose/toc_linking/types.rs
- darkmatter/lib/src/markdown/compose/transclusion/engine.rs
- darkmatter/lib/src/markdown/compose/util.rs
- darkmatter/lib/src/markdown/compose/value_origin.rs
- darkmatter/lib/src/markdown/lists/tests.rs
- darkmatter/lib/src/markdown/reference/graph.rs
- darkmatter/lib/src/markdown/schemas/about.rs
- darkmatter/lib/src/markdown/schemas/isolated.rs
- darkmatter/lib/src/markdown/schemas/mod.rs
- darkmatter/lib/tests/content_policy_fixtures/mod.rs
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-inline.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-root-union.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-baseline-schema-file.json
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-inline-compose.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/effective-trigger-with-document-schema.digest
- darkmatter/lib/tests/fixtures/recursive_schema_golden/golden/embedded-darkmatter-base.json
- darkmatter/lib/tests/l1/base_schema_end_to_end.rs
- darkmatter/lib/tests/l1/config_init.rs
- darkmatter/lib/tests/l1/data_defaults.rs
- darkmatter/lib/tests/l1/findings_portable_paths.rs
- darkmatter/lib/tests/l1/inclusion_target_sites.rs
- darkmatter/lib/tests/l1/isolated_inheritance.rs
- darkmatter/lib/tests/l1/isolated_keys.rs
- darkmatter/lib/tests/l1/main.rs
- darkmatter/lib/tests/l1/meta_schema_phase3.rs
- darkmatter/lib/tests/l1/meta_schema_phase5.rs
- darkmatter/lib/tests/l1/reference_missing_target_class.rs
- darkmatter/lib/tests/l1/reference_report.rs
- darkmatter/schemas/partials/context-variables.yaml
- darkmatter/schemas/partials/fm.yaml
- simplified-schema/lib/generated/shipped.json
- simplified-schema/lib/src/lib.rs
- simplified-schema/lib/src/resolve.rs
- simplified-schema/lib/src/resolve/recursive.rs
- simplified-schema/lib/src/schema/export.rs
- simplified-schema/lib/src/shipped/registry.rs
- simplified-schema/lib/src/simplified/convert.rs
- simplified-schema/lib/src/simplified/grammar.rs
- simplified-schema/lib/src/simplified/mod.rs
- simplified-schema/lib/src/simplified/narrowing.rs
- simplified-schema/lib/src/simplified/serialize.rs
- simplified-schema/lib/src/simplified/types.rs
- simplified-schema/lib/src/validate.rs
- simplified-schema/lib/tests/l1/isolated_constraint.rs
- simplified-schema/lib/tests/l1/main.rs
- simplified-schema/lib/tests/l1/shipped_corpus.rs
- sniff/lib/src/programs/windows_shells.rs
documentation:
- .claude/skills/claudine/SKILL.md
- .claude/skills/claudine/architecture.md
- .claude/skills/claudine/cli-reference.md
- .claude/skills/claudine/module-map.md
- .claude/skills/darkmatter/SKILL.md
- .claude/skills/darkmatter/compose.md
- .claude/skills/darkmatter/frontmatter.md
- .claude/skills/darkmatter/schema.md
- .claude/skills/os/windows.md
- .claude/skills/simplified-schema/SKILL.md
- claudine/README.md
- claudine/docs/cli/sequence.md
- claudine/docs/providers/dispatch-inventory.json
- claudine/docs/research/_TEMPLATE.md
- claudine/docs/research/hooks/_fleet.md
- claudine/docs/research/local-ai/local_runners/_fleet.md
- claudine/docs/research/providers/acp/_fleet.md
- claudine/docs/research/providers/agent-errors/_fleet.md
- claudine/docs/research/providers/agent-logging/_fleet.md
- claudine/docs/research/providers/agent-models/_fleet.md
- claudine/docs/research/providers/agent-permissions/_fleet.md
- claudine/docs/research/providers/mcp/_fleet.md
- claudine/docs/research/providers/memory/_fleet.md
- claudine/docs/research/providers/model-config/_fleet.md
- claudine/docs/research/providers/non-interactive-sessions/_fleet.md
- claudine/docs/research/providers/plugins/_fleet.md
- claudine/docs/research/providers/resume/_fleet.md
- claudine/docs/research/providers/signals/_fleet.md
- claudine/docs/research/providers/skills/_fleet.md
- claudine/docs/research/providers/slash-commands/_fleet.md
- claudine/docs/research/providers/steering/_fleet.md
- claudine/docs/research/providers/subagents/_fleet.md
- claudine/docs/research/providers/system-prompt/_fleet.md
- claudine/docs/research/providers/usage/_fleet.md
- claudine/docs/topics/argv-normalization.md
- claudine/docs/topics/cli-pre-parsing.md
- claudine/docs/topics/composition.md
- claudine/docs/topics/default-models.md
- claudine/docs/topics/execution-flow.md
- claudine/docs/topics/flow-control/sequences.md
- claudine/docs/topics/frontmatter-properties.md
- claudine/docs/topics/non-interactive-sessions.md
- claudine/docs/topics/output.md
- claudine/docs/topics/pre-flight-checks.md
- claudine/docs/topics/provider-metadata.md
- claudine/docs/topics/schemas.md
- claudine/docs/use-skills/use-claudine/SKILL.md
- claudine/docs/use-skills/use-claudine/cli.md
- claudine/docs/use-skills/use-claudine/composition.md
- claudine/docs/use-skills/use-claudine/config.md
- claudine/docs/use-skills/use-claudine/sequences.md
- darkmatter/README.md
- darkmatter/docs/cli/compose.md
- darkmatter/docs/schemas/darkmatter-schema.md
- darkmatter/docs/topics/compose-requests.md
- darkmatter/docs/topics/frontmatter-recursion.md
- darkmatter/docs/topics/schemas/schema-constraints.md
- darkmatter/docs/topics/schemas/schema-triggers.md
- darkmatter/docs/topics/state-management/context-variables.md
- darkmatter/docs/transclusion/fm-transclusion.md
- darkmatter/docs/use-skills/use-darkmatter/authoring.md
- darkmatter/docs/use-skills/use-dmls/schemas.md
- simplified-schema/README.md
- simplified-schema/docs/topics/language/objects-and-named-types.md
- simplified-schema/docs/topics/language/types.md
- simplified-schema/docs/topics/language/unions.md
completed-phase: 7
implemented: true
---

# Implementation Log for 2026-11-18-ergonomic-sequences (7 phases)

## Review record correction — 2026-12-03

The earlier `decisions-for-review` entry described whole-null `default-values`
as accepted without marking that Phase 7 superseded it. The entry now identifies
the initial behavior and the final mapping-only rule. Verified with the built
`claudine sequence seq.yaml --goose --dry-run --json` in a temporary home and
workspace: an empty formal sequence with `default-values: {}` exits 0; changing
only that value to `null` exits 2 with `composition.default_values_invalid` at
`seq.yaml:2:17`. The public task-grammar matrix passed as well. Null entries
inside a valid mapping remain allowed.

## Phase 1

- Prerequisite check (Rule 1): `2026-11-22-better-errors-and-dry-run` is
  integrated in this checkout (`ExecutableField::noun` and `construct`
  exist, shared findings sink present). Simplified Schema's
  `PREPARATION_REVISION` is already `5` on this baseline, so the single
  increment Rule 3 asks for is `5 → 6`.

### Lower Isolation (Simplified Schema)

- `Constraint::Isolated` (`isolated`) is added as a postfix and as block
  `$constraints: { isolated: true }`. It lowers to top-level
  `"x-darkmatter-isolated": true` (`DARKMATTER_ISOLATED_KEYWORD`, in
  `simplified/convert.rs` beside `DARKMATTER_DEFERRED_KEYWORD` and
  re-exported at the crate root) in all five forms. It is moved up onto the
  optional `anyOf` wrapper and the outer union, and each arm's copy is
  removed. It never changes `required`. A root `$constraints` refuses it
  through `reject_block_constraints`, and it is not match-safe, so a trigger
  `match:` refuses it with `TriggerForbiddenConstraint`. Type identity
  ignores it.
- `PREPARATION_REVISION` goes from 5 to 6.
- Darkmatter needed the smallest change that keeps it compiling and its
  closed parity tests honest. `call_binding/translate.rs` treats `Isolated`
  as an annotation. `markdown/schemas/about.rs` gains a constraint
  descriptor and a block descriptor (`on_root: false`) and adds `isolated`
  to each type's accepted constraints. The list in
  `tests/l1/meta_schema_phase3.rs` is updated to match. The rest of
  Darkmatter's isolation work (`isolated_keys`, the inheritance sites, the
  `fm.yaml` annotations) stays in Phase 2.
- Tests: `simplified-schema/lib/tests/l1/isolated_constraint.rs` has 13
  public-API tests: the five forms with exact JSON, one marked arm versus
  every arm, the definition arm versus the use site (dedup), `required` and
  validation parity against an unmarked control, the root `$constraints`
  refusal, the trigger `match:` refusal, the no-argument rule, and export
  round-trip. A unit test, `validate::tests::property_metadata_beside_a_union_adds_no_all_of`,
  checks that no `allOf` wrapping appears; this cannot be seen through the
  public result.
- Agent verification: `just lint` (simplified-schema) passes. Everything but
  the `shipped_artifacts::` tests passes: 2576 tests with features
  `work-counters,terminal` and 2153 with `--no-default-features`. The
  freshness tests are expected to fail until the artifacts are regenerated.
  Darkmatter's parity and call-binding filters pass (74/74).

### Define Task Grammar (Claudine)

- `ExecutableField` gains `Compose` (`compose`) and `InlineCompose`
  (`inline-compose`), with `key`, `from_key`, `noun`, `construct` and an
  `ALL` list. `EXECUTABLE_KEYS` and the reserved catalog now list eight
  executables.
- The Decision 1.3 option table is encoded in the `$key-advice-scope` of
  `claudine/registration/sequence.yaml`. One option validator, aware of the
  executable and its authored form, reads that table and is shared by
  strict and lenient normalization, group legs, and standalone `kind: task`
  parsing. A forbidden option is `composition.task_option_invalid`, located
  at the option, and is checked before any value shape. This variant
  replaces `SequenceInvalidTaskField` and `TaskLoopMisplaced`; their hints
  are kept. `compose` and `inline-compose` file strings (`no-coerce`) and a
  `default-values` mapping are added to the shared task properties.
- `with:` and `default-values:` must be mappings. `default-values` also
  refuses reserved sequence keys, and both refusals are
  `composition.default_values_invalid`. `"default-values"` is added to
  `SEQUENCE_DECLARATION_KEYS`, so `declaration_written_by` refuses
  `default-values`, `default-values.x`, and `default-values[0]` on every
  value route, and a template cannot supply it. Value layering is Phase 4.
- New `composition/document_class.rs` holds `DocumentClass` and
  `classify_document(path, Option<&Frontmatter>)`. It classifies by
  non-null key presence, keeps `sections`-only documents as Compose (the
  inline hook is a one-line comment, inactive), and covers
  case-insensitive Markdown, extensionless YAML, and the data formats.
  `preflight::Loader::load_prompt` uses it for `compose:` and
  `inline-compose:` targets, and a mismatch is
  `composition.operation_mismatch`.
- `grammar::plain_target` validates `compose:`, `inline-compose:` and
  `prompt:` targets with the existing span scanner. It refuses a top-level
  `->` or `::`, while the same characters inside quotes or `{{ }}` stay
  literal; the refusal is the new `composition.task_target_invalid`.
  `sequence:` keeps its full reference grammar.
- The four new codes are registered with dry-run reporting, and each has a
  finding fixture and a control fixture under
  `cli/tests/fixtures/check/codes/`. The `no_executable` hint now names
  compose, inline-compose and prompt through `noun()`.
- Per the plan's hold note, no test or doc shows an action on a Markdown
  row. The fixtures use YAML `kind: sequence` files, group legs, and
  `kind: task` files.
- Tests: `claudine/lib/tests/l1/task_grammar.rs` (12 tests) covers the key
  round-trip, the option matrix per executable and form (steps, group legs,
  task files), legality before shape, `default-values` shapes and reserved
  keys, `declaration_written_by`, the classifier matrix, the plain-target
  matrix, and the class matrix for compose and inline-compose through
  preflight. The unit tests under `sequence/` and the CLI tests
  `dry_run_check` (new code fixtures and snapshots), `sequence_errors_cli`,
  `error_guards`, `dry_run_body_*`, and `dry_run_dropped_optionals` were
  updated. The CLI end-to-end test is
  `a_compose_task_names_an_inline_compose_document_as_an_error`, run with
  `CliProcessFixture`.
- Docs: `claudine/docs/topics/flow-control/sequences.md` gets the
  executables and options tables, a "Document classes" section, and a
  **planned** note that `with:`/`default-values:` on `sequence:` are not
  read yet. Also updated: `claudine/docs/cli/sequence.md` (example output),
  the caller skill `claudine/docs/use-skills/use-claudine/sequences.md`,
  and the repo skill files `.claude/skills/claudine/{module-map,cli-reference}.md`.

### Integration

- Ran root `just shipped-schemas` after both tasks were merged. It
  regenerated `simplified-schema/lib/generated/shipped.json`,
  `darkmatter/lib/generated/shipped.json`, and
  `claudine/lib/generated/shipped.json`; `globals.lifecycle.json` was
  unchanged. This is earlier than the plan, which leaves the artifact write
  to Phase 2. Without it, the revision bump and the `sequence.yaml` edits
  leave the freshness tests red, and Phase 1's test gate cannot pass. Phase
  2 runs `just shipped-schemas` again after its schema edits.
- The first `just test` run failed only `test_placement::repository_test_placement`:
  `lib/src/diagnostics/registry.rs` had 835 production lines, over the
  800-line limit. I moved the `CODES` table, unchanged, into a new
  `diagnostics/registry/codes.rs` and re-exported it from `registry.rs`.
  The test passes on its own.

### Phase 1 checkpoint and gates

- Parser contracts agree. `reserved::tests::advice_places_every_reserved_executable_and_option`
  ties the advice scope's executables and options to `EXECUTABLE_KEYS`
  and `TASK_OPTION_KEYS`. The `no_executable` snapshots list compose,
  inline-compose and prompt through `noun()`. `task_grammar.rs` checks
  that each executable/form row of the option table matches what parsing
  accepts. The plain-target matrix covers literal, quoted and `{{ }}`
  `->`/`::` (accepted) and top-level suffixes (refused).
- Gates, run sequentially with no subagent running:
  - `claudine`: `just test` gave 15737 passed and 16 skipped, none at or
    above 5 s (load average about 16–19 during the run), on the second run.
    The first run stopped on the `registry.rs` line limit, fixed as
    described above. `just lint` and `just check-tier-coverage claudine`
    both exit 0.
  - `simplified-schema` (changed directly): `just test` gave 2676 passed,
    none slow, and `just lint` exits 0.
  - `darkmatter` (changed directly): `just test` gave 18764 passed (this
    includes `darkmatter-lsp`'s `claudine_*` registration parity tests),
    none slow, and `just lint` exits 0.
  - Dependents: `cargo check --workspace --all-targets` is clean, with no
    errors and no warnings. `claudine-contract` runs inside claudine's
    `just test`. The other crates that depend on Simplified Schema or
    Darkmatter (research, messenger, the `*-cli` crates, test-toolkit)
    never match on the new enum variants, and the Darkmatter change only
    adds a descriptor, so no further runs were needed.
- `just publish-skills` (claudine) republished `use-claudine` after the
  `sequences.md` caller-skill edit.
- Cross-OS: not run. The phase adds parser, grammar and schema metadata
  with no path, process or OS-specific code; the classifier reads the
  extension case-insensitively, the same on every OS. CI covers the
  other environments.
- No skipped or pre-existing failures remain. The agent reported a
  clippy finding that existed before this change and appears only under
  `--features claudine-cli/test-fixtures` (`needless_borrows_for_generic_args`
  in some `dry_run_*` test files); `just lint` does not enable that
  feature and passes.

## Phase 2

Phase 2 makes `isolated` take effect. Schemas now mark which keys a parent
never passes to a child. Darkmatter reads those marks, as a sticky union
across every schema layer, and filters child inheritance by them at all four
entry points. Darkmatter also gains the Rule 12 data-defaults layer.

### Resolve Isolated Keys

- `simplified-schema`: added a public `PropertyDef::is_isolated()`, so a
  template (unresolved) root can be read without lowering it.
- `darkmatter/lib/src/markdown/schemas/isolated.rs` (new):
  - `darkmatter_baseline_isolated_keys()` reads the shipped `fm` definition
    once per process (a `OnceLock<Arc<BTreeSet>>`).
  - `isolated_keys_in_json` follows root `anyOf`/`oneOf`/`allOf` arms and
    local `$ref`s, bounded at depth 16.
  - `isolated_keys_in_root` reads the inline arms of a template root.
- Where the keys are read, so a lower layer's marker is never lost:
  - each `TriggerLayer` records its keys from the unpruned payload, and from
    the template root, before `without_properties` and `checked_layer` drop
    anything;
  - `BaselineSchema` carries its keys and shares the process-wide `Arc` when
    the registry is the shipped one;
  - `EffectiveSchema::isolated_keys()` is baseline ∪ triggers ∪ document,
    kept by phase projections and by YAML-document schemas.
- `DarkmatterSchemas::isolated_keys_for(markdown)` is a lightweight path that
  does not assemble the merged schema:
  - it reads the document `$schema`: a resolved schema's JSON, or the
    template root while its slots are unresolved;
  - it reads every matched registered and root-registry trigger, mirroring
    `pending_templates_for`;
  - a document schema that fails to load adds nothing, but the trigger and
    baseline keys still apply.
- `PreparedSchemas::isolated_keys_for` memoizes that result once per document
  and always unions in the baseline keys, so a caller with no baseline
  configured, or with a broken or deferred `$schema`, still isolates
  `prologue`, `ctx`, and the other controls.

### Annotate Host Schemas

- `fm.yaml`: the 16 Decision 3.3 controls are marked `isolated`. The six
  partial keys stay unmarked.
- Claudine's `shared.yaml`, `linking.yaml` and `document.yaml`: every control
  except `agent` and `model` is isolated.
  - Union library types (`hash`, `allowed-tools`, `tools`, `skills`,
    `compatibility`, `argument-hint`) carry the marker at their use site; see
    the decisions list.
  - `shared.yaml` declares `default-values: object(isolated)`.
- `inline-composition.yaml`: the null-arm `prompt` and `sections` are
  isolated.
- `sequence-document.yaml`:
  - `sequence`, `template` and `$state` are isolated;
  - it adds isolated `kind`, `replace`, `tags` and `draft`;
  - it does not redeclare `title`, `description` or `metadata`, which avoids
    `dm.host.trigger_conflict`.
- `formal-sequence-file.yaml`:
  - extends `common-attributes`, so YAML roots type `agent`, `model`,
    `default-values` and the lifecycle events;
  - drops its own `description`, using the shared one;
  - isolates `kind`, `template`, `$schema`, `$state`, `sequence`, `replace`,
    `tags` and `draft`.

### Prepare Default Origins

- `ComposeOptions::with_data_defaults(CallerInputRecords)` and
  `data_defaults()` are public. Both fingerprints (graph identity and the
  cache key) encode each default's value and origin.
- `util::apply_data_defaults` runs after the setters and before the caller
  projection, at all three preparation sites:
  - `prepare_document` (normal and passive composition);
  - the two pre-flight preparations in `collect.rs`.
  It fills a key only when the key is absent or `null`, marks the value as
  data, and records the `Supplier::data_default()` supplier.
- The winning records go to `data_default_winners`. In
  `caller_input_records` they displace the base records, so file values
  (top-level or nested) resolve from the default's origin.
  `PreparedSchemas::adopt_data_defaults` refreshes the caller origins used by
  `match()` judgments.
- `directive_child_request` clears both fields for every child. A child
  inherits the value its parent took.

### Filter Child Inheritance

- `inherited_child_options` filters by the parent's isolated set. The
  hardcoded `prologue`/`epilogue`/`ctx` list is gone.
- How each entry point gets the set:
  - **runtime transclusion** (body `::file`, prologue, epilogue) passes it
    from `phases.rs`;
  - **`as_markdown`** takes it from `nested.rs`'s caller state;
  - **pre-flight** (`collect.rs`) and the **reference graph** (`graph.rs`)
    read `ComposeReport.isolated_keys`. Only inline-pre passes set that
    field, as they set `body_data`. Without it, both fall back to the
    baseline set.

### Regenerate Schema Artifacts

- Root `just shipped-schemas` regenerated `darkmatter/lib/generated/shipped.json`
  and `claudine/lib/generated/shipped.json`.
- `simplified-schema/lib/generated/shipped.json` and
  `claudine/lib/generated/globals.lifecycle.json` had no changed inputs and
  stayed byte-identical. `PREPARATION_REVISION` stays at 6, from Phase 1.
- All three per-area `just shipped-schemas --check` runs passed.

### Behavior changes found by the suites

- `ignore_invalid` no longer passes from parent to child: Decision 3.3
  isolates it. These tests encoded the old inheritance and were updated to
  the new behavior:
  - `darkmatter::l1 reference_report::each_document_copy_records_whether_it_tolerates_invalid_inclusions`;
  - claudine-cli `dry_run_independent_references` (renamed
    `a_child_decides_its_own_ignore_invalid_under_a_tolerant_parent`);
  - claudine-cli `dry_run_one_row_per_cause` (the child now writes its own
    `ignore_invalid`).
  `claudine/docs/cli/sequence.md` described the old inheritance and was
  corrected.
- These tests pinned schema spellings that now include `(isolated)` and were
  updated:
  - the content-policy fixture's baseline line;
  - `base_schema_end_to_end`'s `mode` check;
  - `meta_schema_phase5`'s `$schema` check;
  - the DMLS and Claudine lifecycle-inventory prefix filters, which now
    accept `stack(isolated)@…`.
  The recursive-schema goldens were re-blessed. The only change in them is
  the 16 `x-darkmatter-isolated` markers.
- The first `fm.yaml` header comment added a bare `#` line. DMLS reads the
  file as Markdown, so that line became a second empty heading
  (`dm.links.duplicate_heading`). The note moved inside the `fm` type as an
  indented comment.

### Requirement → test mapping

| Requirement | Test |
| --- | --- |
| Sticky union: the document redeclares a trigger control without the marker | `darkmatter::l1 isolated_keys::a_document_redeclaring_a_trigger_control_without_the_marker_keeps_it_isolated` |
| Template trigger pruned by `without_properties` | `isolated_keys::a_template_trigger_keeps_the_isolated_control_the_document_redeclares` |
| Registered host `checked_layer` drops a declaration | `isolated_keys::a_registered_host_keeps_the_isolation_of_the_declaration_its_checked_layer_drops` |
| Broken document `$schema` still isolates trigger keys | `isolated_keys::an_unresolvable_document_schema_still_isolates_the_trigger_controls` |
| Baseline fast path, shared `Arc`, and document additions | `isolated_keys::the_baseline_isolates_its_controls_and_a_baseline_only_document_shares_its_set` |
| 16 baseline controls; the six partial keys stay inheritable | `schemas::isolated::tests::the_baseline_isolates_its_sixteen_processing_controls_and_no_partial_key` |
| Reading through root arms and `$ref`; bounded recursion | `schemas::isolated::tests::{marked_properties_are_read_through_root_arms_and_local_refs, a_self_referencing_schema_terminates}` |
| Every Claudine control isolated except `agent`/`model`, in every document class, with both readings agreeing | `claudine::l1 sequence_schema::every_claudine_control_is_isolated_but_agent_and_model` |
| YAML sequence root isolates its controls and types `default-values` | `sequence_schema::a_yaml_sequence_root_isolates_its_controls_and_accepts_default_values` |
| No host-trigger conflict; shared `hash` stays shareable | `claudine::l1 claudine_schemas` (whole file, including `hash_imported_twice_accepts_both_stored_forms_at_each_use`) |
| Runtime `::file` from body, prologue and epilogue; the six partial keys; a baseline-free request | `darkmatter::l1 isolated_inheritance::runtime_transclusion_from_the_body_prologue_and_epilogue_filters_isolated_keys` |
| `as_markdown` entry point | `isolated_inheritance::as_markdown_filters_isolated_keys` |
| Pre-flight entry point | `isolated_inheritance::preflight_discovery_filters_isolated_keys` |
| Reference-graph entry point | `isolated_inheritance::the_reference_graph_filters_isolated_keys` |
| Default path vs child-authored path from distinct directories | `darkmatter::l1 data_defaults::a_default_file_resolves_from_its_origin_and_an_authored_one_from_the_document` |
| Nested file occurrences | `data_defaults::nested_file_occurrences_in_a_default_resolve_from_its_origin` |
| An explicit null clears a value before the fallback; defined inputs win | `data_defaults::an_explicit_null_clears_a_value_before_the_fallback_and_a_defined_value_wins` |
| Expression-shaped data is never scanned | `data_defaults::a_default_is_data_and_is_never_scanned` |
| A required key is satisfied before schema judgment | `data_defaults::a_required_key_is_satisfied_by_a_default_before_the_schema_judges_it` |
| Same phase order in passive preparation | `data_defaults::a_passive_preparation_takes_defaults_in_the_same_order` |
| Defaults are not passed to children | `data_defaults::a_child_inherits_the_value_its_parent_took_never_the_fallback` |
| Default origin is part of cache identity | `context::options::tests::data_default_origin_participates_in_graph_and_cache_identity` |
| Artifacts are fresh | `shipped_artifacts` in all three areas, plus `just shipped-schemas --check` |

The inheritance and data-default tests were checked by mutation:
- disabling the isolation filter fails all four entry-point tests;
- dropping the winner records fails both origin tests;
- leaving defaults on children fails the child test;
- not marking a default as data fails the scanning test.

### Verification

- `just test` and `just lint` pass in simplified-schema (2,676 + 2,251
  tests), darkmatter (18,784 tests, which includes darkmatter-cli and
  darkmatter-lsp), and claudine (15,739 tests). No L1 test took 5 s or more.
  The host load average was 14–19.
- `just check-tier-coverage claudine` passes.
- `just shipped-schemas --check` passes in all three areas.
- Dependents, run one after another:
  - `cargo check --workspace --all-targets` is clean;
  - claudine-contract (48) and messenger-cli (133) ran in full;
  - claudine-gen (18 of 254: schema, lifecycle, registration and generated
    tests), messenger (69 of 228) and research (74 of 607) ran the
    schema, compose and Markdown tests. All passed.
- No cross-OS check was run: no path, process, or OS-specific code changed.

## Phase 3

Phase 3 adds the passive provider-default reader, the Pi and Kilo metadata
fix, the overlay predicate, and the invocation cache. Nothing in model
selection calls the reader yet; Phase 5 wires it in.

### What was built

- **`provider/default_model/`** (new, in `claudine` lib):
  - `get_default_model(Provider, &DefaultModelContext) -> DefaultModelLookup`
    is the public entry point. It works in two steps:
    - **Plan** (`plan.rs`) builds each provider's candidates in precedence
      order from the context alone, without reading anything. That lets the
      tests check the macOS and Windows paths from a Linux host. Each
      provider's matrix is a `DefaultModelSpec` in `plan::specs`.
    - **Read** (`read.rs`) reads the candidates in that order:
      - stat first; a missing file, or a missing folder on the path, counts
        as absent;
      - a directory, FIFO, or socket is `NotAFile`;
      - a file over 1 MiB is `TooLarge` and is not read;
      - on Unix the file is opened with `O_NONBLOCK` and its handle is
        checked again before at most 1 MiB + 1 bytes are read.
  - Parsing by format:
    - JSON and inline variables use strict `serde_json`, with
      `DuplicateScan` run first.
    - `.jsonc` uses `biscuit_file::Json5`, with `DuplicateScan` run first.
    - TOML uses `toml`.
    - YAML goes through `serde_yaml_ng::Value`, which refuses a repeated key
      and a second document.
  - A reason gives a line and column, or an I/O error kind. It never passes
    on a parser message, because some of those quote the text.
  - The shared field rule for the model value:
    - an absent or `null` key, or blank text, moves on to the next path;
    - text is trimmed and returned;
    - any other type is `InvalidType`, charged to that candidate, and the
      lookup moves on.
  - Pi merges `defaultModel` and `defaultProvider` independently across its
    files, then writes `provider/model`.
  - `project_config_included(provider, args)` and
    `project_config_included_in_format(provider, format)` say whether a
    launch reads project files. They find Pi's `--no-approve` (any of its
    spellings) through the CLI switch catalog. Prediction and execution
    should both ask this.
- **The matrix is reached through a new required trait method,
  `ProviderBehavior::default_model_spec`.** Each of the ten `behavior.rs`
  files returns its spec. This adds no `match Provider` site, so the
  dispatch guard needs no allowlist entry.
- **`DefaultModelCache`** (`cache.rs`) lives on `InvocationContext`:
  - read through `default_model(provider, ctx)` and `default_models()`;
  - the key holds provider, platform, home, cwd and repo, the project
    switch, and the value of every variable in the spec;
  - cwd and repo are set to none for a provider that reads no project
    files, or when the launch excludes them;
  - a variable over 1 MiB is stored as one shared `Oversize` marker, so
    the value is never copied;
  - concurrent misses on one key run one read, through a per-key `OnceLock`;
  - `take_unreported` reports each `(provider, source)` once per
    invocation.
- **`DocumentEnvironment::get_ignoring_ascii_case`** matches a name the way
  Windows does: the exact spelling first, then the lexically first spelling
  that matches ignoring case. `DefaultModelContext::var` uses it only when
  the platform is `Windows`.
- **`config.provider_default_unreadable`** is registered as `info`. The
  registry now has 73 codes. `UnreadableConfig::detail()` carries
  `provider`, `path`, `kind`, and `reason`.
- **`OverlayPlan::hides_native_config()`** is the spec's predicate. It
  delegates to `plan::hides_config(materialized, selector)` so that a
  selector the catalog does not hold can be tested too.
- **`json_duplicates.rs`** is the crate-private home of `DuplicateScan`,
  moved out of `sequence/data.rs`. The sequence data errors are unchanged:
  `duplicate_error` stays in `data.rs`.
- **Provider metadata.** `model_env_vars: []` is pinned, with reasons, in
  `overrides/{pi,kilo}.yaml`. Running `cargo run -p claudine-gen -- generate --yes`
  changed exactly the two `data.rs` lines plus `docs/providers/catalog.json`,
  and `claudine-gen check` reports all clean. The `claudine providers
  generate` command forwards to this same generator, and it has no
  `--check` flag; the generator's `check` subcommand is the equivalent.
- **Regenerated `docs/providers/dispatch-inventory.json`.** The new test
  modules added recorded, exempt fixture sites (0→78, 19→20, 27→35). No
  production site was added.

### Requirement-to-test mapping

All tests are L1 lib unit tests in `provider/default_model/tests.rs` unless
another file is named.

| Requirement | Test |
| --- | --- |
| The audited order for all 10 providers (Linux) | `every_provider_plans_its_audited_linux_order` |
| Redirect variables move only their own layer | `location_variables_redirect_their_layer_only`, `a_spelled_out_false_keeps_kilo_project_config` |
| An exclusive redirect ends the search; invalid `KIMI_CODE_HOME` skips the legacy files | `an_exclusive_root_ends_the_search` |
| An invalid path variable gives an info entry and is never a candidate; a blank one is unset | `a_relative_path_variable_is_reported_and_never_read` |
| Windows paths, mixed-case variables, `;` lists, no guessed `C:\ProgramData` | `windows_paths_and_variables_follow_windows_rules`, `platform_absoluteness_is_judged_on_the_text` |
| macOS Application Support and the Goose legacy folder | `macos_reads_application_support_and_the_goose_legacy_folder` |
| Case-insensitive lookup: exact spelling, then lexical; Unix stays exact | `windows_variable_names_ignore_ascii_case_exact_spelling_first` |
| 32-directory bound, repo root inclusive, unrelated or unknown root, lexical sibling | `an_upward_search_stops_at_the_repository_root_or_32_directories` |
| Single-directory project: repo root, then cwd | `a_single_directory_project_prefers_the_repository_root_then_the_cwd` |
| Project switch and Pi `--no-approve` | `excluding_project_config_drops_every_project_candidate`, `pi_structured_launches_ignore_project_settings` |
| The cache key covers every variable a plan reads (guard) | `every_variable_a_plan_reads_is_in_its_cache_key` |
| Each provider reads its user default (control) | `every_provider_reads_its_user_default` |
| Each provider's model field is wired to the shared rule | `every_provider_skips_a_model_that_is_not_text` |
| Field shapes: absent, null, blank, `null` document | `absent_null_and_blank_models_name_nothing` |
| Wrong type for the document, a parent, or the field | `a_document_or_parent_of_the_wrong_type_is_the_files_error` |
| Precedence, the persisted env override, falling past a malformed file | `a_higher_file_wins_and_a_broken_one_is_passed_over` |
| Nearest directory wins; nothing above the root is read | `the_nearest_project_directory_wins_an_upward_search` |
| The audit's four-level Kilo case | `kilo_finds_a_root_config_four_levels_up` |
| Kimi's two generations | `kimi_prefers_the_current_layout_and_falls_back_to_the_legacy_one` |
| Pi merge, prefixing, provider alone, structured launch | `pi_merges_its_two_settings_across_files` |
| Inline variable position and strict JSON | `inline_configuration_is_read_after_the_managed_files` |
| Document shapes per loader (duplicate, trailing content, format syntax) | `each_format_refuses_what_it_forbids_and_accepts_what_it_allows` |
| No config text echoed (files and inline variables) | `a_reason_never_quotes_configuration_text` |
| Located reason | `a_parse_reason_names_the_line_and_column` |
| Exactly 1 MiB is read; 1 MiB + 1 is not; inline over 1 MiB | `a_file_of_exactly_1_mib_is_read_and_one_byte_more_is_not`, `inline_configuration_over_1_mib_is_not_parsed` |
| Not a file, `NotADirectory`, non-UTF-8, FIFO (Unix), symlink (Unix) | `a_directory_where_a_file_belongs_is_not_a_file`, `a_file_where_a_folder_belongs_means_the_candidate_is_absent`, `text_that_is_not_utf8_is_a_parse_problem`, `a_fifo_is_refused_without_blocking`, `a_symlink_to_a_regular_file_is_read` |
| Machine-wide files (rebased test root) | `machine_wide_files_are_read_on_unix_hosts` |
| Registered info code with its detail keys | `the_finding_is_an_informational_registered_code`, `diagnostics::registry::tests::catalog_covers_the_ratified_count` |
| Repeat reuse, invalidation, unrelated variable, oversize marker | `a_repeated_lookup_reads_nothing_again`, `a_lookup_input_change_reads_again_and_an_unrelated_one_does_not`, `oversized_variables_share_one_entry` |
| Concurrent group-leg reuse: one cold read | `concurrent_lookups_of_one_input_read_once` |
| Each exact source reported once, per provider | `each_unreadable_source_is_reported_once_per_invocation` |
| Pi and Kilo env vars; the other seven keep their order | `provider::tests::model_env_vars_name_only_model_selectors` |
| Overlay: materialized config relocation, additive, no-op, config-neutral | `provider_overlay::tests::{a_materialized_config_root_overlay_hides_native_config, an_additive_inline_plan_leaves_native_config_in_sight, a_plan_with_no_reason_hides_nothing, only_an_exclusive_config_relocating_selector_hides_native_config}` |

File tests use a private home. The machine-wide `/etc` and `/Library` paths
are rebased onto the test's own directory through a `#[cfg(test)]`
thread-local (`plan::MACHINE_ROOT`), so a file installed on the host never
answers.

### Measurement (Rule 23)

The measurement ran from a temporary in-process test, removed afterwards.
It used `get_default_model` uncached, with a fresh lookup per sample and 20
samples per case in one process, against local fixture configs: a user file
for each provider, with the cwd one level below the repository root. The
host load average was 2.1 on 16 cores.

| Case | Median | Max |
| --- | --- | --- |
| Claude | 9.5 µs | 535 µs |
| Codex | 9.5 µs | 186 µs |
| Gemini | 11.0 µs | 34 µs |
| Goose | 16.3 µs | 230 µs |
| KimiCode | 8.5 µs | 31 µs |
| OpenCode | 19.6 µs | 173 µs |
| QwenCode | 10.7 µs | 28 µs |
| Kilo | 36.8 µs | 49 µs |
| Pi | 10.3 µs | 40 µs |
| Antigravity | 7.3 µs | 14 µs |
| Kilo, the audit's four-level case | 58.5 µs | 74 µs |
| Kilo four-level, cached reuse | 1.8 µs | (1 cold read, 20 reused) |

Every median is far under the 10 ms bar, so no correction was needed.

### Targeted suites

- 106 lib tests passed: default model, overlay, provider registry,
  diagnostics registry, sequence data, and document environment.
- The source guards passed: `context_construction_guard`,
  `path_lookup_guard`, `yaml_serializer_guard`,
  `diagnostic_detail_conformance`, and the dispatch guard. The dispatch
  inventory file was regenerated as described above.
- `claudine-gen`'s `committed_generated_artifacts_match_phase_1_byte_baseline`
  pins the bytes of every generated artifact, and it failed on the first
  full run. The intended metadata change had altered three of them, so their
  hashes in `gen/tests/fixtures/generated-artifact-baseline.json` were
  re-pinned: `docs/providers/catalog.json`, `provider/kilo/data.rs`, and
  `provider/pi/data.rs`. The other twelve are unchanged. Earlier catalog
  regenerations updated this file the same way.
- `just lint` first failed on `clippy::type_complexity` for one test-case
  table in `default_model/tests.rs`. A named `RedirectCase` alias fixed it,
  and the module's 41 tests were rerun and passed.

### Gates

| Gate | Result |
| --- | --- |
| `just test` (claudine) | Pass: 15,785 run, 15,785 passed, 16 skipped; none at or above 5 s |
| `just lint` | Pass |
| `just check-tier-coverage claudine` | Pass: 0 stranded |
| `just cross-check claudine --os windows` | Pass: 7,515 passed, 6 skipped, on the first attempt |

The first `just test` run stopped on the byte-baseline test above, with 82
tests not run. It was rerun in full after the re-pin.

The `just test` run covered all of claudine's dependents:
`claudine-cli` (5,484 tests), `claudine-contract` (48), and `claudine-gen`
(254). No package outside the area depends on `claudine`.

No pre-existing failures were found, and no tests were skipped beyond the
suite's standing skips.

### Docs

No `docs/` page was changed. The reader is not yet consulted by any command,
so no user-visible behavior changed in this phase. The provider-default
topic page and the `use-claudine` text belong with Phase 5 and Phase 6,
where the lookup becomes observable. `.claude/skills/claudine/module-map.md`
records the new module and states that it is not yet wired into model
selection.

## Phase 4

- Mapped the file-loader and dispatch changes to L1 CLI tests with the shipped
  schemas and real files, including a JSON5 root calling a JSON child, NDJSON
  row order, and a duplicate-key refusal before execution. The existing
  `list_sequence_routes` suite covers Markdown states, whole wrappers,
  authored row validation, list refusal, and inline operation classification.
- Mapped caller precedence and isolation to L1 graph and execution fixtures
  spanning authored state, explicit inputs, inherited defaults, and nested
  documents. The CLI fixtures observe values after launch through lifecycle
  output. Deferred routing requires a runtime state write, reference
  resolution from the authoring file, and validation before child effects.
  Agent availability is checked on the public graph and through headless CLI
  preflight before the first task.
- The focused L1 run passed all nine Phase 4 cases. It exercised rank and
  explicit-null fallback on the public graph, branch-local agent evidence,
  direct JSON5 and NDJSON roots, duplicate-key refusal, a late standalone task
  reference, mixed cycles, matching inline and referenced runtime values, and
  refusal before the root initializer for a known missing descendant.
- The branch advanced during implementation. Commit `fafe6c8a8` included
  earlier Phase 4 changes already written in the shared worktree. The file
  inventory covers those changes in addition to the later working-tree edits.
- Verified the inline and whole-list versions of both Markdown call routes
  with the real CLI and fake provider. The fixtures check both emitted
  prompts, inherited defaults, explicit isolated inputs, initialization,
  sequence outputs, and inline write-back. In-process tests check that input
  discovery reaches the same targets through inline and referenced scopes.
- The 117-case recovery slice passed the executable-wrapper probe and retry
  suites. Five focused newer cases passed with no slow tests. They cover
  input discovery, missing and invalid descendants before initialization,
  inherited agent defaults, and independent schema and body findings.
- The CI scope calculator (`git status --porcelain --untracked-files=all |
  awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`) selected
  `claudine`, `claudine-cli`, `test-toolkit`, `darkmatter`,
  `darkmatter-cli`, and `darkmatter-lsp` with `change_class=package`.
  Claudine packages have source changes. The other packages were selected
  by the calculator's suite-input and test-input mappings. Cargo manifests
  identify only `claudine-cli` and `claudine-contract` as direct
  dependents, and the Claudine gate runs both.
- Published the caller skill and regenerated the lifecycle diagnostic
  catalog. Tier coverage reported no stranded tests. The Windows
  comparison recipe creates a temporary commit, so Windows evidence is
  left to CI under this phase's instruction against staging and committing.
- The schema validator matrix measured 4.663 s in the focused rerun and
  crossed 5 s in the package run. Split it into two bounded batches
  with every existing case retained.
- Targeted CLI coverage in `sequence_frozen_graph` includes
  `data_root_json5_mapping_runs_nested_generic_prompt`,
  `data_root_ndjson_rows_run_in_file_order`,
  `data_root_rejects_duplicate_keys_before_a_task_runs`,
  `caller_values_rank_equally_in_inline_and_referenced_sequences`,
  `fallback_file_values_keep_the_origin_of_their_author`, and
  `an_authored_value_equal_to_a_fallback_remains_defined_on_the_next_call`.
  The data readers and schema validators retain their existing format and
  input-shape tests. The CLI tests verify the new entry-point wiring against
  those shipped readers, including written output and refusal before an effect.
- The deferred dispatch cases check the task-file origin, mixed and
  same-executable cycles, unapproved shells, and known missing descendants
  before child initialization. The public graph test
  `agent_evidence_respects_order_and_parallel_sibling_scope` checks prior
  writes, a null clear, isolated call boundaries, and parallel siblings.
  The dry-run fixtures cover both warning codes and a control for each.
- The 152-test initialization slice passed, including
  `a_known_nested_shape_error_precedes_root_initialize` and both cases of
  `known_agent_refusal_blocks_root_initialize_and_earlier_tasks`. The
  earlier schema matrix was replaced by `task_when_schema_shapes` (2.760 s)
  and `container_loop_schema_shapes` (2.712 s) with no lost cases.
- An intermediate broad run shared the build target with lint and began
  recording missing fixture observations after lint replaced the CLI binary.
  It was interrupted after 10,886 tests. The observation tests passed when
  rerun with the correct build. Final build-dependent gates run serially.
- The fallback rank regression exercises both native and quoted numbers.
  A child can coerce the fallback for its own use while the next document's
  authored number still takes precedence. The updated inline and referenced
  template test also proves both templates read the same call-site default.
- A manual run reproduced a later file input resolving a runtime write from
  the sequence's directory. The two L1 cases of
  `a_runtime_file_value_keeps_its_writers_directory` now pass in 0.828 s and
  0.991 s. Runtime snapshots, group merge, and pass checkpoints carry the
  author's source. A container preserves the prepared file projection
  until a subsequent runtime write changes the input.
- Updated the existing provider and referenced-state tests whose fixtures
  expected a caller setter to override `with:` or a nested document's
  authored value to override its caller. Tests of document-owned provider
  selection now supply a sequence fallback. The whole executable wrapper
  tests retain their existing coverage and behavior.
- The executable dispatch tests in `sequence_frozen_graph` are
  `deferred_sequence_resolves_from_the_task_file_at_its_turn`,
  `deferred_sequence_detects_a_mixed_prompt_and_sequence_cycle`,
  `deferred_sequence_detects_a_cycle_of_sequence_calls`,
  `a_deferred_target_cannot_run_an_unapproved_shell_or_initialize`, and
  `a_deferred_sequence_checks_known_agents_before_its_initializer`.
  They observe the executed step or the refusal and absence of child effects.
- The post-launch state tests include
  `a_task_file_input_shadows_the_same_named_runtime_write`,
  `a_task_file_input_shadows_the_same_named_sequence_cli_setter`,
  `a_nested_documents_rows_read_caller_values_then_runtime_writes`, and
  `a_coerced_fallback_stays_a_fallback_on_the_next_call`. The public graph
  test `caller_fold_clears_pins_before_using_task_and_owner_defaults`
  checks explicit null against a pinned selection. The Markdown route tests
  `yaml_prompt_call_runs_a_markdown_sequence_with_filtered_caller_inputs`
  and `yaml_sequence_call_runs_an_inline_markdown_sequence_after_its_initialize`
  run inline and whole-list cases. Provider coverage includes
  `a_called_markdown_body_uses_the_inherited_agent_default_without_a_provider_flag`
  and the human and JSON snapshots for both agent availability codes.
- The first full run stopped at its failure limit after 13,353 of 16,263
  tests, with 20 failures and no slow tests. Updated the provider-tail,
  model, derived-provider, and explicit-input expectations to exercise
  the Phase 4 precedence. Renamed the explicit-input test module to
  `task_input_precedence` and kept coverage for sections, file targets,
  standalone task files, groups, nested calls, lifecycle shell approval,
  and the blacklist. The model and provider-tail fixtures now place the
  sequence's selection in the fallback channel.
- Reproduced `argv_reaches_every_sequence_step_and_a_proxy_target` alone
  and restored positional argument inheritance through the shared schema.
  `an_isolated_argv_keeps_the_tasks_own_positional_value` proves that a
  child can still isolate this input. The shipped schema isolation tests,
  `claudine_document_controls_are_isolated` and
  `a_yaml_sequence_root_isolates_its_controls_and_accepts_default_values`,
  cover the Markdown and YAML declarations. `just shipped-schemas`
  regenerated the Claudine schema artifact.
- `a_late_with_shadows_the_setter` reproduced a discovery failure when a
  caller supplied a missing file but the task's explicit input would
  choose a valid one from a prior step's output. The exact test now passes
  in 2.269 s and checks dry-run and live execution. Approval defers the
  explicit input during discovery, and the task uses the actual output.
  The full 30-test recovery slice passed.
- The post-recovery affected-scope result adds `simplified-schema` through
  schema artifact test inputs. The directly changed packages, Cargo
  reverse dependency, and change class are unchanged.
- The 103-test compatibility slice passed across preflight and execution
  parity, referenced prompt checks, provider tails, and wrapper sequences.
  Its first candidate selected 629 tests, so the filter was narrowed to
  modules and cases that exercise the changed paths.
- Before restarting the suite, ran the existing schema supplier test
  `a_schema_row_for_a_sequence_supplied_value_has_no_document_position`
  alone. Its CLI setter case was mislabeled as a task `with:` value. The
  caller fold now preserves the supplier along with the file origin, and
  the test passed unchanged in 2.017 s. The three old launch-origin cases
  now check that schema-isolated `interactive` and `timeout` values stay
  with the caller when supplied by initialization, a prior task, or a
  setter. Their input fixtures are unchanged. A 53-test slice passed for
  launch, retry, and file provenance and for preflight of late inputs.
- The public graph assertions are L1 synthetic tests for precedence,
  isolation, ordered agent evidence, and malformed tasks. The L1 CLI
  fixtures exercise the real binary, shipped schema, file loader, and
  filesystem. They verify selected prompts, output written to disk, and
  refusal before side effects at those boundaries. Provider processes in
  these fixtures are controlled recorders. The phase does not change their
  wire protocols. The existing malformed-source matrix checks the four
  loader coordinates and a previewable control. The root loader tests
  exercise JSON5 comments and trailing commas, newline-delimited records,
  YAML duplicate rejection, and a nested JSON call through the new entry.
- The next full run completed all 16,265 selected tests in 10m 39s.
  It found five outdated provider review fixtures and recorded no slow
  tests. Each failure reproduced in isolation. Updated the tests for
  nearest sequence defaults, late explicit inputs, model override
  precedence, editable rows with null agent hints, and empty-list refusal.
  The additional CLI case
  `identity_dynamic_with_null_agent_uses_default` verifies that a late null
  clears both pinned agents and that the composed prompt and launched
  provider use the declared fallback. The review slice passed all 18 tests.
- The review fixture updates also changed the provider references recorded by
  the generated dispatch inventory. The drift check reproduced in isolation.
  Regenerated `claudine/docs/providers/dispatch-inventory.json` with the
  documented update switch and reran the same test normally. It passed in
  0.316 s. The reference change is in the review tests.
- Final Linux gates: `just lint` passed, including the 15 diagnostic
  guards. Claudine's `just test --max-fail 20` passed all 16,266 selected
  tests in 10m 41s, with none at or above 5 s. The separate
  `just test-slice 'package(=claudine-contract)'` run passed all 48
  tests for the direct dependent.
- `just check-tier-coverage claudine` found zero stranded tests. Nextest
  listed the 16 existing ignored L1 tests below. They are measurement
  tests and the doctor lookup subprocess fixture.
  - `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_a4_group_step`
  - `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_c1_group_leg_state`
  - `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_c3_container_snapshots`
  - `claudine doctor::path::tests::child_reports_its_lookup`
  - `claudine pipeline_spike::tests::prediction::pipeline_spike_c7_literal_hint_prediction`
  - `claudine pipeline_spike::tests::prewarm::pipeline_spike_c6_prewarm_batch`
  - `claudine-cli::l1 completion_perf::perf_compose_empty_partial_meets_target`
  - `claudine-cli::l1 completion_perf::perf_compose_long_prefix_meets_target`
  - `claudine-cli::l1 completion_perf::perf_enter_compose_partial_meets_target`
  - `claudine-cli::l1 completion_perf::perf_inline_compose_empty_partial_meets_target`
  - `claudine-cli::l1 compose_ttff_perf::compose_emits_first_stderr_byte_within_budget`
  - `claudine-cli::l1 system_prompt_perf_bench::bench_raw_darkmatter_compose_passes`
  - `claudine-cli::l1 system_prompt_perf_bench::bench_request_topology_probe_and_reuse`
  - `claudine-cli::l1 system_prompt_perf_bench::bench_resolve_and_prepare_step_by_step`
  - `claudine-cli::l1 system_prompt_perf_bench::bench_system_prompt_resolution_cold_and_warm`
  - `claudine-cli::bin/claudine completion::schema_completion::tests::x2_spike::x2_spike_alternative_walks`
- The full Linux run had zero remaining failures. Phase 4's four plan
  tasks, implementation log, source inventory, and Phase 5 handoff are
  complete. Both frontmatter blocks parsed through `md get`.

## Phase 5

- Flag projection regressions use the shipped binary and isolated documents (L1, F2 at the argv and schema boundary). Cover shorthand and named provider conflicts, both setter forms including null, help and the opaque tail, and data fallback versus defined Markdown and data setters. Recording provider stubs witness the selected child and its arguments (F1 for the provider protocol).
- Model selection is checked through dry-run provenance and recording-child argv, environment, and prompt text (L1). Cover caller and task inputs, environment and document tiers, data and schema defaults, passive provider config, replacement and additive overlays, native model arguments, and the display-only default. Existing passive reader tests provide the file-format robustness matrix. This phase consumes that reader without adding a parser.
- Dry-run tests check human and JSON exit status, model-required failures, informational deduplication, and absent launches and lifecycle effects. Existing focused grammar, nested source, owner state, and harness rebuild tests cover the graph and retry boundaries.

- Caller flag projection is complete. The six conflict tests returned usage status 2 in real and dry modes, including explicit null. The sequence recording tests showed the same flag as defined input on Markdown and as a fallback on data, and the native argv test preserved the provider tail.
- The warning-only test reproduced exit 2 before the change. The focused model test then exposed a root planning path that removed the caller's model record when `initialize` wrote the same key. Retaining the record kept the caller model for the inherited call, the task model for a `with` call, and the environment model after an explicit null.

- The canonical focused library gate ran 109 tests for passive defaults, selector precedence, grammar, nested document inputs and owner state. All passed.
- Model forwarding was witnessed in recording children for Codex and Gemini without `--repo`, and for non-interactive OpenCode. The additive OpenCode overlay case stayed native in interactive mode. Claude's configured model reached `ctx.model` with no generated flag or child `MODEL`. A native override reached both argv and child `MODEL` without a duplicate switch.
- The dry-run fixture suite includes the shared configured-default informational finding with a clean control. The deduplication test reads an invalid project setting twice and proves successful fallthrough to the configured home model, no raw config in output, and status 0. The warning-only test, model-required error tests, conflict cases and simulated-terminal `--silent` test pin statuses 0, 1 and 2.
- The scope calculator reported `change_class: package` with source packages `claudine`, `claudine-cli`, and `darkmatter`. It also schedules an input-only test-toolkit lint cell. The Claudine test and lint gates are required.
- The full runs exposed two caller handoff regressions. An older library caller can supply a model through `CallerInputLayers::set_overrides` without a separate record. A proxied prompt can receive its agent through the task's inherited defaults. The exact existing regressions `composition::sequence::preflight::provider_dependencies_tests::caller_setter_overrides_stay_static::direct_root` and `compose_caller_file_provenance::a_task_file_input_shadows_the_same_named_sequence_cli_setter` passed after those paths were fixed. The new recording test `sequence_planned_model::sequence_proxy_targets_keep_the_data_fallback_and_their_own_model` passed in 1.493 s and asserts both the inherited model and the adopted document's own model in child argv and environment.
- The ambiguous data-task provider test now proves that a root fallback flag cannot override the task's defined provider list. The diagnostic names `with.agent`, and editing that input to a single provider clears the error. The updated exact test passed. Warning-only cases for selected rows, templates, and data files now expect status 1 and continue checking their authored locations and diagnostic text.
- `just check-tier-coverage claudine` listed all Claudine test targets and found no stranded tests. During a focused run concurrent with its build, `dry_run_body_mode::rejected_standalone_task_group_does_not_register` took 5.168 s. The one-test rerun took 3.173 s. The load average was 15.67 at the start of the exact reruns on a 16-core host, following the concurrent build. The full gate uses ten test workers without concurrent builds.

| Phase 5 requirement | Targeted tests and public evidence |
| --- | --- |
| Caller flag conflicts and projection | `dry_run_check::caller_shorthand_agent_conflicts_with_shorthand_flag`, `caller_json_agent_conflicts_with_shorthand_flag`, `caller_shorthand_agent_conflicts_with_named_flag`, `caller_json_agent_conflicts_with_named_flag`, `caller_shorthand_model_conflicts_with_model_flag`, and `caller_json_model_conflicts_with_model_flag` cover both setter shapes, both provider spellings, and real and dry invocation. `sequence_task_providers::a_markdown_flag_defines_the_agent_while_a_data_flag_supplies_a_fallback` records launches from both formats. Existing argument-parser tests pin help precedence and flag ordering. |
| Model precedence and inheritance | `sequence_planned_model::a_data_model_flag_only_replaces_the_root_fallback`, `a_markdown_model_flag_survives_runtime_writes_and_yields_to_a_task_input`, and `sequence_proxy_targets_keep_the_data_fallback_and_their_own_model` check the actual child arguments and environment. `dry_run_check::a_schema_model_default_is_a_tier_five_input` checks the rendered model and its source. |
| Configured identity and forwarding | `sequence_planned_model::a_configured_default_reaches_context_without_a_native_model_switch` and `a_native_model_tail_owns_child_argv_and_model_env` distinguish rendered prompt identity and child model delivery. `level1_provider_overlay_home::compose_codex_mcp_forwards_the_configured_model_without_repo_mode` and `compose_gemini_mcp_injects_servers_under_the_gemini_cli_home_root` check replacement overlays for composition. `codex_mcp_injects_servers_into_the_config_codex_home_names` checks the bare-wrapper route. `commands::exec_prep::tests::a_configured_opencode_model_stays_native_under_an_additive_interactive_overlay` covers the additive control. `level1_provider_overlay_home::opencode_requires_a_configured_model_for_a_noninteractive_composition` checks refusal and successful config discovery. `markdown::compose::context::runtime::model_identity_tests::explicit_model_identity_survives_environment_updates` checks the context contract. |
| Passive findings and exit codes | `dry_run_check::a_warning_alone_exits_one`, `configured_model_info_is_deduplicated_without_affecting_exit_status`, and `silent_dry_run_refuses_a_missing_agent_even_when_stderr_is_a_terminal` check the public exit codes, no effects, and human or JSON diagnostics. The `config.provider_default_unreadable` finding/control fixtures and snapshots verify the registered code and severity. |
- The authored selection guard still validates raw types before applying inputs. The existing compose and inline-compose `raw_hints::*interactive_hint_of_the_wrong_type_beside_a_setter` tests first witnessed a launch under the invalid input and then passed individually after the guard was restored.
- `sequence_planned_model::data_flags_project_into_json_roots_without_writing_them::case_1_json` and `::case_2_json5_list` check a JSON mapping and a JSON5 root list through the binary. Both record the flag model at the fallback prompt, the authored model at the other prompt, and unchanged source file bytes. The Codex composition and bare-wrapper overlay tests also passed, with model argv and `MODEL` present at both provider entry points.
- Further suite coverage verified ordering across ordinary composition, staged initialization, retry, and root sequence lifecycle handoffs. The schema verdict keeps its early position when caller inputs consist only of selection flags. Model requirements for documents with an initialize stage wait for stabilized launch settings. Root handoffs now carry their data defaults through the existing isolation rules. The bare OpenCode model refusal keeps its error block before the wrapper header.
- Schema fixtures that deliberately had an invalid `agent` under a provider flag now exercise their intended boundary using an unoverridden invalid control. The separate empty-agent-list tests invoke the documents without a provider flag. The existing direct-compose missing-include test now supplies a recording fixture provider so it reaches that document check.

- The final lint run passed for Claudine, its CLI, catalog types, contract adapter, and generator. It also passed the diagnostic transport and lifecycle documentation guards.
- The default Claudine L1 profile excludes the following existing opt-in cases. The list was verified against the area test build.

  - `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_a4_group_step`
  - `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_c1_group_leg_state`
  - `claudine composition::sequence::task::tests::pipeline_spike::pipeline_spike_c3_container_snapshots`
  - `claudine doctor::path::tests::child_reports_its_lookup`
  - `claudine pipeline_spike::tests::prediction::pipeline_spike_c7_literal_hint_prediction`
  - `claudine pipeline_spike::tests::prewarm::pipeline_spike_c6_prewarm_batch`
  - `claudine-cli::l1 completion_perf::perf_compose_empty_partial_meets_target`
  - `claudine-cli::l1 completion_perf::perf_compose_long_prefix_meets_target`
  - `claudine-cli::l1 completion_perf::perf_enter_compose_partial_meets_target`
  - `claudine-cli::l1 completion_perf::perf_inline_compose_empty_partial_meets_target`
  - `claudine-cli::l1 compose_ttff_perf::compose_emits_first_stderr_byte_within_budget`
  - `claudine-cli::l1 system_prompt_perf_bench::bench_raw_darkmatter_compose_passes`
  - `claudine-cli::l1 system_prompt_perf_bench::bench_request_topology_probe_and_reuse`
  - `claudine-cli::l1 system_prompt_perf_bench::bench_resolve_and_prepare_step_by_step`
  - `claudine-cli::l1 system_prompt_perf_bench::bench_system_prompt_resolution_cold_and_warm`
  - `claudine-cli::bin/claudine completion::schema_completion::tests::x2_spike::x2_spike_alternative_walks`

- A concurrent test listing rebuilt a binary during the full suite, which nextest briefly could not execute. The remedy was an exact rerun followed by a serial full gate.
- The interrupted test passed alone in 1.095 s. The subsequent serial `NEXTEST_TEST_THREADS=10 just test` ran all 16,280 selected Claudine L1 tests in 14 minutes 31 seconds. Every selected test passed, with none at or above 5 s. The 16 exclusions above were the existing ignored cases.
- The root workspace test wrapper rejected the feature arguments for a single selected package before running any test. The downstream pass uses each package area's standard `just test` recipe with a package filter, and a test-name filter for the larger Darkmatter packages.
- Downstream selection was based on the affected scope's direct reverse dependencies and searches for consumers of the changed APIs. Claudine's contract adapter and generator were already in its full gate. The larger Biscuit Terminal CLI, Messenger library, Research, and Sniff CLI did not have tests using the changed selection or context APIs. The three Darkmatter checks passed 4 library tests for model context, hashing, and the frontmatter hook, 1 CLI test for inherited context during transclusion, and 15 language-server tests for registered codes and detail completion. No selected test was slow.
- Biscuit Icon CLI passed 99 L1 tests. Biscuit Speaks CLI passed 105 L1 tests, with `cli_test::real_cli_speaks_with_kokoro_provider` excluded by its tier marker. Both runs recorded zero slow tests.
- Messenger CLI passed 133 L1 tests, and Playa CLI passed 25. The 382 selected Darkmatter and downstream tests all passed with none at or above 5 s. The scoped runs excluded unrelated targets and tests as described above.
- `just publish-skills` installed the updated `use-claudine` skill. Its research-summary step reported the existing undeclared `err` in the plugins summary, and skipped the empty steering summary. Publication exited successfully and produced no tracked summary changes.
- Phase 5 is implemented and ready for review. Linux L1, lint, tier coverage, and the downstream checks passed. The plan and log frontmatter were read back with `md get`.

## Phase 6

The worktree already contained earlier-phase implementation changes at entry. I
recorded the initial file status so the Phase 6 inventories can identify this
phase's edits while the affected-scope check still considers the complete tree.

The fleet migration crosses the repository artifact and CLI boundaries. The
existing declared L1 research artifact suite will exercise the actual
coordinators through the built CLI (F2), using isolated configuration and
provider stubs. It will check the authored placement of selection defaults,
row order and names, model and provider prediction, and absence of provider
launches. The original root-level selection fields serve as the failing
migration input. The template coordinator and excluded fleets use the same CLI
path. Documentation changes are checked against the running implementation
and caller skill publication. No parser or persistence code is planned.

The Hooks artifact check failed on the original root fields before the
migration. The migrated artifact reached the built CLI's model assertions.
Agent Errors and Steering then exposed a separate CLI regression with their
original lifecycle shell templates, including
`claudine providers steering check '{{seq.slug}}'`. The preview prepared the
prompt without its graph reference's deferred shell roots. The existing
artifact cases preserve the complete authored inputs and check the passive
CLI result and absence of launches across the real file boundary (F2, L1).
Darkmatter's shell grammar and approval policy are unchanged.

The L1 research artifact slice passed all 32 tests at or below 5 seconds.
It exercised the 20 migrated coordinators, the coordinator example, and the
three unchanged coordinators. Agent CLI and Reasoning Level use the
OpenCode rotation with a preview-time `assigned` setter. Non-Interactive
Sessions passed all row assertions as one run but took 6.110 seconds alone
(6.313 seconds in the earlier slice). Its persistent CLI check now covers
the two halves in separate tests, at 4.079 and 3.510 seconds in the slice.
The in-process graph check still reads the complete roster.

The Darkmatter and Simplified Schema guides now cover property-level
metadata, optional and union forms, baseline-free inheritance, and the
file origin of a taken data default.

Claudine's author guides now describe the shipped selection inputs,
diagnostics, exit statuses, and model provenance. The new provider defaults
topic gives each provider's candidate order, paths, redirects, and format.
The installed use-claudine skill composes that matrix from the topic.
`just publish-skills` passed in Claudine and Darkmatter. I read the installed
use-claudine, use-darkmatter, and use-dmls files and checked that the model
table, literal expressions, and isolation examples survived composition.
The Claudine summary publisher reported existing plugin-summary advice
and skipped the steering summary because its composed body was empty.
No generated repo summary changed.

The built CLI also ran the inline and referenced examples in the sequence
guide. Both rendered `2`, then the child schema kept its `1` with
`isolated`, and explicit `with` supplied `3`. The built `md` composed the
frontmatter transclusion example with `--deny all`, keeping `audience`
local and then accepting it through the directive setter.

The root command
`git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
returned `change_class: package` and packages `claudine`, `claudine-cli`,
`darkmatter`, `test-toolkit`, `claudine-gen`, and `darkmatter-cli`.
That reflects the full uncommitted tree, including earlier-phase sources.
The Phase 6 Rust changes are private to the CLI and its L1 artifact target;
no downstream Rust consumer depends on the changed preview function.
`just check-tier-coverage claudine` passed with zero stranded tests.

Targeted coverage in `research_sequence_artifacts.rs`:

- The existing per-fleet graph cases now check selection-key placement,
  provider and model predictions, roster order, and passive operation in the
  built CLI. `hooks` failed on the original coordinator. `agent_errors`
  and `steering` failed on the original row-bound lifecycle shell inputs
  before the preview fix and passed after it.
- `coordinator_example_previews_the_model_config_roster` exercises the
  first fenced template example with the actual Model Config row prompt.
- `sandboxing_coordinator_previews_its_own_body` exercises the excluded
  Markdown body coordinator without supplying a research prompt setter.
- `non_interactive_sessions_remaining_rows` covers the second half of the
  long roster in addition to the original case's first half.

No new loader, deserializer, or persisted representation was introduced.
The shipped-artifact suite uses the declared `claudine-cli::l1` target
and needs no real terminal or credentials.

The Claudine `just test` gate ran on Linux and passed all 16,283 selected
tests, with 16 outside selection. Two tests passed above five seconds
under load (22.81 across 16 logical cores). Exact-name rechecks cleared
both under the allowed timing procedure:

| Test | Full run | Alone |
| --- | ---: | ---: |
| `shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::agent_permissions` | 5.030 s | 4.618 s |
| `shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::signals` | 5.296 s | 4.552 s |

No test reached ten seconds. The affected-scope check limited Phase 6
source to `claudine-cli`. It also selected documentation-reader checks
in Darkmatter and Test Toolkit, which receive targeted verification.

`just lint` passed in Claudine, including transport and lifecycle-document
guards. The phase-only resolved CI plan selected Darkmatter documentation
readers. I ran the 11 named library tests and the CLI test
`compose_file_interpolate::shipped_caller_skill_sources_parse_with_their_interpolate_options`
as separate `just test-slice` runs. Both passed below five seconds.
The Test Toolkit `just test` run narrowed to
`active_ci_authority_matches_the_retirement_contract` passed. Its
`just archive-path-guard` companion passed both checks. The area does
not implement the `_test_local_all` route required by `test-slice`, so
the exact filter was supplied through `BISCUIT_TEST_NARROW`.

The scope calculator shows no reverse dependency of the Phase 6 source
change. The test seam uses the existing cross-platform fixture binary
on the declared L1 profile. Cross-OS checks are part of the Phase 7
verification plan.

All 16 Claudine skips were existing `#[ignore]` entries for subprocess
fixtures or opt-in measurement tests. The nextest target listing identified
these names:

- `claudine` / `composition::sequence::task::tests::pipeline_spike::pipeline_spike_a4_group_step`
- `claudine` / `composition::sequence::task::tests::pipeline_spike::pipeline_spike_c1_group_leg_state`
- `claudine` / `composition::sequence::task::tests::pipeline_spike::pipeline_spike_c3_container_snapshots`
- `claudine` / `doctor::path::tests::child_reports_its_lookup`
- `claudine` / `pipeline_spike::tests::prediction::pipeline_spike_c7_literal_hint_prediction`
- `claudine` / `pipeline_spike::tests::prewarm::pipeline_spike_c6_prewarm_batch`
- `claudine-cli::l1` / `completion_perf::perf_compose_empty_partial_meets_target`
- `claudine-cli::l1` / `completion_perf::perf_compose_long_prefix_meets_target`
- `claudine-cli::l1` / `completion_perf::perf_enter_compose_partial_meets_target`
- `claudine-cli::l1` / `completion_perf::perf_inline_compose_empty_partial_meets_target`
- `claudine-cli::l1` / `compose_ttff_perf::compose_emits_first_stderr_byte_within_budget`
- `claudine-cli::l1` / `system_prompt_perf_bench::bench_raw_darkmatter_compose_passes`
- `claudine-cli::l1` / `system_prompt_perf_bench::bench_request_topology_probe_and_reuse`
- `claudine-cli::l1` / `system_prompt_perf_bench::bench_resolve_and_prepare_step_by_step`
- `claudine-cli::l1` / `system_prompt_perf_bench::bench_system_prompt_resolution_cold_and_warm`
- `claudine-cli::bin/claudine` / `completion::schema_completion::tests::x2_spike::x2_spike_alternative_walks`

## Phase 7

- Reviewed the Phase 6 closing commit. It records 16,283 passing Claudine L1 tests, a clean lint gate, and published caller skills. Checked the research migration separately against the 21 paths in its implementation commit.
- Reproduced three provider lookup failures through `get_default_model`: a blank `CODEX_HOME` produced no finding, a blank `KIMI_CODE_HOME` selected the legacy file, and an inline JSON value with one byte of excess whitespace still supplied a model. Validate authored overrides and cap raw bytes before trimming. Keep genuinely unset variables and blank Goose path-list components distinct from invalid single paths.
- Reproduced `default-values: null` passing in a task or formal root, including through the CLI when `--goose` replaced the malformed value. Sequence roots and tasks now share the mapping and reserved-key checks. Absent declarations and empty mappings supply no entries. Null entries in a valid mapping still participate in the established fallback rules.
- Reproduced a reserved `with:` key passing public graph preflight. Authored keys are now rejected there, before lifecycle or task execution. Programmatically supplied tasks retain the runtime check. The existing reserved-key error now has `composition.task_with_reserved` with the authored property and offending key, published through the generated catalog for DMLS.

### Contract evidence

| Requirement | Public test and boundary |
| --- | --- |
| Executable selection, task/leg options, plain targets, class mismatch | Claudine L1 `task_grammar` covers steps, group legs, immutable task references, absent executables, quoted and interpolated delimiters, forbidden suffixes, and the mismatch code. The CLI's `a_malformed_executable_reference_is_located_at_its_value` and `a_compose_task_names_an_inline_compose_document_as_an_error` verify the rendered sites. |
| Sequence shapes, list normalization, and file loaders | Claudine L1 `check_tree_tests` covers mixed and all-invalid rows, recovered siblings, empty or missing lists, malformed YAML and JSON-family files, blank records, and source offsets. Added `markdown_frontmatter_checks_duplicate_keys_and_trailing_syntax_inside_the_fence` with implicit null and a valid Markdown body as controls. The CLI's `malformed_sources_keep_their_loader_coordinates_in_json` and human-report counterpart cover Markdown, YAML, JSON5, and JSONL in one invocation each. `yaml_json_json5_jsonl_and_ndjson_sources_produce_the_same_plan` verifies equal plans through normal CLI invocations. |
| Call mappings and nested state | Extended `default_values_must_be_a_mapping_of_unreserved_keys` for missing, empty, native null, implicit null, and a null entry. Added `formal_roots_and_inline_containers_use_the_same_default_values_validator` and `with_is_located_after_shape_validation_and_rejects_reserved_keys_in_preflight`. The existing `sequence_list_parity` and `sequence_frozen_graph` suites exercise downstream selection and output across representations. Added `null_data_defaults_are_refused_even_with_a_provider_flag`, the `codes::task_with_reserved` snapshot and control, and `a_reserved_task_input_blocks_a_live_sequence_before_initialize` for real CLI wiring and absence of effects or source edits. |
| Authored hints, model fallthrough, provenance, and fatal model requirement | `documents_classify_by_format_and_non_null_markers`, `dry_run_launch_hints`, `sequence_task_providers`, `configured_model_info_is_deduplicated_without_affecting_exit_status`, and `compose_frontmatter_model` cover null versus non-null markers, invalid scalar and list hints, no value versus an informational finding, Tier 6 provenance, and required noninteractive OpenCode models. |
| Provider decoding and environment overrides | The `provider::default_model::tests` L1 suite exercises all ten control fixtures, the four parsers, invalid field shapes and compound merges, bounds, non-regular files, UTF-8, and cache behavior. Added `a_blank_path_override_is_located_and_keeps_ordinary_fallbacks`, `a_blank_kimi_code_home_does_not_consult_legacy_config`, and `goose_skips_empty_and_relative_config_list_entries_and_reads_last_first`. Extended the inline cap test to the exact raw-byte limit and one padded byte over, before checking the lower-priority model's source. Extended Claude and Pi cases with invalid priority fields, and non-UTF-8 and directory cases with observed fallthrough. |
| Editor and terminal | DMLS L1 `reserved_task_input_code_and_key_are_available_to_lifecycle_handlers` uses the installed generated catalog to check completion of the code and detail key and flag a typo. Claudine L2 `level2_tmux_review_screen_silent_fails_before_any_work` uses a detached pane and the existing interactive control fixture. |

The in-process loader and provider cases are L1/F1 at the authored-format boundary. CLI snapshots and marker checks use the shipped executable at L1, with F2 coverage for report rendering and launcher wiring and synthetic providers for offline selection. The language server test uses the shipped registration and LSP process at L1/F2. Detached tmux reaches the actual terminal review boundary at L2/F2. No external provider service is needed for passive configuration lookup. No writer was added to a persisted data format.

The validator audit checked for serde defaults, presence-erasing options, string-filtering maps, defaulted parse results, and discarded errors. The changed mappings inspect authored values before projection. The remaining sequence path lookups that discard errors only build advisory hints or fall back to baseline isolation while normal preparation reports the parse failure. The JSONC reader now propagates a failed raw duplicate scan rather than accepting the already-materialized value. Source and context guard tests remain in their normal suite.

The targeted matrix selected 68 tests, all passing. After adding structured detail to the CLI rendering, all four focused catalog and refusal tests passed. Both default lookup and caller-mapping regressions were reproduced before their implementation changes. Markdown, YAML, JSON5, and line-delimited controls and negatives passed in the targeted matrix. The path row passed for absent, blank, relative, redirected, and exclusive overrides, with Goose's empty and mixed-validity list components checked separately. The default-map row passed for absent, empty, null entry, whole null, wrong type, and reserved keys across the task, leg, file, formal root, and inline routes. The read-limit row passed for strict JSON and inline env, JSONC, TOML, YAML, over-limit data, non-regular files, and invalid UTF-8.

The Linux performance sample used a fresh public lookup (no Claudine memo) 101 times per provider over temporary fixtures and warm filesystem caches. It used the Windows path plan to avoid hardware and machine-wide config reads. Medians in milliseconds were Claude 0.008, Codex 0.008, Gemini 0.008, Goose 0.009, Kimi 0.008, OpenCode 0.013, Qwen 0.008, Kilo 0.020, Pi 0.009, and Antigravity 0.007. Kilo four directories below the repository root was 0.056 ms.

### Gate findings

- The first full Claudine gate found a declaration-write test that expected the invalid task to pass preflight and a diagnostic source guard that required a representative of the new code. The declaration test now asserts the typed preflight refusal. A separate runtime test still injects invalid values into a prepared task. Added the reserved-key diagnostic to the source guard corpus. Both exact tests passed.
- The full Darkmatter gate exposed pre-existing drift between the `ctx.model` schema description and the generated block previously updated in the documentation. Updated the schema description to match explicit host identity precedence and regenerated the Darkmatter and Claudine schema artifacts. The exact documentation guard and the DMLS catalog test passed.
- The Simplified Schema corpus test did not supply the existing `markdown-sequence-state.yaml` import required by the Claudine trigger. The exact reproduction failed and the test passed with the shipped schema supplied by an `include_str!` in the test.
- macOS reproduced the launch-refusal snapshot mismatch in isolation. The fixture used live font detection even though it pinned color and width. It now pins the plain glyph alongside those capabilities.
- The initial detached tmux tests still invoked a Markdown file containing task executables. The fixture now runs a YAML task list with a nested Markdown body sequence so the long row still exercises body-provider selection. The focused free-text model test passed with the actual recorded provider and model. The silent test checks the reported task trail and its exit status, and verifies neither a provider nor the hidden steps ran.
- Claudine's caller skill was republished with `just publish-skills` and the installed sequences page was checked. Publication emitted its existing warnings about an undeclared `err` in the plugin summary and an empty generated steering summary.
- The prescribed `claudine providers generate --check` spelling is unavailable in this checkout. The generator's read-only `claudine-gen check --area <absolute Claudine directory>` passed against all ten providers. It reported an existing freshness warning for the Unchained AI models-catalog input. The generated provider outputs matched.

- The six detached tmux review tests passed together on Linux with the terminal backend required. They cover both model editors, the read-only provider, layout and scrolling, Esc and Ctrl+C cancellation, and the noninteractive refusal with the nested trail. The generator selected zero tests under the `review_screen` filter.
- Simplified Schema's Linux `just test` passed 2,800 default-feature and 2,323 minimal-feature tests. Its lint passed. The recorded default-feature run had zero tests at or above five seconds.
- The three area `just shipped-schemas --check` commands and root `just check-tier-coverage claudine darkmatter simplified-schema` passed. The recursive schema snapshot run passed all 17 checks after the six fixtures were regenerated. Four text fixtures changed only the `ctx.model` description and two digest fixtures changed the serialized length and digest. The read-only provider generation check passed.
- The Linux Claudine rerun that encountered a missing binary was interrupted by a concurrent focused build and its timing record was superseded. The exact affected test passed in a serial run. Later Linux gates were serialized.
- The initial native Windows suite stopped on the outdated diagnostic count. It had 3,151 passes before the failure, 71 at or above five seconds and none at or above ten. Its slowest case, `shell_template_program_approval::prompt_success::short_program`, took 8.497 seconds in that run and 2.342 seconds in isolation with the Git installation path provided. A second Windows attempt uses four nextest workers and the same Git setting. Two Unix-only fixture helpers, two test launch lists, and one timing import were scoped to remove Windows-only compiler warnings.
- The macOS list-test fixture now uses the canonical temporary directory so the read gate sees the same path as the reader even under the system `/var` alias. The Mac's shared Rust installation denied the WASI target addition. The target installed successfully in a private copy of the pinned toolchain.

The CLI report snapshot for `composition.task_with_reserved` records the rejected literal `seq.index` key in `detail.key` and retains the authored `with` location. The whole-null fallback report has a `default-values` property location and a null `detail.key`, since the error concerns the whole declaration. A provider configuration finding names its file or environment source and allows a lower-priority model to resolve.
- The full Linux Claudine run detected dispatch inventory drift. The exact test reproduced it against the committed inventory, then passed after regeneration in the same built binary. The 10 additional sites are all in the provider model test module. The production dispatch policy guard passed separately.
- Verified the 54 changed source, fixture, documentation, and skill files against SHA-256 manifests on the three unattended host copies. Each copy uses the existing Phase 6 commit and the working tree files. No synthetic commit was needed.
- macOS passed both exact list read-gate tests after the fixture correction. The six detached terminal tests also passed on macOS with zero cases at or above five seconds. Simplified Schema passed the same 2,800 default-feature and 2,323 minimal-feature tests as Linux, and its macOS lint passed.
- Three existing CLI fixtures used `count` as a `with:` input. Live execution already reserved that name, and preflight now applies the same rule. The exact tests reproduced the new refusal. The fixtures now use `quantity` and continue to test schema memoization, independent task verdicts, and provider checking under a failed owner.
- Linux Claudine L1 ran 16,293 cases. Its first completed run passed 16,289 assertions, with four reproducible failures and two tests over budget. The four failures were the generated dispatch inventory and the three retired `count` fixtures detailed above. Agent Permissions and Signals preview took 5.245 and 5.832 seconds in the package run (load average 16.84 at one minute, with 16 logical cores). Each now checks the full graph and previews all ten rows in two independent five-row tests. Claudine lint passed.
- Four macOS Claudine tests reproduced individually because one path used `/var` and the comparison path used `/private/var`. The JSON5 row-observation and shared list-route fixtures now place their inputs under the canonical temporary-directory spelling. This follows the same fixture approach as the Darkmatter `TemplateRead` tests.
- Linux Darkmatter passed all 19,216 L1 tests with zero at or above five seconds. The tier filter skipped 10 tests. Darkmatter lint and both standalone archive-path guard tests passed.
- On Linux the original ten-row previews took 4.64 and 4.63 seconds in isolation. The revised Agent Permissions pair took 3.207 and 2.661 seconds, and the Signals pair took 3.140 and 2.592 seconds. All four passed. The regenerated inventory, the three renamed CLI fixtures, the JSON5 row-observation test, and all 23 library list-route tests also passed their Linux slices.
- An additional macOS CLI report test reproduced the temporary-directory alias in its expected `document` and `source`. Its expectations now use `canonicalize_simplified`, which preserves the typed path assertions on all platforms.
- The next Linux Claudine run passed all 16,295 assertions with 16 tests outside the tier filter. Steering took 5.370 seconds at a one-minute load average of 14.99 on 16 logical cores. Generalized the paired previews to all ten-row provider rosters. Each fleet still has exactly one full-graph test, and both complementary previews draw from the same fixture and cover every row. The five-row local runner roster remains one preview.
- macOS found seven earlier caller file-provenance cases where matching physical paths had different spellings. The failure reproduced in an exact macOS CLI test, with a symlinked temporary directory on Linux, and in the new L1/F2 test `a_referenced_task_with_file_survives_an_aliased_repository_path`. Preflight now derives the author's file context from the invocation's repository observation. The regression passed and verified the stub provider received `sub/only-here.md`.
- macOS also found 12 Darkmatter report tests where reference checking and composition counted one occurrence twice. The new public L1 test `a_symlinked_repository_keeps_one_finding_per_inclusion_occurrence` reproduced that difference on Linux with a symlink and two inclusions of one child. Reference finding keys now normalize absolute document and enclosing paths. The separate slots still distinguish the two authored occurrences. This affects finding matching, while display continues to use each report's source path.
- The corrected Darkmatter symlink regression passed on Linux in 0.086 seconds, and all 143 tests in the inclusion-site and CLI reporting slices passed. macOS reproduced the application errors independently of the fixture spelling assertions. The fixes were sent to each unattended host copy alongside the expanded fleet cases.
- The final Linux Darkmatter suite passed all 19,217 L1 tests with zero at or above five seconds, and lint passed. After both symlink fixes, the Linux Claudine file-provenance slice passed all 25 tests with a maximum of 1.777 seconds. The complete research fleet slice passed all 46 cases with a maximum of 4.292 seconds.
- WSL passed both Simplified Schema feature sets and all three package-area lint recipes. Its first full Darkmatter run passed all 19,216 assertions with two timing flags in existing tests, at 5.986 and 6.856 seconds. Its first full Claudine run had the three previously reproduced stale fixtures and 37 timing flags from 5.020 to 7.525 seconds.
- The macOS focused rechecks passed 71 assertions, including all 15 Claudine and 12 Darkmatter failures from the earlier package runs. Four Darkmatter report-matrix cases took 5.410–5.563 seconds in isolation. The matrix now runs JSON and reference reports separately from lifecycle and human reports, with each applicable policy and both controls preserved. Reference-only validation runs once because it never receives policy flags. All 22 revised matrix tests passed on macOS, with a maximum of 4.837 seconds in the six-worker slice.
- All six detached terminal tests passed on WSL. The targeted `review_screen` filter selected zero generator tests, as it did on Linux and macOS. Native Windows validation started once those checks released the shared host.
- Linux Claudine passed all 16,314 L1 assertions with zero timing flags before the two late fixture-only corrections. Linux lint and six L2 review tests also passed. Darkmatter passed the final 19,228 L1 cases and lint after the report matrix was split. All three schema freshness checks, the provider generation check, tier coverage, both archive guard tests, and `git diff --check` passed.
- Native Windows reproduced `contextual_errors::compose_transclusion_cycle_renders_file_chain` with the original fixture. It stopped at provider selection because the fixture installed a Unix executable in a Windows command directory. The fixture now uses the same portable shim as the adjoining contextual-error cases. Its cycle and path assertions remain unchanged.
- `context_command::context_footer_no_availability_claims` and `context_command::context_no_markdown_parsing_artifacts` each spawned all four report modes and were slow in both macOS and Windows package runs. The regular, values, expressions, and side-effects routes each now have one `context_*_report_text` test that checks both stdout and stderr from one normal CLI invocation.
- Linux downstream coverage passed Biscuit Speaks CLI (105), Messenger's research validation target (31), Messenger CLI (133), and Playa CLI (25). The root Biscuit Icon CLI recipe rejected its single package with features configured, so its area slice was selected for the retry. Claudine's area recipe already covers `claudine-contract` and `claudine-gen`. The larger Biscuit Terminal CLI, Sniff CLI, and Research suites contain no consumers of the changed symbols, so there were no matching downstream tests there.
- The Biscuit Icon CLI area slice passed all 99 tests with its normal features. The final Linux fixture-only slices passed the cycle report in 0.735 seconds and all four `context_*_report_text` cases in 0.472–0.499 seconds. Claudine lint and the three-area tier gate passed after those fixture edits.
- macOS Darkmatter passed all 19,232 final L1 tests with zero timing flags. Its lint passed with the private pinned `wasm32-wasip2` installation. The 22-test split report matrix ran before that full gate and also passed without timing flags.

### Report examples

| Input | Observable result |
| --- | --- |
| `with: {seq.index: 1}` on the fixture `review` task | JSON error `composition.task_with_reserved` at `seq.yaml:6:28`, `detail.property` of `sequence[0].with.seq.index`, and `detail.key` of `seq.index`. Provider and input checks are reported as unavailable, and live execution leaves the initialization marker absent. |
| `default-values: null` on a formal root with `--goose` | Exit 2 with `composition.default_values_invalid` at line 2 of `seq.yaml`, `detail.property` of `default-values`, and a null `detail.key`. The authored document is preserved. The control with `default-values: {}` exits 0. |
| `CODEX_HOME` set to two spaces over a valid default Codex configuration | `config.provider_default_unreadable` for `CODEX_HOME` with `InvalidPath`. The selected model is `fallback`, and its source is the fixture's `home/.codex/config.toml`. The unset control yields the same model with no finding. |

### Final macOS evidence

Darkmatter passed 19,232 L1 tests with zero timing flags and passed lint. Claudine passed 16,313 L1 assertions and lint. The Claudine package run recorded nine timings from 5.011 to 7.382 seconds. Seven retained cases each passed alone in 2.530–3.850 seconds. The two replaced context tests were superseded by four one-invocation cases, all passing in 0.731–0.780 seconds on the final fixture. The portable transclusion cycle fixture passed in 1.025 seconds. Simplified Schema passed both feature sets and lint. All six detached review tests passed.

### Portable task-input fixture

The second native Windows Claudine run completed 15,058 cases. Ten assertions failed and 31 passing cases reached five seconds. Nine failures used the shared `task_input_precedence` fixture and reported `Command not found: 'echo'`; the tenth used the already corrected cycle fixture. `an_initialize_write_is_approved_over_the_setter` reproduced the failure alone after preflight approved the command. The fixture now installs the same compiled `echo` executable as the frozen-graph and referenced-state suites, so the direct spawn exercises the actual precedence assertion. All 22 cases passed in the final Linux slice. The maximum was 3.701 seconds.

The corresponding macOS slice passed all 22 cases. Native Windows lint then identified an existing `collapsible_if` in Sniff's Cygwin registry reader. The equivalent let-chain preserves the hive and registry-view order and retains the same behavior for a missing, empty, or nonempty value. The 25 Linux `programs::windows_shells::tests` cases passed, including the registry-root selection fixture.

### Standalone finding identity

The native Windows `a_unc_base_keeps_its_native_data_spelling_and_shows_relative_slash_paths` fixture took 13.886 seconds. The path correction had moved canonicalization into the key builder for host-supplied findings. That API can receive a synthetic UNC path, and canonicalization tried to contact its server. The new public L1 regression `findings_portable_paths::identifying_a_standalone_reference_keeps_the_supplied_source_spelling` failed on Linux because it observed the target name instead of the supplied alias. Standalone findings now retain the supplied spelling without filesystem access. Alias matching between composition and reference traversal still normalizes local absolute paths and keeps Windows share paths as written.

The Linux report slice passed all 158 cases after the change. It includes the standalone key regression, the earlier symlinked inclusion regression, and the complete affected reporting matrix. Linux lint passed. The two conditional Darkmatter fixture edits together passed 12 tests on Linux and macOS. They retain the Unix unreadable-path test and the alias variant where those fixtures are available.

Darkmatter's final Linux `just test` passed 19,229 cases with zero timing flags and 10 tier exclusions. macOS passed the same 158-case final slice and reran lint, including the Zed WASM check. Sniff's Linux lint and the tier check for Claudine, Darkmatter, Simplified Schema, and Sniff passed. All three shipped-schema checks and the read-only provider generation check passed again. The generator retained its freshness warning for the upstream model catalog.

Compared the migration commit with the plan's list. It contains exactly 20 coordinator documents and `_TEMPLATE.md`. The three excluded coordinators are unchanged and this phase has no edits in the research tree.

The native Windows Darkmatter package run passed 19,142 assertions with 10 tier exclusions. Five timings were flagged. The UNC fixture took 13.886 seconds before the fix. The other four were `other_families_report_their_positions_and_no_reference_details` (6.315 s), `compose_approval_failure_keeps_a_child_only_warning` (5.433 s), `claudine_generated_verb_calls_run_no_actions_under_editor_requests` (8.520 s), and `sequence_task_guard` (5.195 s). The native processor reported 68% utilization during this run while WSL shared the rig.

The final Linux Claudine slice passed all 105 cases, including the new diagnostic code and its live refusal, file provenance, and occurrence-matrix coverage. No case reached five seconds.

Native Darkmatter lint reached a pre-existing 136-byte `TocLinkingError` payload that made `MarkdownError` exceed Clippy's limit. The library test build emitted 290 `result_large_err` errors. A standalone layout check on the pinned Windows Rust toolchain reproduced the 136-byte shape and showed that storing just the invalid-glob message in `Box<str>` reduced it to 128 bytes. The existing TOC-linking snapshots and source-diagnostic tests cover its pattern, message, error code, and authored position.

An external process advanced the branch from `a427c41a8` to `f86e78b4c` during verification. These commits contain the earlier Phase 7 changes and a plan and log snapshot. I made no staging or commit operations. The phase inventories use the original base so they include the files committed by that process as well as the remaining working-tree edits. Verification used host copies of those source files and their final updates.

The final native Claudine binary passed all nine previously failing task-input cases in isolation in 1.788–3.144 seconds. The corresponding cycle case passed in 1.229 seconds. All four one-invocation context report cases passed in 0.998–1.463 seconds. Native Simplified Schema passed 2,799 default-feature and 2,323 minimal-feature L1 tests and lint, with no timing flags. Its default count differs from the Unix count by one platform-specific case.

WSL2 passed the assertions of all 44 focused Claudine rechecks, including the failed cases from the earlier package run. Ten timings remained above five seconds while native Windows was active on the same rig. The subsequent 98-test Claudine and 154-test Darkmatter slices passed with zero timing flags. The cross-traversal symlink regression passed in 0.471 seconds on WSL2.

WSL2 lint passed for both Claudine and Darkmatter. The existing Simplified Schema lint and both feature-set runs had already passed on the same rig.

Native Windows measured the corrected UNC regression at 0.025 seconds. An earlier isolated report invocation failed to build because `winsafe` was unavailable as an rlib and the compiler reported an internal error through kache. The next invocation rebuilt the artifacts and ran its test. Kache's health checks passed and no shared cache settings were changed. The interrupted report case is included in the quiet timing recheck.

The seven phase inventories contain 370 source and test paths and 66 documentation paths. The `effective-baseline-root-union.digest` and `effective-baseline-schema-file.digest` fixtures were retired during the stored-types work in `5acec0ea0`. Their historical entries belong in the cumulative list alongside the subsequent JSON fixtures.

On the third native Windows attempt, the TOC-linked `MarkdownError` warnings cleared. Darkmatter still reported 21 `result_large_err` errors in each affected library build. The remaining types are `DataError` (11 diagnostics), `YamlBlockError` (4), `FrontmatterRepairError` (2), `LeafLocateError` (2), and `FileTreeError` (2). The Darkmatter library step stopped both the Claudine and Darkmatter lint recipes before their remaining targets could complete. I set `os-failing: windows` on the spec after the third attempt.

### Quiet WSL2 timing rechecks

WSL2 passed the 11 remaining timing rechecks in isolation. The quiet run started at load averages 0.00, 0.25, and 1.00 on the 12-logical-processor guest. Native Windows was active on the physical rig during the first measurements. The final portable-path, conditional fixture, and TOC diagnostic slice also passed 24 tests with zero timing flags.

| Test | While the native run was active (s) | Quiet (s) |
| --- | --- | --- |
| `claudine_schemas::task_cancelled_rejects_forbidden_actions` | 5.219 | 4.303 |
| `current_root_migration_guard::the_removed_nesting_appears_only_where_the_allowlist_expects` | 6.142 | 3.434 |
| `dry_run_occurrence_matrix::inline_task_map` | 6.159 | 4.738 |
| `dry_run_occurrence_matrix::inline_task_map_tolerated` | 5.975 | 4.085 |
| `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::success` | 5.167 | 3.786 |
| `dry_run_task_turn_writes::a_leg_of_a_task_file_group_reads_its_entry_events::initialize::matching` | 5.099 | 4.086 |
| `dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::finalize::matching` | 6.746 | 3.892 |
| `loop_break::breaks_from_finalize_and_the_gate_clean_up_exactly_once` | 5.080 | 3.283 |
| `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::remaining_rows::non_interactive_sessions` | 5.969 | 3.500 |
| `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::signals` | 5.369 | 3.567 |
| `sequence_dry_run_parity::a_failed_owners_prompt_task_is_not_previewed` | 5.988 | 3.018 |

### Quiet native Windows timing rechecks

All 12 isolated assertions passed. Nine timings remained above five seconds after the third attempt. The host reported 3% processor utilization on 12 logical processors before the quiet run. The prior report-family duration is from the package run because the first exact invocation could not start the test. Sniff lint and all 24 native Windows shell tests passed. The spec retains `os-failing: windows` for the nine timing failures and the Claudine and Darkmatter lint failures.

| Test | Prior (s) | Quiet (s) |
| --- | --- | --- |
| `claudine_editor_parity::claudine_generated_verb_calls_run_no_actions_under_editor_requests` | 5.284 | 4.955 |
| `compose_report_diagnostics::other_families_report_their_positions_and_no_reference_details` | 6.315 | 3.792 |
| `dry_run_launch_refusals::a_blacklisted_body_shell_line_is_refused` | 5.162 | 5.294 |
| `invalid_trigger_warnings::compose_approval_failure_keeps_a_child_only_warning` | 9.118 | 6.687 |
| `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::agent_permissions` | 5.145 | 5.102 |
| `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::coordinator_example_previews_the_model_config_roster` | 5.849 | 5.181 |
| `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::local_runners` | 5.498 | 5.134 |
| `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::non_interactive_sessions` | 6.218 | 5.851 |
| `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::remaining_rows::non_interactive_sessions` | 5.660 | 5.232 |
| `research_sequence_artifacts::shipped_fleet_graphs_resolve_per_row_prompt_lifecycles::signals` | 5.086 | 4.966 |
| `sequence_list_parity::inline_list_and_load_data_share_prepared_rows_and_live_results` | 6.206 | 6.100 |
| `sequence_shell_templates::forbidden_roots_are_still_refused` | 5.323 | 5.225 |

### Closing verification

Linux and macOS passed the package test and lint gates, with the documented quiet rechecks and final focused slices. WSL2 passed package assertions after the stale fixtures were corrected, all isolated timing checks, the focused final slices, and lint. Native Windows passed the Simplified Schema gates and the focused functional slices. Both native lints that stopped in Darkmatter left their remaining targets unexecuted. The six detached tmux review tests passed on Linux, macOS, and WSL2. Native Windows does not select that Unix-only target. The `review_screen` filter selected zero tests in the generator on the three Unix environments.

Ran `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py` after saving the completion frontmatter. It returned `change_class: package` and `packages: [darkmatter, test-toolkit]` for the remaining working-tree changes. Running the same calculator on the paths changed from `a427c41a8` returned `change_class: package` and `packages: [claudine, claudine-cli, darkmatter, darkmatter-cli, darkmatter-lsp, simplified-schema, sniff, test-toolkit]` for the whole phase. No gate was waived by the scope calculator. The final shipped-schema checks, provider generation check, and `git diff --check` passed. `md get` confirmed the completion properties and matching cumulative inventories in the plan and log, and the implementation and Windows status in the spec.
