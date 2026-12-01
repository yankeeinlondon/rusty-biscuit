---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/simplified-schema/fixes/2026-12-01-shipped-artifact-size/spec.md"
plan: "simplified-schema/fixes/2026-12-01-shipped-artifact-size/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
  - simplified-schema/lib/src/simplified/types.rs
  - simplified-schema/lib/src/simplified/definitions.rs
  - simplified-schema/lib/src/simplified/mod.rs
  - simplified-schema/lib/src/lib.rs
  - simplified-schema/lib/src/shipped/mod.rs
  - simplified-schema/lib/src/shipped/wire_support.rs
  - simplified-schema/lib/tests/l1/shipped_artifacts.rs
  - simplified-schema/lib/tests/l1/shipped_sections.rs
  - simplified-schema/lib/generated/shipped.json
  - darkmatter/lib/src/markdown/schemas/shipped.rs
  - darkmatter/lib/generated/shipped.json
  - claudine/lib/generated/shipped.json
  - claudine/lib/examples/shipped_read_timing.rs
docs_updated_during_phase_1:
  - simplified-schema/docs/topics/shipped-artifacts.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
  - .claude/skills/simplified-schema/shipped-and-identities.md
packages:
  - simplified-schema
  - darkmatter
  - claudine
decisions-for-review:
  - |-
    The plan regenerates the three shipped artifacts in Phase 3. I ran the
    root `just shipped-schemas` at the end of Phase 1 instead, because the
    wire-version bump to 2 (a Phase 1 task) makes every checked-in artifact
    stale: without regeneration the simplified-schema freshness test (part
    of this phase's `just test` gate) fails, and Darkmatter and Claudine
    would silently fall back to preparing compiled text until Phase 3.
    The checked-in Claudine artifact is therefore version 2 but not yet
    pooled, at preparation revision 7 (9,750,112 bytes); Darkmatter is
    already final at 1,212,723 bytes. Alternative: leave all artifacts at
    version 1 until Phase 3, which keeps the Phase 1 diff smaller but
    leaves the area's test gate red and every intermediate commit stale.
    If the reviewer prefers the plan's order, nothing needs redoing:
    Phase 3 regenerates all three again, and only this phase's commit
    carries the intermediate Claudine bytes.
message-to-agent: |-
  Phase 1 already regenerated all three shipped artifacts (root
  `just shipped-schemas`) after the wire-version bump, so the tree is
  consistent and every freshness test passes at the end of Phase 1.
  Darkmatter's artifact is final (1,212,723 B, revision 6). Claudine's is
  version 2 but unpooled, still at PREPARATION_REVISION 7 (9,750,112 B):
  Phase 2 must bump it to 8 (Rule 2) alongside the pooling code, which will
  make Claudine's freshness test stale until Phase 3 regenerates. New shared
  APIs available: `simplified_schema::DefinitionTable::try_from_ordered_entries`
  / `DefinitionTableError::index()`, and
  `simplified_schema::shipped::{Section::get_with_dependencies, SectionError}`
  (`From<RecordError>` so `?` works). The release baseline is 67,465,687 ns
  (see the log); the temporary probe `claudine/lib/examples/shipped_read_timing.rs`
  is untracked and must stay until Phase 4.
---

# Implementation Log for 2026-12-01-shipped-artifact-size (4 phases)

## Phase 1

### Release baseline (captured before any wire or artifact change)

- host: `build-linux` (Linux 7.0.14-30-pve, 16 cores, load average 0.86 at start)
- toolchain: `rustc 1.98.1 (48a229cea 2026-09-01)`
- probe: temporary example `claudine/lib/examples/shipped_read_timing.rs`
  (`Registry::load(Some(shipped::ARTIFACT))`, refusal checked, timer started
  after the constructor, then `black_box(registry.registered())`, count
  asserted equal to `CLAUDINE_TRIGGER_FILES.len()`); kept for Phase 4 and not
  part of the delivered change
- command: `cargo run --locked --release -p claudine --example shipped_read_timing`
  (no `work-counters`)
- **baseline: first registered read = 67,465,687 ns (≈67.5 ms)**
- artifact sizes before the change (`Path.stat().st_size`):
  simplified-schema 7,003 B; darkmatter 1,657,540 B; claudine 12,201,717 B

### Wave 1 (implemented directly, no subagents)

**Compact atom fields (Rule 3).** `simplified/types.rs::PropertyAtom` now
writes `is_array` only when `true`, `constraints` / `array_constraints` only
when nonempty, and `description` only when `Some` (`present` replaced by
`default` + `skip_serializing_if`). A private `is_false` predicate backs the
boolean. `ty` stays required and `deny_unknown_fields` stays. Serde on the
atom is used only for the shipped wire (no identity or cache hashes its
serialized form), so validator identities are unchanged.

**Typed-table constructor (Rule 4).** `DefinitionTable::try_from_ordered_entries`
plus `DefinitionTableError::{DuplicateJsonKey, DuplicateIdentity}` with
`index()` and the previous messages; re-exported from `simplified` and the
crate root. `shipped/wire_support.rs`'s decoder calls it and maps the error
with `D::Error::custom`; `from_parts` and the decoder's now-unused imports
are removed. The `$defs` key is checked before the identity.

**Dependent sections (Rules 2, 5).** `WIRE_VERSION` = 2.
`SectionError::{Record, Dependency(Refusal)}`, `From<RecordError>`, and
`Section::get_with_dependencies`; `get` delegates. A dependency refusal is
returned verbatim and cached in the section's existing `OnceLock`, counted
once through the existing work-counter path.

**Darkmatter revision.** `PREPARATION_REVISION` 5 → 6.

**Regeneration (moved forward from Phase 3, see decisions).** The version
bump made every checked-in artifact stale, so I ran the root
`just shipped-schemas` (1 min 42 s). All three headers now read
`wire_version: 2`; revisions simplified-schema 6, darkmatter 6, claudine 7
(Claudine's bump to 8 belongs with its Phase 2 pooling).
`claudine/lib/generated/globals.lifecycle.json` is byte-identical (no diff).
Sizes after Phase 1:

| Artifact | Before | After Phase 1 |
| --- | --- | --- |
| simplified-schema | 7,003 B | 7,003 B (no typed atoms; only the version digit changed) |
| darkmatter | 1,657,540 B | **1,212,723 B** (cap 1,250,000 ✓; spec estimate 1.21 MB) |
| claudine | 12,201,717 B | 9,750,112 B (unpooled; pooling is Phase 2) |

### Requirement-to-test mapping

| Requirement | Tests |
| --- | --- |
| Compact atom: control keeps every non-default field, exact member order | `shipped_artifacts::compact_atom_control_keeps_every_non_default_field` |
| Compact atom: all-default atom is only `{"ty":…}` | `shipped_artifacts::compact_atom_with_every_default_is_only_its_type` |
| `ty` required: absent / null / wrong type refused | `compact_atom_absent_type`, `compact_atom_null_type`, `compact_atom_wrong_type_type` |
| `is_array`: omitted, `false` → false and omitted; `true` survives; null, wrong type refused | `compact_atom_{absent,false,true,null,wrong_type}_is_array` |
| `constraints`: omitted, `[]` → empty and omitted; nonempty survives; null, wrong whole type, mixed, all-wrong refused | `compact_atom_{absent,empty}_constraints`, `compact_atom_one_constraint`, `compact_atom_{null,wrong_type}_constraints`, `compact_atom_one_invalid_constraint`, `compact_atom_every_constraint_invalid` |
| `array_constraints` wired to the same rule (nonempty control in the control test) | `compact_atom_absent_array_constraints`, `compact_atom_one_invalid_array_constraint` |
| `description`: omitted, null → None and omitted; `""` kept; wrong type refused | `compact_atom_{absent,null,empty,wrong_type}_description` (nonempty in the control) |
| Unknown atom member refused | `compact_atom_unknown_member` |
| Every row round-trips (decode → encode → decode equal) | shared `round_trip` helper in each accepting row |
| Version-1 artifact refused, registry falls back and admits as before | `shipped_artifacts::another_wire_version` (now `json!(1)`, existing fallback assertions) |
| Layout pins version 2 | `shipped_sections::each_payload_member_is_written_on_its_own_line`, `a_malformed_header_member` |
| Constructor keeps order and generated keys; empty input | `simplified::definitions::tests::ordered_entries_keep_their_order_and_generated_keys` |
| Duplicate `$defs` key / identity at their index, messages kept, key checked first | `…::a_repeated_generated_key_is_refused_at_its_index`, `…::a_repeated_identity_is_refused_at_its_index`, `…::the_generated_key_is_checked_before_the_identity` |
| Wire decoder still refuses a doubled entry | `shipped_artifacts::a_definition_table_round_trips_as_ordered_pairs` |
| Dependent section serves over an accepted dependency | `shipped_sections::a_section_depending_on_an_accepted_section_serves_its_records` |
| A record error under `get_with_dependencies` is located in its own section (`?` from `RecordError`) | `shipped_sections::a_record_error_in_a_dependent_section_is_located_in_that_section` |
| Dependency refusal verbatim (reason, pointer, line, column, detail), cached, no re-validation | `shipped_sections::a_refused_dependency_is_the_dependent_sections_refusal_unchanged_and_cached` |
| Dependency and dependent refusals counted once apiece over repeated reads | `shipped_sections::a_dependency_refusal_is_counted_once_for_each_section` (work-counters) |

The pool, pair, and reference rows of the plan's input matrix exercise
Claudine readers that do not exist until Phase 2; they are Phase 3's
"Prove fallback isolation" task. Smell audit of the changed load-bearing
code: the only `#[serde(default)]` / `Option` additions are the four
intentional compact atom defaults; no `filter_map`, `unwrap_or_default()`,
or `.ok()` was added on a parse path.

### Verification

- checkpoint slice (plan command plus `another_wire_version`):
  53 passed, none slow
- `just test` in `simplified-schema/`: 2729 passed (work-counters, terminal)
  and 2301 passed (no default features); `🐢 none at or above 5.0s`
- `just lint` in `simplified-schema/`: clean (all three builds)
- dependents, serially: darkmatter
  `just test-slice 'test(shipped_) | test(schema_language_ownership_guard) | test(effective_schema_layering)'`
  176 passed (darkmatter, darkmatter-cli, darkmatter-lsp; includes its
  freshness test over the regenerated artifact); claudine
  `just test-slice 'test(shipped_artifacts) | test(claudine_schema_shipped_corpus) | test(/^composition::schema::shipped::/)'`
  100 passed (longest 2.7 s)
- `affected_scope.py` over the working tree: packages
  `claudine, darkmatter, simplified-schema, test-toolkit, claudine-cli`,
  `change_class: package`, so the gates were required and were run
- cross-OS: no OS-specific code (Serde attributes, an in-memory table
  constructor, an error enum); `just cross-check` not run. The freshness
  tests on CI's Linux/macOS PR legs and the nightly Windows/WSL2 legs are
  the OS evidence for the regenerated bytes.

### Docs and skills

- `simplified-schema/docs/topics/shipped-artifacts.md`: version 2 in the
  example and header table, `UnsupportedWireVersion` example now version 1,
  Darkmatter payload size, a paragraph on the compact atom form, and a
  paragraph on dependent sections (`get_with_dependencies`)
- `.claude/skills/simplified-schema/shipped-and-identities.md`: wire version
  2 atom contract, `get_with_dependencies` / `SectionError`,
  `try_from_ordered_entries`
