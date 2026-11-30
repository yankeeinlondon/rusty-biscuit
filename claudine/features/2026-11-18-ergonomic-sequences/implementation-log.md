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
    `default-values:`, an explicit `null` counts as absent (absent equals null),
    so `default-values: null` is accepted as no defaults. Alternative: ignore a
    null forbidden option, or refuse a null `default-values`. Redo: the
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
message-to-agent: |-
  Phase 1 already ran root `just shipped-schemas` (Simplified Schema
  PREPARATION_REVISION is now 6; do not bump it again in Phase 2). Phase 2
  must still regenerate all artifacts after its YAML annotations and record
  changes. Claudine's `lib/src/diagnostics/registry.rs` sat at the 800-line
  production limit, so the `CODES` table now lives in
  `diagnostics/registry/codes.rs`; add new codes there. `default-values` is
  already a sequence declaration key and a task option (Decision 1.3 table
  is in `registration/sequence.yaml`'s `$key-advice-scope`), and Phase 2's
  "Annotate Host Schemas" must declare `default-values` through the shared
  attributes without conflicting with the task-level declaration.
  Darkmatter `about.rs` and `call_binding/translate.rs` already accept
  `isolated` as an annotation; Phase 2 still owns `isolated_keys`, the four
  inheritance sites, and the `fm.yaml` annotations.
---

# Implementation Log for 2026-11-18-ergonomic-sequences (7 phases)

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
