---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/fixes/2026-12-05-built-in-schema-registration/spec.md"
plan: "darkmatter/fixes/2026-12-05-built-in-schema-registration/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
  - darkmatter/lib/src/config/widening.rs
  - darkmatter/lib/tests/l1/main.rs
  - darkmatter/lib/tests/l1/registration_baseline.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
  - darkmatter
message-to-agent: |-
  Phase 1 left golden tests that must keep passing, with no golden edited, through the Phase 3 checkpoint:
  `registration_baseline` in `darkmatter/lib/tests/l1/` and `config::widening::tests::the_shipped_permission_defaults_are_unchanged`.
  Run them with: just test-slice 'test(/^registration_baseline::/) | test(/^config::widening::tests::/)' (in `darkmatter/`).

  - Each global's golden pins its description. In the new namespace files that text is the file's top-level `description`, so the built-in assembly must attach it to the declaration.
  - `env.json` pins a nullable object (`anyOf` null / object) with the description; `$schema: {}` must still lower to that.
  - `document_baseline.json` pins the names and order of the stored shared types (`$defs`), so a different preparation order or sharing mode shows up there. `fm.json` and the `definition-free` entry hold only a length and a digest, because the expanded form is 2 MB; read the diff in `document_baseline.json`'s `shared` entry.
  - Do not bless during Phases 2 and 3. In Phase 4 `err.json` changes legitimately (typed `err`); bless only then, with DARKMATTER_BLESS_REGISTRATION_BASELINE=1, and check that only `err.json` changed.
  - When the sources move, the only edits needed are the schema path and the `include_str!` path in the `widening.rs` test (a wrong `include_str!` path fails the build).

  The working tree also holds uncommitted changes of another fix (2026-12-04-dmls-perf-part2, in biscuit-file, simplified-schema, darkmatter/lib and darkmatter/dmls). They are not part of this fix; leave them alone.
---

# Implementation Log for 2026-12-05-built-in-schema-registration (6 phases)

## Phase 1

### Dependency gate (R1): passes

| Check | Result |
| --- | --- |
| `spec.md` of `2026-12-05-event-templates-own-their-messages` (in `darkmatter/fixes/`) | `implemented: true` |
| `rg LEGACY_DETAIL_USAGE darkmatter/lib/src/` | no match (exit 1) |
| Producer contract index | `PRODUCER_CONTRACTS` in `darkmatter/lib/src/user_events/producer_contracts.rs` |
| Templates | all 158 `darkmatter/user-events/**/event.md` files name `detail` in their frontmatter |

### Baseline goldens

No production code changed. The goldens are under
`darkmatter/lib/tests/fixtures/registration_baseline/`, and no golden may name
a source path: the test fails if one does.

| Behavior a move must preserve | Test |
| --- | --- |
| Catalog order of the six globals | `registration_baseline::the_catalog_declares_the_goldens_globals_in_order` |
| Document baseline, lowered with shared types and definition-free (defaults included) | `registration_baseline::the_document_baseline_is_unchanged` |
| Each global's name, description, lowered definition, and availability in every `md` event | `registration_baseline::the_{fm,ctx,current,env,err,timing}_global_is_unchanged` |
| 30 frontmatter verdicts with their problems and applied defaults, and 7 verdicts for arbitrary `env` values | `registration_baseline::the_validation_verdicts_are_unchanged` |
| The four default permission probes | `config::widening::tests::the_shipped_permission_defaults_are_unchanged` |

- Tier and fidelity: all L1, in-process through the public API. The permission
  test is a unit test because the probe is private.
- The permission golden was extracted from
  `git show HEAD:darkmatter/schemas/darkmatter-config.yaml` by a separate
  script, not copied from the code under test.
- The expanded `fm` lowering is 2 MB, so it is pinned by length and BLAKE3
  digest; the shared form is stored in full.
- Globals are lowered with their acyclic types expanded, so those goldens do
  not pin which types the resolver stores.
- Negative control: changing one type in `timing.json` failed its test at the
  changed line; the file was then restored.
- The input robustness matrix does not apply: this phase reads no new format.

### Verification (Linux)

- Bracket 1: `just test-slice` over the new tests plus the
  `context_construction_guard` and `test_layout` guards: 18 passed.
- Bracket 2: `just test --no-fail-fast` in `darkmatter/`: 20555 passed, 10
  skipped by the tier filter, none slow. `just lint` passes.
  `just check-tier-coverage darkmatter`: no stranded test.
- Bracket 3: skipped. Only test code and fixtures were added, so nothing a
  dependent package can observe changed.
- Cross-OS: no OS-specific, path, or process code changed, so the check is
  left to the final phase.
- The test and lint runs included the uncommitted work of
  `2026-12-04-dmls-perf-part2` that was already in the tree.
