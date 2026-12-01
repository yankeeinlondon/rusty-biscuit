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
  - claudine-cli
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
  - |-
    The plan regenerates the artifacts in Phase 3. I regenerated at the end
    of Phase 2, as Phase 1 did, because bumping Claudine's preparation
    revision to 8 makes the checked-in artifact stale: without regenerating,
    Claudine's freshness test fails and every process falls back to preparing
    from text until Phase 3. Regenerating also checked the new reader against
    the real pooled artifact. Two Claudine tests that decoded the artifact
    directly as the unpooled payload then failed, so I rewrote them the way
    the plan's Phase 3 describes (registry lookups compared with fresh
    preparation). The alternative was to leave the artifact stale and those
    tests red between phases. If the reviewer prefers the plan's order,
    nothing needs redoing: Phase 3 regenerates again and extends the same tests.
  - |-
    Claudine's error-transport guard (run by its `just lint`) rejects
    interpolating an error into a message. The new pooling and reading code
    does this in seven places, so I added seven allowlist entries in
    `claudine/cli/tests/l1/error_guards/transport-allow.toml`, with the same
    reasoning as the existing entries for this file. Generation errors use the
    shared String contract, and a section refusal is a pointer plus a message
    with no typed source. The alternative is a typed generation error and a
    typed cause on the shared `RecordError`. That would change all three
    artifact owners and the shared library, which is out of this fix's scope.
    Choosing it would mean removing the entries and adding those types.
  - |-
    Claudine's placement guard fails any production source file over 800
    lines. Phase 2's pooling code made `composition/schema/shipped.rs` 941
    lines. The plan put all pooling code in that one file and did not
    foresee the limit. I moved the pool writing and reading code unchanged
    into a child module, `composition/schema/shipped/pool.rs`. `shipped.rs`
    keeps its path, which the docs link to, and its inline tests, which
    reach the pool items through test-only imports. Other options: split
    reading and writing into two modules (more files, no gain at this size);
    turn `shipped.rs` into `shipped/mod.rs` (breaks the doc and skill links
    to that path); or add a placement exception (the guard's exception list
    is empty, and this file has no reason to be the first). Choosing another
    option means moving the same functions again and updating the six
    error-transport allowlist entries, which now name `shipped/pool.rs`.
source_files_during_phase_2:
  - claudine/lib/src/composition/schema/shipped.rs
  - claudine/lib/tests/l1/shipped_artifacts.rs
  - claudine/cli/tests/l1/error_guards/transport-allow.toml
  - claudine/lib/generated/shipped.json
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
  - claudine/lib/tests/l1/shipped_artifacts.rs
  - darkmatter/lib/tests/l1/shipped_artifacts.rs
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_files_during_phase_4:
  - claudine/lib/src/composition/schema/shipped.rs
  - claudine/lib/src/composition/schema/shipped/pool.rs
  - claudine/cli/tests/l1/error_guards/transport-allow.toml
  - claudine/lib/examples/shipped_read_timing.rs
docs_updated_during_phase_4:
  - simplified-schema/docs/topics/shipped-artifacts.md
  - simplified-schema/README.md
  - claudine/docs/topics/schemas.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
  - .claude/skills/simplified-schema/SKILL.md
  - .claude/skills/simplified-schema/shipped-and-identities.md
  - .claude/skills/darkmatter/SKILL.md
  - .claude/skills/darkmatter/schema.md
  - .claude/skills/claudine/SKILL.md
  - .claude/skills/claudine/cli-commands.md
source-code:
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
  - darkmatter/lib/tests/l1/shipped_artifacts.rs
  - claudine/lib/generated/shipped.json
  - claudine/lib/src/composition/schema/shipped.rs
  - claudine/lib/src/composition/schema/shipped/pool.rs
  - claudine/lib/tests/l1/shipped_artifacts.rs
  - claudine/cli/tests/l1/error_guards/transport-allow.toml
  - claudine/lib/examples/shipped_read_timing.rs
documentation:
  - simplified-schema/docs/topics/shipped-artifacts.md
  - simplified-schema/README.md
  - claudine/docs/topics/schemas.md
completed-phase: 4
implemented: true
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
| Compact atom: control keeps every non-default field through decode and re-encode | `shipped_artifacts::compact_atom_control_keeps_every_non_default_field` |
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

## Phase 2

Implemented by claude/opus on Linux (rustc 1.98.1), without subagents: the
whole phase is one source file plus its tests, so splitting it would only
have added hand-off cost.

### Encoding (Rules 6 and 7)

- `claudine/lib/src/composition/schema/shipped.rs`:
  `PREPARATION_REVISION` 7 → 8. `RegisteredTriggerRecord<D = DefinitionTable>`
  and `RegisteredPayloadRecord<D = DefinitionTable>` (explicit
  `D: Deserialize<'de>` bound on the trigger record because `payload` uses
  `present`). `prepare_registered`, `prepare_kinds`, and `prepare_payload`
  still return the complete records, so the fallbacks and `bundle.rs` /
  `sequence/removed.rs` consumers are unchanged.
- Private, serialize-only `PooledPayload` (`registered`, `globals`,
  `kind_definitions`, `typed_definitions`, `json_schema_definitions`).
  `pool()` visits registered records then kinds in inventory order;
  `PoolBuilder` keeps `IndexMap<Digest, (Value, Vec<u8>)>`, compares bytes
  on a reused digest, and fails with the pool name and digest on a
  collision. `intern` computes the digest and calls `insert(digest, …)`, the
  seam the collision test uses. A root `$defs` object becomes its digest
  array in place (`{}` → `[]`, absent stays absent).
  `FreshClaudine::prepare` pools before `mechanism::generate`.

### Reading (Rules 8–10)

- `Prepared` holds five sections; `accept_sections` takes all five (a
  missing pool is `UnusableRecord` at `/payload/<pool>` through
  `Sections::take`). Accessors `registered()`, `globals()`, `kinds()`,
  `typed_definitions()`, `json_schema_definitions()`; the first and third use
  `get_with_dependencies` and receive the pool accessors as closures, so a
  pool is read only when a record names an entry.
- `FingerprintedEntry<T>` decodes a borrowed `&RawValue`, hashes its exact
  bytes, then decodes `T`. A shape error is `MalformedArtifact` at
  `/payload/<pool>/<digest>` with parser coordinates (checked through the
  shared decoder's path-tracking retry, which still supports the borrowed
  raw value). Digest mismatch → `UnusableRecord` at `/<digest>`; non-object,
  non-boolean lowered body → `UnusableRecord` at `/<digest>/1`
  (`check_lowered_bodies`).
- `restore_json_schema` (both record types) and `restore_definitions`
  (via `DefinitionTable::try_from_ordered_entries`, index mapped to the
  reference) locate each failure at the reference index; a wrong whole
  `$defs` value at the field; a refused pool propagates as
  `SectionError::Dependency` unchanged.
- `Registry::registered_payload(&self, path)` added; the free function
  delegates. `check_all` forces all five sections in wire order through the
  same accessors as the views. `generate()` reads the candidate back with
  `Registry::load_over(fresh lowers).check_all()` (Rule 11).
- Module and record docs updated for the pooled wire, `D`, the dependency
  graph, and the generation read-back.

### Regeneration and sizes (done early, see decisions)

Root `just shipped-schemas` after the code: Claudine
`lib/generated/shipped.json` = **2,418,904 B** (cap 2,500,000), wire 2,
revision 8, member lines in Rule 6 order, 96 entries in each pool, every
registered/kind root names its 90–96 entries by digest. Darkmatter
1,212,723 B and Simplified Schema 7,003 B unchanged.
`globals.lifecycle.json` byte-identical (`cmp` against a pre-run copy).

### Tests

| Requirement | Test |
| --- | --- |
| exact pair reused; same identity, different body → new key; reorder/unrelated insert keep digests; first-use order; stored bytes are the entry's compact encoding (typed) | `composition::schema::shipped::tests::an_exact_typed_pair_is_stored_once_and_a_changed_body_is_not` |
| equal lowered bodies in different member order → separate keys; reuse across roots; `{}` → `[]`; absent stays absent; `$defs` keeps its position | `…::a_lowered_pair_is_keyed_by_its_exact_member_order` |
| production collision branch, both pool encodings | `…::a_reused_digest_with_other_bytes_is_refused` |
| restore in place and in order; `[]` and absent need no pool; nonempty list propagates pool refusal verbatim | `…::a_pooled_root_restores_in_place_and_in_order` |
| fingerprint over exact bytes; missing/surplus member, null, wrong member type refused | `…::a_pool_entry_is_fingerprinted_over_its_exact_bytes` |
| digest mismatch at `/<digest>`; non-schema body at `/<digest>/1` | `…::a_pool_refuses_a_wrong_key_or_body_at_its_entry` |
| root `$defs` null / wrong type / bad element / missing digest / repeated emitted key, each at its pointer | `…::a_bad_root_reference_is_refused_at_its_index` |
| typed missing digest, duplicate identity, duplicate generated key at reference index; order kept; `[]` reads no pool | `…::a_bad_typed_reference_is_refused_at_its_index` |
| real artifact: wrong-shape typed pool entry → `MalformedArtifact` with pointer and coordinates; `registered` refused, kinds still served | `shipped_artifacts::a_pool_entry_of_the_wrong_shape_is_refused_where_it_is_written` |
| served views equal the complete prepared records (compact JSON, typed tables, shapes, arms, native default paths, digests, kind order) | `shipped_artifacts::the_checked_in_artifact_round_trips_to_uncached_preparation_in_order` (rewritten, see decisions) |

The rest of the plan's input matrix and fallback-isolation work (work
counters, per-pool repeat counts, generator `run` cases, version-1 header,
inline-composition arms, ordered fixtures) is Phase 3's, as the plan
assigns it.

### Verification

- plan checkpoint: `BISCUIT_TEST_NARROW='test(composition::schema::shipped::tests)' just test-library` → 8 passed
- Claudine `BISCUIT_TEST_NARROW='test(shipped_artifacts::) | test(composition::schema::shipped::tests)' just test-library --features work-counters` → 35 passed (36 with the probe added later, run alone)
- Claudine `just test-slice 'test(/shipped/) | test(/schema::bundle::/) | test(/sequence::removed/) | test(/formal_sequence/)'` → 176 passed, slowest 3.0 s, including `shipped_artifact_is_fresh` and `cold_accepted_lookups_prepare_nothing`
- Claudine `just lint` → exit 0 (after the error-guard allowlist entries)
- Darkmatter `just test-slice 'test(shipped_)'` → 169 passed (sources unchanged this phase; it is in the scope output as a test-input cell)
- `simplified-schema` `just test` → 2729 + 2301 passed, none ≥ 5.0 s; `just lint` → exit 0
- `affected_scope.py` over the working tree: `packages`
  `[claudine, test-toolkit, claudine-cli, darkmatter]`, `change_class: package`, so both gates were required and run
- `git diff --check` clean
- cross-OS: no path, process, or OS-specific code (in-memory Serde and
  hashing; `native_path` untouched); `just cross-check` not run. CI's
  freshness tests on each leg are the OS evidence.

### Notes

- `claudine/lib/examples/shipped_read_timing.rs` is tracked (Phase 1's
  commit included it), not untracked as Phase 1's message said; it is still
  in place for Phase 4.
- Docs (`claudine/docs/topics/schemas.md`, the shared guide's pooled
  section) are Phase 4 Wave 3 and were not edited here.

## Phase 3

Phase 2's changes were still uncommitted when this phase started; they stay
in the working tree beside this phase's (nothing is committed here).

### Regeneration (confirming run)

Root `just shipped-schemas` (load average 2.5): "Every shipped artifact is
current". All three artifacts are byte-identical to the Phase 2 bytes (sha256
compared before and after), and `claudine/lib/generated/globals.lifecycle.json`
is byte-identical to its pre-run copy. No file under `claudine/registration/`
or any lower artifact changed (`git diff HEAD` empty for them).

| Artifact | `Path.stat().st_size` | wire | owner | preparation revision | Cap |
| --- | ---: | :-: | --- | :-: | ---: |
| `simplified-schema/lib/generated/shipped.json` | 7,003 | 2 | simplified-schema | 6 | — |
| `darkmatter/lib/generated/shipped.json` | 1,212,723 | 2 | darkmatter | 6 | 1,250,000 |
| `claudine/lib/generated/shipped.json` | 2,418,904 | 2 | claudine | 8 | 2,500,000 |

Claudine's payload member lines, in order: `registered`, `globals`,
`kind_definitions`, `typed_definitions`, `json_schema_definitions` (Rule 6).

Inspection against Rules 3 and 6–7:

- omitted atom fields: no atom writes `"is_array":false`,
  `"constraints":[]`, `"array_constraints":[]`, or `"description":null`.
  The one `"description":null` is the host catalog record's (`globals`),
  a `present` field outside Rule 3. The 915 `"constraints":[]` are
  `SchemaShape::constraints` (an object shape's root constraints), which
  Rule 3 does not compact.
- interning: 96 entries per pool, 96 distinct byte strings per pool, every
  record's `definitions` and root `$defs` a digest list; no pool body holds
  an inline `$defs` object (no accidental inline copy).
- the version 2 candidate is accepted over the staged lower bytes (the
  root script's staged acceptance passed; Claudine's freshness test below
  covers the in-process `generate` check).

### Tests added (implemented directly, no subagents)

Every task in this phase is test coverage over the regenerated artifact, and
Wave 2 and the refusal tasks all write the same Claudine test file, so I wrote
them in sequence myself rather than splitting one file across subagents.

Boundary: Claudine's `Registry` (crate public API) over the shared
`simplified_schema::shipped` decoder, in process (F2, L1). The generator is
driven through its in-process `run` hook. Fixtures are one-edit mutations of
the checked-in artifact: `encode` for semantic edits, raw text replacement for
broken syntax and repeated keys. Shape rows rekey an edited pool entry under
the digest of its new bytes, so a fingerprint mismatch cannot hide the rule
under test. `checked_in_value()` now parses the 2.4 MB artifact once per test
process and clones it.

| Requirement (plan) | Test(s) in `claudine/lib/tests/l1/shipped_artifacts.rs` unless noted |
| --- | --- |
| Served views equal `prepare_payload` records: compact schema, typed table, shape, arms, root key order, allocation order, `key_for_json` per definition, `$defs` emitted in allocation order, native default paths, digests, kind path/claims order, globals, inventory | `the_checked_in_artifact_round_trips_to_uncached_preparation_in_order` (extended) |
| Inline-composition's two arms; recursive `stack`/`item` by `$ref` within the root and by typed `DefKey` within the table | `the_inline_composition_union_keeps_its_arms_and_recursive_definitions` |
| Ordered fixture: two records share an identity with different bodies, and a `$defs` key with a reordered body; absent/empty root `$defs`, empty typed list, for records and kinds; encode/read/re-encode stable | `records_sharing_an_identity_keep_their_own_bodies_and_member_orders` |
| All lists empty or absent: empty pools are the accepted control; malformed pools leave every view served with no pool read and no preparation, and `check_all` still refuses the first pool | `views_naming_no_pool_entry_serve_without_reading_a_pool` |
| Cold accepted lookups including the formal sequence kind prepare nothing | `cold_accepted_lookups_prepare_nothing` (extended) |
| Pool section/map rows: missing typed/JSON section (artifact refused at load), null, wrong whole type, one wrong entry, all wrong entries, non-digest key, JSON pair of the wrong shape | `a_missing_typed_pool_section`, `a_missing_json_pool_section`, `a_null_typed_pool`, `a_typed_pool_of_the_wrong_type`, `a_typed_pool_with_one_wrong_entry`, `a_typed_pool_of_wrong_entries`, `a_typed_pool_key_that_is_not_a_digest`, `a_json_pool_pair_of_the_wrong_shape` |
| Pool entry pair rows: null, key/definition of wrong type, missing and surplus members, unknown atom field, lowered body neither object nor boolean | `a_null_typed_pair`, `a_typed_pair_whose_key_is_a_number`, `a_typed_pair_whose_definition_is_a_number`, `a_typed_pair_without_its_definition`, `a_typed_pair_with_a_third_member`, `a_typed_atom_with_an_unknown_field`, `a_lowered_body_that_is_not_a_schema` (plus Phase 2's `a_pool_entry_of_the_wrong_shape_is_refused_where_it_is_written`) |
| Wrong pool fingerprint; repeated pool key and broken JSON (raw) | `an_entry_under_another_digest`, `a_repeated_pool_key`, `a_pool_that_is_not_json` |
| Typed references: absent, null, wrong type, one wrong element, all wrong; missing digest; two digests to one identity; two digests to one generated key (each at the reference index) | `absent_typed_references`, `null_typed_references`, `typed_references_of_the_wrong_type`, `one_wrong_typed_reference`, `only_wrong_typed_references`, `a_typed_reference_to_no_entry`, `two_typed_references_to_one_identity`, `two_typed_references_to_one_generated_key` |
| Root `$defs` references (registered and kind callers): null, wrong type, mixed, all wrong, missing digest, distinct digests restoring one key | `a_null_root_defs`, `a_root_defs_of_the_wrong_type`, `one_wrong_root_reference`, `only_wrong_root_references`, `a_root_reference_to_no_entry`, `two_root_references_to_one_key`, `a_kind_reference_to_no_entry` |
| Host fields: absent payload, null payload accepted as matcher-only, absent `shape`, absent `union_arms`, unknown trigger-record field (exclusivity already covered) | `an_absent_trigger_payload`, `a_null_trigger_payload_is_a_matcher_only_record`, `an_absent_payload_shape`, `absent_payload_union_arms`, `an_unknown_trigger_record_field` |
| Fallback isolation with work counters: a bad typed pool falls back for triggers only (kinds and globals served, zero preparation); a bad JSON pool falls back for triggers and kinds (one `ShippedRuntimePreparation`), globals served; trigger fallback via `profile_of_with` equals the accepted profile and runs `PayloadMergeCheck`/`PayloadCompileCheck`; repeated reads count the pool refusal and each dependent refusal once | `a_refused_typed_pool_falls_back_for_triggers_alone`, `a_refused_json_pool_falls_back_for_triggers_and_kinds` (shared `assert_pool_isolated`) |
| A version-1 header falls back for every view with the accepted results | `a_version_1_artifact_falls_back_for_every_view`; Darkmatter: `a_version_1_artifact_falls_back_to_the_compiled_baseline` in `darkmatter/lib/tests/l1/shipped_artifacts.rs` |
| Generation safety: repeated pool key (raw) and digest mismatch reach stderr in emit, check, and write; emit prints nothing and stages no lifecycle candidate; write leaves the prior artifact and lifecycle bytes | `a_refused_pool_stops_every_mode_and_publishes_nothing` |

Every matrix row asserts the reason, the exact pointer, whether parser
coordinates are present, and that a second `check_all` returns the same
refusal. Separate work-counter tests verify caching on the fallback paths.
Two expected pointers were corrected after the first run to what the
decoder reports, both more precise than my first guess: broken JSON inside a
pool is located at `/payload/typed_definitions` (line 114), and an unknown
trigger-record field at the field itself (`/payload/registered/0/extra`).

The original isolation tests counted `ShippedRuntimePreparation` across
the kind and global reads together, before triggering the registration
fallback. The total shows how many of those two views prepared from text.
The refusal counter is the pool's reason: 2 for the typed pool (pool +
registered), 3 for the JSON pool (pool + registered + kinds).

**2026-12-01 iteration 4 review correction.** This paragraph previously
credited the Phase 3 count with identifying the view that fell back. In
the Phase 3 commit (`84b558d95`), `assert_pool_isolated` took one snapshot
for both reads. The current `assert_views` takes a separate snapshot for
each view. The review compared both helpers and reran the Claudine L1
fallback tests with `work-counters` enabled.

Rule 11 check: the three freshness tests and both higher owners'
`source-inputs` still spell `shipped/{mod,wire,wire_support}.rs`,
`simplified/{definitions,types}.rs`, and `biscuit-hash/lib/src/xx.rs`;
Claudine's also spells Darkmatter's `shipped.rs`. No edits needed.

### Verification

Host: Linux (this worktree), load average 2.5–5.7 during runs.

| Command (from the package directory) | Result |
| --- | --- |
| root `just shipped-schemas` (start, and again after the slices) | "every shipped artifact is current"; artifacts byte-identical by sha256 |
| `BISCUIT_TEST_NARROW='test(shipped_)' just _test simplified-schema --features work-counters,terminal` | 153 passed |
| `just test-slice 'test(shipped_) \| test(schema_language_ownership_guard) \| test(effective_schema_layering)'` (darkmatter) | 177 passed |
| `BISCUIT_TEST_NARROW='test(/^shipped_artifacts::/)' just test-library --features work-counters` (claudine) | 77 passed, slowest 3.0 s |
| `BISCUIT_TEST_NARROW='test(claudine_schema_shipped_corpus)' just test-library --features work-counters` (claudine) | 69 passed, slowest 1.8 s |
| `just test` (simplified-schema) | 2,729 + 2,301 passed; "none at or above 5.0s" |
| `just lint` (simplified-schema, claudine, darkmatter) | all exit 0 |
| `just check-tier-coverage` (simplified-schema, darkmatter, claudine) | stranded 0 each |

The first Claudine slice runs failed on a borrow error in my fixture and then
on the two pointer expectations above; both were fixed and the slice was
rerun clean. No test was load-sensitive.

Scope calculator (`git status --porcelain --untracked-files=all | awk
'{print $NF}' | xargs python3 scripts/ci/affected_scope.py`): `packages`
`[claudine, darkmatter, test-toolkit, claudine-cli]`, `change_class`
`package`, so the gates were required and ran. The working tree still holds
Phase 2's uncommitted changes, so this covers both phases.

Dependent packages: this phase changed no production code (only test files
of Claudine and Darkmatter), so there is no new downstream surface to test.
Cross-OS: the new tests mutate in-memory JSON and use temporary directories
only; no path, process, or OS-specific code changed, so I did not run
`just cross-check`. CI's normal PR (Linux, macOS) and nightly (Windows, WSL2)
runs cover these tests.

No decision items this phase.

## Phase 4

### Release timing

- host `build-linux`, `rustc 1.98.1 (48a229cea 2026-09-01)`, load average
  0.99 at the start and nothing else building or testing
- command, the same as Phase 1:
  `cargo run --locked --release -p claudine --example shipped_read_timing`
  (no `work-counters`; the same probe file and timing boundary)
- **result: first registered read = 44,929,322 ns (≈44.9 ms)**, against the
  Phase 1 baseline of 67,465,687 ns (≈67.5 ms) from the version 1 artifact.
  It is faster, so no profiling or repair was needed. The sample includes
  both pool reads, per-entry fingerprinting, and the reconstruction of all
  six registered records.
- `claudine/lib/examples/shipped_read_timing.rs` was then deleted (no
  manifest entry or doc named it outside this fix's spec, plan, and log).
  I briefly staged the deletion by mistake with `git rm --cached` and
  unstaged it at once with `git reset -- <path>`; the index is unchanged.

### Documentation (Wave 3)

- `simplified-schema/docs/topics/shipped-artifacts.md`: version 1 refusal
  and the four omitted atom fields; an owner table with the final version 2
  sizes beside the version 1 sizes; a new "Pooled definitions" section
  (Claudine's five payload members, the two pools' pair shapes and digest
  keys, first-use order, an absent / `[]` / filled `$defs` example, and the
  section dependency diagram); a new "Field, reference, and pool refusals"
  section with the pointers the Phase 3 tests observe, and the difference
  between a missing pool section (whole artifact refused) and a refused pool
  entry (only its readers fall back); the cross-owner fallback diagram now
  shows pools; the old Apple M4 Max timing is labeled as version 1 and the
  Linux release pair is added.
- `simplified-schema/README.md`: the shipped-artifacts link text names
  version 2 and pooling.
- `claudine/docs/topics/schemas.md`, "How the built-in copy is prepared":
  all four YAML kinds, a table of which sections each view reads, the two
  pool refusal cases, a diagram where the header check precedes per-view
  section and pool checks, and the link now goes to the shared guide's
  pooled-definitions section, written as a repository-root path.

### Repository skills

Updated `.claude/skills/simplified-schema/{SKILL.md,shipped-and-identities.md}`,
`.claude/skills/darkmatter/{SKILL.md,schema.md}`, and
`.claude/skills/claudine/{SKILL.md,cli-commands.md}` with the version 2 wire,
revisions, Claudine's pool layout, view dependencies, and fallback. No
caller skill describes artifacts, so nothing was published.

### Verification

| Command (from the package directory) | Result |
| --- | --- |
| `just test` (simplified-schema) | 2,729 + 2,301 passed, 0 failed |
| `just lint` (simplified-schema) | exit 0 |
| `just test` (darkmatter) | 19,082 passed, 10 skipped; "none at or above 5.0s" |
| `just lint` (darkmatter) | exit 0 |
| `just test` (claudine), first run | **failed**: `claudine-cli::l1 test_placement::repository_test_placement` (fail-fast stopped at 13,290 of 16,133) |
| `just test-slice 'test(/^test_placement::/) \| test(/^error_guards::/) \| test(/^composition::schema::shipped::/) \| test(/^shipped_artifacts::/)'` (claudine), after the fix | 112 passed |
| `just test` (claudine), after the fix | 16,133 passed, 16 skipped; "none at or above 5.0s" (host load average about 18 from other work on the host) |
| `just lint` (claudine) | exit 0 |
| `just check-tier-coverage` (all three areas) | stranded 0 each |
| root `just shipped-schemas` | "every shipped artifact is current" |
| `git diff --check` | clean |

**The placement failure, and its fix.** Claudine's placement guard limits a
production source file to 800 lines. Phase 2's pooling code had grown
`claudine/lib/src/composition/schema/shipped.rs` to 941 production lines
(plus 230 lines of inline tests). Phases 2 and 3 ran Claudine's library
slices, which do not include this `claudine-cli` guard, so it first showed up
in this phase's full gate. I moved the pool code unchanged into a child module,
`claudine/lib/src/composition/schema/shipped/pool.rs`: the two pool type
aliases, the reader (`PoolAccess`, `FingerprintedEntry`, `accept_pool`,
`accept_typed_pool`, `accept_json_pool`, `check_lowered_bodies`,
`dependency`, `restore_json_schema`, `restore_definitions`), and the writer
(`PooledPayload`, `PoolBuilder`, `pool_json_schema`, `pool_definitions`,
`pool`). A diff of the moved text against the original, ignoring the added
`pub(super)`, is empty. `shipped.rs` keeps its path, which the docs and
skills link to; Rust allows `shipped.rs` and a `shipped/` directory side by
side. The inline tests stay in `shipped.rs` and reach the pool items through a
`#[cfg(test)]` import. Imports that only the tests use moved into the test
module. The six error-transport allowlist entries for the moved functions
now name `lib/src/composition/schema/shipped/pool.rs`. Nothing changed
behavior, and the artifact is still byte-identical.

**Final state.** The artifacts are wire version 2: Simplified Schema 7,003 B,
Darkmatter 1,212,723 B (cap 1,250,000), Claudine 2,418,904 B (cap 2,500,000).
`claudine/lib/generated/globals.lifecycle.json` and the published
registration files do not appear in `git status`, so they keep their
committed bytes. The timing example is gone.

**Definition of done.** All items have evidence:
- version 2 artifacts and both caps: the sizes above
- freshness tests pass: in all three `just test` runs
- deferred parity, provenance, digests, order, root unions, and recursive
  references: Phase 3's `shipped_artifacts` tests, rerun green here
- no runtime preparation on accepted lookups:
  `cold_accepted_lookups_prepare_nothing`
- located refusals with isolated fallback: the refusal-row and pool-isolation
  tests
- release timing: 44.9 ms against the 67.5 ms baseline
- docs and skills: updated as listed above

**Scope calculator.** Run after the docs and skills edits, before the module
split: `packages` `[claudine, darkmatter]`, `change_class` `package`. The
gates were required, and they ran.

**Dependent packages and OS coverage.** The split is private to the
`claudine` crate. Both direct dependents, `claudine-cli` and
`claudine-contract`, are included in Claudine's `just test`. This phase
changed no Simplified Schema or Darkmatter code. The
change has no path, process, or OS-specific code, so I did not run
`just cross-check`. Not observed locally: macOS (PR CI), and native Windows
and WSL2 (nightly CI), through the three freshness tests and the suites
above.

**2026-12-01 review correction.** This log previously named `claudine-cli`
as the only direct dependent. Both packages declare `claudine` in their
Cargo manifests and are selected by the area's `just test`. The review
verified the manifests and recipe and ran the CI planner with the new
pool module as its sole change. The planner listed both direct dependents.

**2026-12-01 iteration 2 review correction.** The Phase 1 coverage table
credited the compact-atom control with checking the order of the re-encoded
fields. The ordered keys come from the input fixture. The output assertion
compares JSON values and verifies field preservation. The review inspected
the assertions and reran the test. The Phase 3 byte audit also cited absence
of `required: false` and `isolated: false` as evidence of atom compaction.
Neither is an atom field. Walking the 12,180 atom objects in Claudine's
checked-in JSON found zero explicit defaults for each of the four compact
fields. The single null description is in `globals`.

**2026-12-01 iteration 3 review correction.** The Phase 3 matrix description
credited each refusal row with proving caching. The rows compare the results
of two `check_all` calls. The separate fallback tests verify caching with
work counters. The review checked the row helper and the counter assertions
and reran the Claudine and Simplified Schema L1 suites for these paths.

The worktree also holds `simplified-schema/fixes/2026-12-01-shared-type-copies/`
edits (`spec.md`, a new `plan.md`) that this fix did not make. I left them
alone.
