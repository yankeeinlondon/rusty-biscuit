---
spec: "/home/build/wt/rusty-biscuit/fix-schema-cache/simplified-schema/fixes/2026-12-01-shared-type-copies/spec.md"
plan: "simplified-schema/fixes/2026-12-01-shared-type-copies/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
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
decisions-for-review:
    - |-
        Kept the single named use as the inline control in DMLS's `a_shared_union_hovers_as_its_inlined_alternatives`. The plan asked to rewrite that control with the union's arms written out literally, so it stays inline after named types used once start being stored. A literal spelling does not hover the same way today. A YAML-list union (`left: [ "{ side: number }", "enum(none; required)" ]`) is a property-level union, and hover shows only its first arm (`Type: **object**`), not the list of alternatives. The `|` grouping syntax cannot carry `required` or a description per arm. Only expanding a named reference produces the "one of" hover that the test pins. The test's exact hover string (`Type: one of: … object with side … enum — No shape … Required`) is therefore kept as the pre-change output. It now checks that the Phase 3 presentation projection keeps the old display for a single named use. Alternative: add a literal-arms control and pin its different hover. That would only pin unrelated behavior. If the reviewer prefers it, add that one assertion; nothing else depends on this choice. The test's resolver guard, which asserts that the single-use document has no `$ref`, is expected to flip in Phase 2 and must be updated there.
message-to-agent: |-
    Phase 1 changed no production code. Baselines are in target/shared-type-copies-baseline/ (keep them): the pre-change shipped.json copies for all three owners plus claudine/globals.lifecycle.json, compare.py (normalize | inventory | diff <before-root> <after-root>; a root is either that directory or the repo root), normalized.json, inventory.txt, validation-before.jsonl (140 records from claudine's shared_type_validation_baseline, one JSON object per case and mode), and editor-before.json (the same content as darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json).
    To re-capture validation after a change, run in claudine/: just test-slice 'test(/^shared_type_validation_baseline::/)' --no-capture, then grep SHARED_TYPE_BASELINE and compare with validation-before.jsonl. Records store a generated pointer by its keyword and operand, so a pointer that moves into $defs still compares equal. Arm-relative pointers are resolved inside anyOf/<arm>. Remove the println! from assert_route once parity is recorded (plan: comparison-only output); keep the assertions.
    Expected Phase 2 test updates: recursive_schema_editor::a_shared_union_hovers_as_its_inlined_alternatives asserts that the `single` document is NOT stored (the `(single, false)` pair). Once single-use types are stored, that guard flips; its pinned hover string must stay the same through the Phase 3 presentation projection (see decisions-for-review). The pinned editor golden claudine_lifecycle.json must stay byte-identical after Phases 2–3.
    The Simplified Schema `just test` recipe ignores BISCUIT_TEST_NARROW in its test-minimal half and runs the full minimal suite (~2,300 tests, about 2 s). That is harmless.
---

# Implementation Log for 2026-12-01-shared-type-copies (4 phases)

## Phase 1

Phase 1 makes no production change. It captures the pre-change behavior that
Phases 2–4 compare against: the shipped corpus, a validation report per
Claudine route, and the editor's output for Claudine's `loop` and lifecycle
`bundle` types. Every baseline lives under
`target/shared-type-copies-baseline/` (not checked in; keep it across
sessions). The permanent assertions are in the checked-in tests below.

### Capture corpus

- Copied the working-tree artifacts before any source edit:
  `simplified-schema/shipped.json`, `darkmatter/shipped.json`,
  `claudine/shipped.json`, and `claudine/globals.lifecycle.json`.
- Ran each owner's `shipped_artifacts::shipped_artifact_is_fresh` first
  (`freshness.log`): Simplified Schema (through
  `BISCUIT_TEST_NARROW=… just test`), Darkmatter and Claudine (through
  `just test-slice`) all passed, so the copies are a verified preparation
  baseline.
- Owner revisions: Simplified Schema `PREPARATION_REVISION` 6, Darkmatter 6,
  Claudine 8; wire version 2 everywhere.
- Sizes (bytes on disk): Simplified Schema 7,003; Darkmatter 1,212,723;
  Claudine 2,418,904. Darkmatter's `inline_baseline` compact JSON value:
  439,721 B. These match the plan's starting values.
- Section sizes (compact JSON) and inventory counts (`inventory.txt`):
    - Simplified Schema: 5 envelope definitions (6,124 B).
    - Darkmatter: `named_types` 301,137 B (inventory 11, tables 9);
      `catalog` 165,125 B (6 globals: fm, ctx, current, env, err, timing);
      `baseline` 103,177 B (10 `$defs`); `inline_baseline` 439,721 B;
      `kind_definitions` 21,090 B (7); `functions` 166,506 B;
      `effects` 12,587 B.
    - Claudine: `registered` 1,195,235 B (6 triggers; composition and
      inline-composition with 90 typed / 90 JSON definitions each, the four
      others 96 / 96); `globals` 4,755 B (3 globals plus `current_extension`);
      `kind_definitions` 31,319 B (4); pools: 96 typed entries (628,808 B)
      and 96 JSON entries (555,452 B).
- Comparison tool: `target/shared-type-copies-baseline/compare.py`.
  `normalize` rebuilds each record's pooled typed and JSON tables from its
  digest list in recorded order and keys records as the plan says
  (envelopes and Darkmatter kinds by `identity`, catalog declarations by
  `name`, Claudine kinds and triggers by `path`, globals by `name`, plus
  Darkmatter's `baseline`, `inline_baseline`, inventories, and Claudine's
  `current_extension`): 48 records (`normalized.json`). `inventory` prints the
  numbers above. `diff <before> <after>` compares two corpora record by
  record, opening acyclic local JSON `$ref`s through schema-bearing keywords
  only (cyclic ones stay as back-references). Phase 4 extends it with the
  typed-table and origin comparison. Control: `diff` of the baseline against
  the unchanged tree reports 48 records, 0 differing.

### Capture validation

- New module `claudine/lib/tests/l1/shared_type_validation_baseline.rs`
  (declared in `claudine/lib/tests/l1/main.rs`), built on
  `claudine_schemas.rs`'s `SchemaRepo::discover` and `frontmatter_json`.
- 20 cases, one valid document and one one-edit invalid document per route:
  composition with lifecycle stacks and a `loop` (`loop.max: [bad]`), inline
  composition by `prompt` (`loop.max: 0`) and by `sections` (a `prompt`
  beside `sections`), sequence `level1-valid` and
  `both-triggers-malformed-with` (text inlined from the fixtures), a task and
  a group under `sequence:`, the imported `task@`/`group@` counterparts, and
  the standalone `kind: task` (`name: child`, `sequence: []`) and
  `kind: group` (`tasks: [{ name: leg, shell: 'echo done' }]`) documents;
  the task and group negatives add `cancelled: [{ retry: 2 }]`.
- Modes per case: `Prepared::validate_strict` and `validate_soft` over the
  effective JSON Schema (document directory and fixture context);
  `EffectiveSchema::validate_raw_with_positions` and
  `validate_with_positions`; `validate_for_phase_with_positions` for launch
  and completion; plus the effective schema's per-property origins.
- Each record holds the verdict, converted value and ordered applied
  defaults (path, value, declaring origin) for the prepared modes, ordered
  problems (code, kind, instance path, property, line, column, arm, typed
  evidence, offending keys, hint, attributed default, file-reference detail,
  message, description), and key advice. A generated schema pointer is
  recorded by the keyword it names and that keyword's operand in the run's own
  schema (inside the problem's root-union arm when it has one), never as text.
  Temp roots are replaced with `<tmp>`.
- Permanent assertions: every mode's verdict, and the located report's
  ordered instance paths for each invalid edit (`/loop/max`, `/loop/max`,
  `/sections`, `/sequence/0/with`, `/sequence/0/cancelled/0`,
  `/sequence/0/group/cancelled/0`, `/nested/cancelled/0` twice, and
  `/cancelled/0` twice). All six modes agree on every verdict.
- The first version ran all cases in one test (8.0 s, slow). It is now one
  test per case generated by `route_tests!`, plus `every_case_has_a_test`
  guarding the list against `CASES`; each case takes 1.4–2.4 s.
- Baseline: `validation-before.jsonl` (140 records: 20 cases × 7 entries),
  from `just test-slice 'test(/^shared_type_validation_baseline::/)'
  --no-capture` (`validation-run2.log`, 21 passed). Every generated pointer
  resolved to an operand (no `null` operands).

### Capture editor

- New test `recursive_schema_editor::claudine_loop_and_bundle_keep_their_completion_hover_and_diagnostics`
  in `darkmatter/dmls/tests/l1/recursive_schema_editor.rs`. It installs
  `shared.yaml`, `lifecycle-events.yaml`, `action.yaml`, `document.yaml`,
  `linking.yaml`, and `content-policy.yaml` from `claudine/registration` with
  literal `include_str!` reads, and uses the document `$schema`
  `$extends: common-attributes@./shared.yaml` with `loop: { max: 2, gate:
  [{ info: checked }] }` and a `start` item `{ info, warn, no_error: false }`
  (the `bundle` arm).
- Pinned in `darkmatter/dmls/tests/fixtures/shared_type_editor/claudine_lifecycle.json`
  (a golden file, read by `include_str!`): exact hover text on `loop`, `max`,
  `gate`, a gate item verb, `start`, and the bundle's `info`, `warn`, and
  `no_error`; complete ordered `(label, kind, detail)` completion lists inside
  `loop` (160 items), inside the bundle item (157), and in an empty stack
  item (169); and the one diagnostic for `max: [bad]`
  (`dm.schema.constraint`, its message, `data.instance_path` `/loop/max`,
  and its range, also asserted against the `[bad]` text). The diagnostic
  carries no hint today; the pinned record proves that stays so. On a
  mismatch the test prints the observed record.
- A copy is in `target/shared-type-copies-baseline/editor-before.json`.
- The existing named-object, recursive, and stored-union hover tests are the
  controls. All 20 `recursive_schema_editor` tests pass
  (`editor-run2.log`).
- The plan asked for the single-use control in
  `a_shared_union_hovers_as_its_inlined_alternatives` to declare its arms
  literally. That spelling does not hover the same, so the named single use
  stays (see `decisions-for-review`).

### Requirement-to-test mapping

| Requirement (Phase 1) | Test or artifact |
| --- | --- |
| Verified preparation baseline of all three artifacts | the three `shipped_artifacts::shipped_artifact_is_fresh` tests, run before any edit; copies in `target/shared-type-copies-baseline/` |
| Pooled-table rebuild and per-record matching | `compare.py normalize` / `diff` (control: 0 of 48 records differ) |
| Validation verdicts, conversions, defaults, diagnostics, locations, origins per route and mode | `shared_type_validation_baseline::shipped_routes::*` (20 cases plus `every_case_has_a_test`); records in `validation-before.jsonl` |
| Editor completion, hover, and diagnostic through `loop` and `bundle` | `recursive_schema_editor::claudine_loop_and_bundle_keep_their_completion_hover_and_diagnostics` with its golden file |
| Named-object, recursive, and stored-union hover controls | the existing `recursive_schema_editor` tests (unchanged, all pass) |

Boundary and tier: both new suites are L1 and in-process. Validation goes
through Darkmatter's public `EffectiveSchema` and Simplified Schema's
`Prepared` over a temp repository. The editor test uses the in-memory LSP
harness, so no window or terminal takes focus. The input robustness matrix
does not apply: no loader or reader changed.

### Gates

- `just test` in `simplified-schema/`: 2,729 passed (full features), then
  2,301 passed (`--no-default-features`); no slow tests.
- `just lint` in `simplified-schema/`, `claudine/`, and `darkmatter/`: all pass.
- `just check-tier-coverage` for simplified-schema, claudine, and darkmatter:
  nothing stranded.
- Slices: `claudine` `test(/^shared_type_validation_baseline::/)` 21 passed
  (slowest 2.4 s); `darkmatter` `test(/^recursive_schema_editor::/)` 20
  passed; the `test_layout::` guards in claudine (2) and darkmatter (3) pass.
- Scope: `affected_scope.py` over the working tree reports packages
  `claudine`, `darkmatter-lsp`, `test-toolkit`, `darkmatter`, change class
  `package`. The gates therefore ran; they were not skipped.
- Dependent packages: this phase adds tests only and changes no library
  code, so no downstream package can be affected. No dependent-package run
  was needed beyond the slices above.
- Cross-OS: not run. The new tests only add temp-directory fixtures, and
  their path normalization uses the JSON-escaped path, so it also holds for
  Windows backslashes. CI's per-OS L1 covers them.
- No skipped tests and no pre-existing failures.

## Phase 2

### Select definitions (orchestrator)

- `resolve/graph.rs`: `Graph::shared` now selects every value-reachable, acyclic node whose `is_structured` is true. `seen_sites`, `counted`, and the count predicate are gone from ordinary preparation. Module docs rewritten to match.
- New `resolve/presentation.rs` (`pub mod presentation`): `with_legacy_sharing(run)` sets a thread-local mode with save-and-restore on drop (nests, survives unwinding). Only while it is on does discovery record `AuthoredSite { from, to, source, path }` (`Graph::authored`), and `presentation::retain_repeated` narrows the selection to definitions with two or more distinct authored sites written at the root or in a reachable body. `Sharing::Off` still wins because `expand_imports` only assigns `engine.shared` under `Sharing::Automatic`.
- Defect found and fixed on the way: a template type's returned definition is expanded under the synthetic name `{{ template type }}` (`resolve.rs::TEMPLATE_TYPE_NAME`), whose contract is "never stored". With single-use storage it was stored and lowered to `$ref: "#/$defs/{{ template type }}"`, an invalid URI reference that broke 15 `template_type_*` tests (validator build failures). `Graph::shared` now skips that key.
- Test updates for the new representation (assert the `$ref` plus the `$defs` body instead of an inline copy): `resolve::shared_type_tables::this_inside_imported_file_selects_that_files_type`, `resolve::reserved_namespace::a_supplied_namespace_resolves_among_its_documents_and_records_no_file`, `bundle_resolution::{nested_composition_extends_a_type_imported_from_another_member, an_embedded_bundle_resolves_like_the_installed_one_without_any_file}`, `isolated_constraint::lists_carry_it_on_the_list_property_whichever_side_of_brackets`.
- `template_type_imports::slot_inside_an_imported_named_type_imports_from_that_files_directory` compared a template type against a static alias `State: Person@./types.yaml` byte for byte. A static alias is structured (Rule 1: structure follows aliases), so it is now stored as `State → Person`; a template type's body is unknown at discovery and its use takes `Person` directly. The static control is now `x: Person@./nested/types.yaml`; the test still proves the slot imports from its own file's directory (see decisions-for-review).
- New `tests/l1/shared_selection_projection.rs` (6 tests): single-use stored ordinarily and inlined inside the projection (and the scope ends), two authored sites kept in both modes, a reference written once in a repeated body counts once, same-named types in two files are separate sites, a type reached only through a `function(...)` signature is never stored in either mode, and `Sharing::Off` inlines in both modes. Unit tests in `presentation.rs` cover scope nesting and unwinding.
- DMLS `recursive_schema_editor::a_shared_union_hovers_as_its_inlined_alternatives`: the resolver guard now asserts that ordinary preparation stores both documents' union, and that `with_legacy_sharing` stores only the repeated one. The pinned hover string is unchanged.
