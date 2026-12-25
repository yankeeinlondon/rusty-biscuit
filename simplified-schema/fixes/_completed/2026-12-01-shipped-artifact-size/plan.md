---
kind: plan
total-phases: 4
created: 2026-12-01
status: planned
phase: 5
agent: codex/gpt-6.2-sol
yolo: true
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

# Implementation plan for smaller shipped schema artifacts

## Summary and Definition of Done

Ship version 2 of the prepared schema artifacts. Compact the shared
`PropertyAtom` encoding and pool complete typed and JSON Schema definitions
in Claudine. The three regenerated artifacts pass their existing byte-for-byte
freshness tests under normal repository OS coverage. Claudine is at most
2,500,000 bytes and Darkmatter is at most 1,250,000 bytes.

A deferred lookup returns the same prepared trigger or kind, including
definition and nested member order, root unions, recursive references,
default provenance, and stored validator digests. Accepted lookups do no
runtime preparation. A refusal has a located diagnostic, activates the
existing compiled-text fallback, and leaves unrelated views available.
Claudine's first read of the full registered section meets the release
baseline. The implementation log records the sizes, timing, and verification
evidence, and the guides and repository skills describe the shipped result.

Run phases in order. Complete the timing baseline before dispatching any
work in Wave 1. Tasks within one numbered wave may run concurrently in
their stated file scopes. Every delegated brief must say the entire session
tree is non-interactive. The coordinator integrates each wave in the session
worktree and runs its checkpoint. The fix stays active for review after
Phase 4.

## Phase 1 — Baseline and shared wire support

### Necessary Rules

1. **Keep the scope at whole definitions and use the spec's caps.** The
   spec estimates 2.42 MB for Claudine and 1.21 MB for Darkmatter with this
   encoding, and its Decisions section fixes the Claudine cap at 2.5 MB.
   The current Claudine artifact has six registered payloads, four kinds, and
   96 distinct pairs in each pool before compaction. Darkmatter keeps its
   current layout. The resolver, per-trigger section boundaries, lower
   fingerprints, canonical validator identity, published registration
   formats, and lifecycle artifact format stay as they are.
   `composition/lifecycle/mod.rs::lifecycle_artifact` gets its catalog
   hash from Darkmatter's
   `config/registration/namespaces.rs::namespace_catalog_hash`, which
   hashes the member bytes. Schedule no size spike. The release
   comparison is an implementation measurement with its baseline
   captured before the wire changes.

2. **Use wire version 2 and preparation revisions 6, 6, and 8.**
   Set `simplified-schema/lib/src/shipped/mod.rs::WIRE_VERSION` to 2,
   leave that crate's `shipped/registry.rs::PREPARATION_REVISION` at 6,
   bump `darkmatter/lib/src/markdown/schemas/shipped.rs::PREPARATION_REVISION`
   from 5 to 6, and bump
   `claudine/lib/src/composition/schema/shipped.rs::PREPARATION_REVISION`
   from 7 to 8. `check_header` already refuses a different wire version
   before checking owner, revision, or dependency identity, and each owner
   already has a compiled-text fallback. The lower payload contains
   lowered JSON Schemas, so its payload revision stays at 6.

3. **Change Serde on the shared atom in place.** In
   `simplified-schema/lib/src/simplified/types.rs::PropertyAtom` use
   `#[serde(default, skip_serializing_if = "...")]` for the boolean and
   both vectors, using a private `is_false(&bool) -> bool` predicate and
   `Vec::is_empty`.
   For `description`, replace `present` with
   `#[serde(default, skip_serializing_if = "Option::is_none")]`. Keep
   `ty` required and `deny_unknown_fields`. Preserve empty strings as
   explicit descriptions and preserve explicit non-default values. Keep
   `present` on the rest of the wire language and host records. The
   existing matrix test in
   `simplified-schema/lib/tests/l1/shipped_artifacts.rs` pins the old
   description contract and is the test to replace.

4. **Give both readers one typed-table constructor.** In
   `simplified-schema/lib/src/simplified/definitions.rs`, expose
   `DefinitionTable::try_from_ordered_entries(entries: impl IntoIterator<Item = (DefKey, Definition)>) -> Result<Self, DefinitionTableError>`
   and re-export `DefinitionTableError` through `simplified/mod.rs`. Give
   the error variants `DuplicateJsonKey { index: usize, key: String }`
   and `DuplicateIdentity { index: usize, key: DefKey }`, with an
   `index()` accessor and the current duplicate messages. Keep the
   `IndexMap` and `BTreeMap` indexes, checking the JSON key before the
   portable identity for each incoming pair. Have
   `shipped/wire_support.rs::DefinitionTable::deserialize` call the
   constructor and convert its error with `serde::de::Error::custom`.
   Remove `from_parts`, whose only caller is that decoder. Claudine maps
   the new constructor's index to the offending reference. This preserves
   allocation order and original generated keys without reallocation of
   key names or serializing the reconstructed table.

5. **Cache dependent refusals in the referring section.** In shared
   `shipped/mod.rs` add `SectionError::{Record(RecordError), Dependency(Refusal)}`
   and `Section::get_with_dependencies<R>` with the same typed decoding
   signature as `get` and a validator that returns
   `Result<T, SectionError>`. Let `get` delegate, wrapping its error as
   `Record`, and convert `RecordError` into `SectionError::Record` for
   callers that use `?`. The `Record` path keeps the existing
   `UnusableRecord` prefixing. The `Dependency` path preserves the pool
   refusal's reason, pointer, coordinates, and detail verbatim. Use the
   existing `OnceLock<Result<T, Refusal>>` and work-counter path so a
   refused section counts once even across repeat lookups. This extends
   `Section::get` at the point where it currently flattens every validator
   failure to a section-local `RecordError`. Darkmatter and existing
   independent sections keep calling `get`.

6. **Keep prepared and pooled records distinct at the artifact boundary.**
   In Claudine's existing `composition/schema/shipped.rs`, leave
   `prepare_registered`, `prepare_kinds`, and `prepare_payload`
   returning their complete records. Parameterize
   `RegisteredTriggerRecord<D = DefinitionTable>` and
   `RegisteredPayloadRecord<D = DefinitionTable>` over the definitions
   field. Set the explicit Serde `D: Deserialize<'de>` bound on the
   trigger record because `payload` uses `present`. Add a private,
   serialize-only `PooledPayload` with members in this order:
   `registered` using `RegisteredTriggerRecord<Vec<Digest>>`, `globals`,
   `kind_definitions` using `KindRecord`, `typed_definitions`, and
   `json_schema_definitions`. The latter two are ordered maps.
   `FreshClaudine::prepare` pools the complete records before calling
   `mechanism::generate`. `sequence/removed.rs::sequence_payload` reads
   `prepare_registered` on fallback, `kinds_from_sources` reads
   `prepare_kinds`, and `schema/bundle.rs::compiled_profile_of` uses
   `registered_payload`. Those consumers and the public `Registry`
   lookup results retain their existing interfaces.

7. **Hash compact wire pairs and write first-use maps.** Store each typed
   pair as `[DefKey, Definition]` using the current portable Serde forms,
   and each lowered pair as `[String, Value]` containing the emitted
   `$defs` key and complete body. Use `simplified_schema::shipped::Digest`
   for pool keys and references. `Digest::of` is already the
   `biscuit_hash::xx_hash_bytes` wrapper whose Serde representation is
   sixteen lowercase hex digits. Build each pair as an order-preserving
   `Value` and serialize it compactly, matching the `Value` path in
   `shipped/wire.rs::encode`. Maintain a generation-only
   `IndexMap<Digest, (Value, Vec<u8>)>` per pool. Compare stored and incoming
   bytes exactly on key reuse, and fail with the pool name and digest
   on a collision. Consume the builders into the two serialized
   `IndexMap<Digest, Value>` maps. Visit registered records in inventory
   order, then kind records in inventory order, and walk each definition
   list in its original order. Replace a root `$defs` value in place with
   its digest array using a mutable value slot. Keep absent `$defs`
   absent and encode an empty object as `[]`. Leave nested objects, root
   arms, `$ref` strings, digest, and default files on their existing paths.
   The serializer's ordered maps and `DefinitionTable::iter` supply stable
   references and first-use ordering without canonical JSON sorting.

8. **Decode typed entries and fingerprint the encoded bytes once.** Use
   private `FingerprintedEntry<T>` in Claudine's reader, deserializing
   through borrowed `&RawValue`, computing `Digest::of(raw.get().as_bytes())`,
   then decoding `T` with `serde_json::from_str`. Read the map as
   `IndexMap<Digest, FingerprintedEntry<T>>` through `Section::get`, then
   check keys and cache an `IndexMap<Digest, T>` for each pool. Use
   `(DefKey, Definition)` and `(String, Value)` as the two entry types.
   A lowered definition body accepts a JSON object or boolean. Validate
   this in the JSON pool after fingerprint verification. The pool's
   standard duplicate-key walk already validates syntax and duplicate
   keys throughout raw subtrees before typed decoding. Entry type errors
   are `MalformedArtifact` at the entry, with parser coordinates. A
   digest mismatch is `UnusableRecord` at
   `/payload/<pool>/<digest>`, and an invalid lowered body is
   `UnusableRecord` under that entry's `/1`. This preserves exact
   byte identity and avoids reserializing definitions at first read.
   Claudine already depends on `indexmap` with Serde, and its required
   dependencies enable `serde_json`'s `preserve_order`, `raw_value`,
   and `float_roundtrip`.

9. **Load a pool on the first nonempty reference list.** In Claudine's
   `Prepared`, hold the two pools as `Section<IndexMap<Digest, _>>`
   and add internal `registered()` and `kinds()` accessors that call
   `get_with_dependencies`. Pass the relevant pool accessors to
   `accept_registered` and `accept_kinds`. Have one
   `restore_json_schema` helper for both record types. It consumes the
   ordered root `$defs` reference array, looks up each pair by digest,
   inserts bodies into a new ordered map, then replaces the array in its
   original root field. A missing field needs no pool. An empty list
   restores an empty object and needs no pool. Rebuild each nonempty
   typed list with the shared constructor, cloning typed entries and
   JSON values directly from the cached pools. Empty typed arrays
   construct an empty table and need no pool. Keep `ResolvedPayload`,
   `PreparedKind`, `Registry::globals`, and the fallback routes in Rule 6.
   Check `payload: null` before pool access. A kind never reads the
   typed pool. Globals never read a pool. Pool acceptance reads no other
   section. These relationships let the existing `OnceLock`s cache
   both successes and refusals without dependency cycles.

10. **Locate failures at the entry or reference that failed.** Require both
    pool members up front through `accept_sections` and `Sections::take`.
    A missing pool member is `UnusableRecord` at `/payload/<pool>`. A
    missing lookup, invalid digest element in root `$defs`, duplicate typed
    identity, duplicate typed JSON key, or duplicate emitted JSON key
    during reconstruction is `UnusableRecord` at its reference index.
    A wrong whole root `$defs` value is `UnusableRecord` at its field.
    The typed reference vector uses `Vec<Digest>`, so absent, null, and
    wrong type there are `MalformedArtifact` through typed Serde
    decoding. A digest of valid syntax pointing at a refused pool
    propagates that pool's exact `Refusal`, even through
    `Registry::check_all`. A sibling section may serve only from its own
    accepted value. `check_all` forces all five sections in wire order
    and returns the first refusal encountered in that traversal. Its
    registered and kind paths use the same accessors as their runtime
    lookups.

11. **Reuse the existing generation and source-input paths.** The Claudine
    example's `accept_candidate`, `check`, and `write` already invoke
    `check_all` directly or through `check_artifact`. Let the new
    `check_all` cover them all. In `shipped.rs::generate`, also check
    the candidate with `Registry::load_over` and `check_all` using
    both fresh lower fingerprints before returning bytes to
    `shipped_artifact_is_fresh`. Keep `FreshClaudine::prepare` as the
    staging step used by the example before its own validation over
    supplied lower candidates. The root script already stages all
    candidates before replacement. Keep production changes in the named
    files. Darkmatter's and Claudine's existing freshness test bodies and
    `source-inputs` already spell the shared `shipped/{mod,wire,wire_support}.rs`,
    `simplified/{definitions,types}.rs`, and `biscuit-hash/lib/src/xx.rs`.
    Claudine's manifest and test also spell Darkmatter's `shipped.rs`.
    Claudine's pooling code stays in its own existing source. No
    source-input lists or CI configuration need edits for these changes.

12. **Use the existing OS evidence path.** The three freshness tests
    compare fresh bytes to the same checked-in artifacts. Normal PR
    coverage supplies Linux and macOS, and the scoped nightly supplies
    native Windows and WSL2, including reuse of qualifying exact-tree
    evidence. That is the event mapping in `.github/ci/environments.json`
    and the repository instructions. Run local L1 for this change and
    record OS evidence by environment. The normal CI runs provide the
    post-implementation receipts. Add no CI matrix, OS-specific
    serializer, remote run prerequisite, or timing job.

### Baseline task

- [x] Capture release baseline
  - Before touching code or artifacts, create the temporary Cargo example
    `claudine/lib/examples/shipped_read_timing.rs`. Use
    `Registry::load(Some(shipped::ARTIFACT))`, assert
    `registry.refusal().is_none()`, start `std::time::Instant`, call
    `std::hint::black_box(registry.registered().expect("accepted registered section"))`,
    capture elapsed nanoseconds, then assert the registered count equals
    `CLAUDINE_TRIGGER_FILES.len()` and print the duration. The registry
    constructor must run before starting the timer. Call no section getter
    before the sample. Run
    `cargo run --locked --release -p claudine --example shipped_read_timing`
    once on the implementation host, without `work-counters`, and record
    the host, Rust version, command, and baseline in
    `./implementation-log.md`. Keep the same temporary example for
    Phase 4 and exclude it from the delivered changes.

### Wave 1

- [x] Compact atom fields
  - Edit `simplified-schema/lib/src/simplified/types.rs` and
    `simplified-schema/lib/tests/l1/shipped_artifacts.rs` for Rule 3.
    Replace the old description test with the compact-atom matrix below.
    Change the existing unsupported-wire-version case from version 2 to 1
    and keep its existing registry fallback assertions.

- [x] Validate deferred dependencies
  - Edit `simplified-schema/lib/src/shipped/mod.rs` and
    `simplified-schema/lib/tests/l1/shipped_sections.rs` for Rules 2
    and 5. Update the layout fixture to pin version 2 and edit its
    wrong-type fixture to match the new header. Add a dependency-refusal
    case preserving the pool's diagnostic and showing repeat access does
    not repeat decoding or validation.
  - In `simplified-schema/lib/src/`, update `simplified/definitions.rs`,
    `simplified/mod.rs`, and `shipped/wire_support.rs` for Rule 4.
    Exercise both duplicate indexes through the public constructor.

- [x] Bump Darkmatter revision
  - Edit only the revision in
    `darkmatter/lib/src/markdown/schemas/shipped.rs`. It changes in the
    same rollout as the compact atom fields and will be exercised after
    regeneration.

### Input robustness matrix

Default for every invalid shape is a located refusal at the crate's public
result, with no invalid data served and no artifact published. Make one
edit per negative row from an accepted checked-in or generated fixture.
Use the existing eager and deferred loader matrices for duplicate JSON keys,
trailing or invalid content, and strict JSON syntax. Add malformed JSON and
duplicate pool-key cases by editing raw section text so the test helper
cannot normalize those inputs. Cover nested repeated keys through the
existing deferred walker and one pool entry case. Test in process and use
the Claudine example's existing `run` hook for the publication assertion.

| Shared field validator | Control and explicit exceptions |
| --- | --- |
| `PropertyAtom::ty`, required | Valid authored type. Reject absence, null, and wrong type. |
| Compact boolean | Omitted or explicit `false` restores `false` and serializes omitted. `true` survives. Reject null and a wrong type. |
| Compact constraint vector | Omitted and explicit `[]` restore empty and serialize omitted. A nonempty array survives. Cover null, wrong whole type, mixed valid/invalid elements, and all-wrong elements on `constraints`. Prove `array_constraints` wiring with a nonempty control and one invalid element. |
| Compact description | Omitted or null restores `None` and serializes omitted. Empty and nonempty strings survive. Reject a wrong type. |
| Required pool section and map | A missing section refuses at load. Keep the empty-map control with all referring lists empty or absent. Test null, wrong whole type, mixed valid/invalid entries, all-wrong entries, and a malformed digest key on the typed pool. Give the JSON pool an accepted control and one wrong pair shape. |
| Pool entry pair | Both members are required. Test null, wrong member types, and missing or surplus tuple members through the typed pool, and a JSON entry whose body is neither object nor boolean through the JSON pool. Use valid fingerprints in shape cases so a hash mismatch cannot mask the tested rule. |
| Ordered typed references | Required list; `[]` is an empty table. Test absence, null, wrong whole type, one wrong element among good ones, and all-wrong elements. A missing well-formed digest, duplicate portable identity, and duplicate generated key each get the reference index. |
| Root `$defs` references | An absent field stays absent. `[]` restores `{}` in place. Test null, wrong whole type, mixed and all-wrong elements, a missing well-formed digest, and distinct ref digests that reconstruct the same emitted key. Cover both registered and kind callers with a valid control and one bad reference each. |
| Required nullable host fields | Keep the existing catalog description matrix. Test presence and explicit null for trigger `payload`, and cover missing `shape` and `union_arms` plus the shape/arms exclusivity check. Null payload is an accepted matcher-only wire record. Exactly one of shape and arms carries a prepared payload. |

Exercise unknown-field rejection for atoms and trigger records. Audit the
load-bearing code for Serde defaults, optional fields that conflate null with
absence, `filter_map` on parsed fields, and discarded results from
`unwrap_or_default()` or `.ok()`. The compact defaults and root `$defs`
absence behavior above are intentional. The existing lookup fallback may
discard a cached refusal only at the public serving boundary.

### Phase checkpoint

From `simplified-schema/`, run the shared-wire slice once Wave 1 is
integrated. The area uses `_test` plus a separate minimal build, so its
`test-slice` wrapper does not accept this recipe and its minimal gate runs
the full suite. The selected tests use generated fixtures independently of
the still-version-1 embedded artifacts. Freshness runs after regeneration.

```sh
BISCUIT_TEST_NARROW='test(shipped_sections) | test(shipped_artifacts::a_definition_table) | test(shipped_artifacts::compact_atom) | test(simplified::definitions::tests)' \
  just _test simplified-schema --features work-counters,terminal
```

## Phase 2 — Claudine pooling and deferred reconstruction

- [x] Encode pooled payload
  - Implement Rules 6 and 7 in the existing
    `claudine/lib/src/composition/schema/shipped.rs`. Keep the pre-pool
    source records as the comparison and fallback inputs. Keep exact
    serialized pair bytes in the builder until deduplication is complete.
  - Put builder tests in the same source file. Factor insertion with an
    explicit digest from the fingerprinting call so a test can pass the
    same digest for distinct bytes and exercise the production collision
    branch. Test reuse for exact pairs, separate keys for equal bodies
    in different member orders, and separate keys for the same identity
    with different bodies. Cover both pair encodings and prove an
    unrelated insertion or reorder changes neither existing digest.
    Assert first-use order.

- [x] Restore prepared records
  - In the same file, wire the pooled data through `accept_sections`,
    the new `Prepared` accessors, `accept_registered`, `accept_kinds`,
    and `Registry::check_all` as specified in Rules 8–10. Keep the
    current inventory checks, shape-versus-union check, native default
    paths, digest revision check, and all current runtime return types.
    Reject a second occurrence of an emitted JSON key during insertion.
    Decode section data on demand through the same accessors used by
    the public serving methods.
  - Add `Registry::registered_payload(&self, path: &str) -> Option<ResolvedPayload>`
    as the registry-local path lookup and delegate the existing free
    `registered_payload` to it. This gives tests the exact production
    lookup used by `bundle::profile_of_with` without replacing a
    process-wide registry. Keep `formal_sequence_kind` and its call in
    `composition/sequence/mod.rs` on `Registry::kinds()`.
  - Add the fresh-fingerprint check in `shipped.rs::generate` per Rule 11
    and retain the generator example's existing staged acceptance and
    publication path. Update Rust documentation on the changed wire,
    section, and generation contracts with the code.

### Phase checkpoint

From `claudine/`, run
`BISCUIT_TEST_NARROW='test(composition::schema::shipped::tests)' just test-library`
for the builder tests. The complete decode and fallback cases use the new
checked-in artifact and follow regeneration.

## Phase 3 — Regeneration and regression coverage

- [x] Regenerate three artifacts
  - From the repository root run `just shipped-schemas`. Confirm all
    three `lib/generated/shipped.json` headers, the preparation revisions
    in Rule 2, Claudine's five member lines in Rule 6 order, and version 2
    acceptance over the staged lower bytes.
  - Use byte lengths from `Path.stat().st_size` for the three artifacts.
    Record them in `./implementation-log.md` and enforce the two caps
    from the definition of done before advancing. A size breach is a
    failed wire implementation. Inspect omitted atom fields, pair
    interning, and accidental inline copies against Rules 3 and 6–7
    before regenerating. Compare
    `claudine/lib/generated/globals.lifecycle.json` to its original
    bytes and confirm the registration sources are untouched.

### Wave 2

- [x] Prove prepared parity
  - Own `claudine/lib/tests/l1/shipped_artifacts.rs` in this wave.
    Replace the direct `mechanism::accept::<ClaudinePayload, _>`
    comparison in
    `the_checked_in_artifact_round_trips_to_uncached_preparation_in_order`
    with `Registry::registered_payload` and `Registry::kinds`
    comparisons against `prepare_payload`'s full records. Use compact
    serialized equality for each lowered schema, typed definition table,
    shape, and union-arm list. Also assert root key order, allocation
    order, and `key_for_json` for every typed definition. Compare each
    default provenance map as native paths by collecting the portable
    path segments, validate that each served digest equals
    `CanonicalDigestRecord::digest()`, and check kind path and claimed
    kind order. Keep the globals comparison and the inventory assertions.
  - Assert the two arms of `schemas/inline-composition.yaml` and check
    its recursive `stack` / `item` definitions by following their
    `$ref` strings within the same root schema and their typed
    `DefKey` references within the same table. Both are present in the
    current prepared artifact. Add an ordered fixture round trip with
    two records sharing an identity but carrying different bodies and
    nested member orders. Verify the runtime views preserve absent and
    empty root `$defs` and empty typed lists. Use a separate fixture
    with all lists empty or absent and a malformed pool. Its runtime
    lookups serve without the pool, and `check_all` still refuses the
    malformed pool.
  - Extend `cold_accepted_lookups_prepare_nothing` to read the formal
    sequence kind alongside the normal compiled host and globals and
    keep its zero preparation, merge-check, and compile-check assertions.
    Replace the source-mismatch test's `decoded_checked_in` helper
    with the already decoded `Value` payload when generating its
    changed-source header. The v2 payload is pooled data.

- [x] Prove lower fallback
  - Use the existing simplified-schema registry version-1 matrix from
    Wave 1. Add a version-1 case to
    `darkmatter/lib/tests/l1/shipped_artifacts.rs` using
    `assert_falls_back` and `Registry::baseline_json_schema()`. Assert
    `UnsupportedWireVersion` at `/header/wire_version` and compare the
    baseline from compiled text with the accepted one.
  - Confirm the three freshness tests and both higher owners'
    `source-inputs` retain the dependencies in Rule 11. The newly
    added example is only a temporary timing tool and is removed in
    Phase 4.

### Refusal tasks

- [x] Prove fallback isolation
  - Extend `claudine/lib/tests/l1/shipped_artifacts.rs` with the Phase 1 matrix,
    a wrong pool fingerprint, a valid version-1 header, and two
    well-formed digests pointing to one repeated identity or generated
    key. Check pointer, reason, and parser coordinates where present.
    Use `profile_of_with(inventory, &|path| registry.registered_payload(path))`
    for trigger fallback. Get `inventory` via the public
    `RegistrationInventory::claudine_lists()` before taking the work
    snapshot because it verifies the process's accepted profile.
    Use `Registry::kinds()` for kind fallback.
    Compare trigger fallback with the accepted profile's payload schemas
    and kind fallback with the accepted kind views. Under
    `work-counters`, assert text trigger preparation
    via `PayloadMergeCheck` and `PayloadCompileCheck` and kind fallback
    via `ShippedRuntimePreparation`. A bad typed pool leaves kinds
    and globals usable with zero preparation for those views. A bad
    JSON pool falls back for the real trigger and kind records and
    still serves globals. Repeat the reads for each bad pool and
    check that the first pool and dependent refusals count once apiece.

- [x] Prove generation safety
  - Add a malformed pool and a digest mismatch to the generator's
    existing in-process `run` tests. Assert the original pool
    diagnostic reaches stderr through emit and check. Verify a refused
    write leaves the prior artifact and lifecycle bytes intact, and
    emit returns no bytes or lifecycle candidate. Use the existing
    fixture encoder for semantic edits and raw text mutations for
    malformed or duplicate-key input.

### Phase checkpoint

Run the following slices sequentially from their package directories.
The canonical recipes enable their normal test features; supply
`work-counters` for the Claudine library slice explicitly.

- Simplified Schema: `BISCUIT_TEST_NARROW='test(shipped_)' just _test simplified-schema --features work-counters,terminal`
- Darkmatter: `just test-slice 'test(shipped_) | test(schema_language_ownership_guard) | test(effective_schema_layering)'`
- Claudine: `BISCUIT_TEST_NARROW='test(shipped_artifacts) | test(claudine_schema_shipped_corpus)' just test-library --features work-counters`

Run the root generation command again after the slices and verify it
reports that every shipped artifact is current. Check the final tree for
unexpected generated or published-format changes.

## Phase 4 — Release check and documentation

- [x] Verify release timing
  - Re-run the Phase 1 example once on the same host with exactly the
    same release command, Rust toolchain, features, and timing boundary.
    Balance execution conditions by running both samples outside other
    builds and tests. Compare elapsed nanoseconds against the recorded
    baseline. The first `registered()` includes both pool reads, exact
    byte fingerprinting, and reconstruction of all six records.
  - An equal or faster result completes the timing check. On a slower
    result, retain both figures and profile the same invocation locally,
    attributing time to the strict JSON walk, typed pool decode, and
    reconstruction. Remove repeated work demonstrated by that profile
    within the chosen pipeline. Keep one decode and byte hash per pool
    entry, move each owned root and its inline fields directly into
    the final record, and use one pre-sized map or table per
    reconstruction. Preserve duplicate-key validation, all diagnostics,
    and the data contracts in Phase 1. Verify the corrected candidate
    against the original baseline and rerun the regeneration and
    Claudine parity checks for code changed by the repair. Record the
    initial result, cause, fix, and corrected result. Remove
    `shipped_read_timing.rs` after the passing sample. This check and
    any correction verification run outside CI.

### Wave 3

- [x] Document wire behavior
  - In `simplified-schema/docs/topics/shipped-artifacts.md`, document
    version 2 and version 1 refusal, the four omitted fields, the final
    three measured sizes, the required pools and dependency graph,
    and field, reference, and pool refusal examples. Update the shared
    fallback diagram and label any retained old measurement with its
    format. Point the Simplified Schema README's shipped-artifact link
    at the updated overview. Keep a developer-facing example for an
    absent versus empty `$defs` field and for the difference between
    a missing pool section and a refused pool member.
  - In `claudine/docs/topics/schemas.md`, update “How the built-in copy
    is prepared” to cover all four shipped YAML kinds and how each
    first view reads only its dependencies. Update the diagram so
    accepted headers, pool dependencies, and compiled-text fallback
    agree with the reader. Explain the two pool refusal cases and point
    to the shared guide for generation and wire details.

- [x] Refresh repository skills
  - Update `.claude/skills/simplified-schema/SKILL.md` and
    `shipped-and-identities.md`, `.claude/skills/darkmatter/SKILL.md`
    and `schema.md`, and `.claude/skills/claudine/SKILL.md` and
    `cli-commands.md` where they describe artifact layout, revisions,
    and fallback. Keep the byte-level reference in the shared guide.
    The change has no caller-facing syntax, CLI, or API usage change,
    so it requires no caller-skill publication.

- [x] Run final verification
  - Run `just test` and `just lint` from the Simplified Schema,
    Darkmatter, and Claudine package areas. Use their normal L1 recipes.
    Record actual results by environment and the standard PR/nightly
    freshness coverage described in Rule 12. A failure in a touched
    path is resolved and rerun on that path before completion.
  - Run `git diff --check`. Confirm the three artifacts meet their byte
    and version criteria, lifecycle and published format files retain
    their previous bytes, and the temporary timing example is gone.

### Phase checkpoint

Record the commands, results, final byte sizes, timing pair, pool
diagnostic and fallback evidence, and unobserved CI legs in
`./implementation-log.md`. Check every definition-of-done item against
the evidence. Present the finished implementation for review with the
active fix directory in place.