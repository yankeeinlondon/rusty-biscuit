---
$schema: "feature-review.yaml"
ready: false
findings:
  - id: R4-F1
    priority: high
    description: The round-trip test misses property reordering in typed trigger shapes
    result: fixed
  - id: R4-F2
    priority: high
    description: The pool tests miss a repeated key inside an entry
    result: fixed
  - id: R4-F3
    priority: low
    description: Regeneration references misstate which artifacts the command reads or writes
    result: fixed
  - id: R4-F4
    priority: low
    description: Claudine's public Rust documentation links to an inaccessible pool type
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.2-sol"
recurrence: true
created: "2026-12-01T18:08:15+00:00"
spec: "2026-12-01-shipped-artifact-size/spec.md"
implemented: true
description: "A **fix** review of `2026-12-01-shipped-artifact-size/spec.md`"
fix: "2026-12-01-shipped-artifact-size/review-4.md"
previous: "2026-12-01-shipped-artifact-size/review-3.md"
next: "2026-12-01-shipped-artifact-size/review-5.md"
implemented-by: "claude/opus"
repaired-on: "2026-12-01T18:17:59+00:00"
---

# Shipped artifact size review, iteration 4

**Production readiness is pending four findings.** The artifact sizes, byte-for-byte freshness, and runtime fallback checks passed. Two required test assertions are missing, and two documentation findings remain. Every repair is available within the current design.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R2-F1 — Artifact references misstate when shipped data is read or refused** | R2-F1.1a, R2-F1.1b in review 3. R2-F1.2–R2-F1.5 were closed in review 3. | **verified fixed** | Both shared-guide passages distinguish schema preparation from lifecycle generation. The schema path calls `prepare_payload`, whose unused parameter and registry reads match its docs. Fresh lower artifacts supply the recorded fingerprints and candidate checks. Read the previous closed passages and reran the affected refusal and freshness tests. [Root command](simplified-schema/docs/topics/shipped-artifacts.md#what-the-root-command-does), [Fresh generation](simplified-schema/docs/topics/shipped-artifacts.md#fresh-generation), [Claudine payload preparation](claudine/lib/src/composition/schema/shipped.rs#L568) | None at the repaired sites. R4-F3 covers separate references. |
| **R3-F1 — Claudine's generator and lifecycle comments overstate uncached preparation** | R3-F1.1–R3-F1.6 | **verified fixed** | **.1** The example's emit bullet describes the lower-byte comparison, and its shared generation documentation names both lower registries and Claudine's lifecycle catalog read. **.2** `lifecycle_artifact` documents the `claudine_registry` → `claudine_globals` call path. **.3** `FreshClaudine` explains text preparation and the use of the fresh fingerprints. **.4–.5** Both test comments and the renamed fresh-preparation test match the current path, and nextest ran it at L1. **.6** The native-path comment says “preparation from text.” The lower-only generators still follow their uncached paths. [Example](claudine/lib/examples/shipped_schemas.rs#L8), [Lifecycle generation](claudine/lib/src/composition/lifecycle/mod.rs#L169), [Schema generation](claudine/lib/src/composition/schema/shipped.rs#L647), [Test helper](claudine/lib/tests/l1/shipped_artifacts.rs#L52), [Native-path comment](claudine/lib/src/composition/schema/shipped.rs#L196) | None at the repaired sites. R4-F3 covers separate references. |
| **R3-F2 — The deferred-loading overview promises that every other section still serves** | R3-F2.1–R3-F2.5 | **verified fixed** | **.1** The guide and its diagram cover dependent refusals. **.2–.3** The shared Rust overview and `accept_deferred` docs describe first-read refusal for dependents and continued service for independent sections. **.4** The Simplified Schema skill gives the same rule. **.5** The shared L1 module overview and Darkmatter's guide describe the rule, including the catalog and baseline example. The Claudine pool isolation, Darkmatter catalog refusal, and shared dependency-caching tests passed. [Shared guide](simplified-schema/docs/topics/shipped-artifacts.md#deferred-sections), [Rust overview](simplified-schema/lib/src/shipped/mod.rs#L7), [Deferred reader](simplified-schema/lib/src/shipped/mod.rs#L580), [Repo skill](.claude/skills/simplified-schema/shipped-and-identities.md#L23), [Darkmatter guide](darkmatter/docs/topics/schemas/definition.md#L480), [Shared tests](simplified-schema/lib/tests/l1/shipped_sections.rs#L1) | None. |
| **R1-F1 — The specified corruption cases lack runtime fallback coverage** | R1-F1.1–R1-F1.10, previously closed | **verified fixed** | Reran the three missing-reference cases, both fingerprint and both malformed-pool cases, version 1, and the accepted and no-reference controls. The runtime tests compare normal consumer results and count preparation for each view before checking the full artifact. [Review 1 ledger](./review-1.md#finding-ledger), [Runtime tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1090) | None. R4-F2 is a separate input coverage gap for a repeated member inside an entry. |
| **R1-F2 — The shipped-artifact reference gives incorrect examples and loading rules** | R1-F2.1–R1-F2.6, previously closed | **verified fixed** | Reran the explicit-empty-description case and the eager and deferred loader tests. The pool examples match the checked-in pairs and distinguish typed triggers from kinds with lowered definitions. The loading diagram presents the reader before its pool dependencies. The Claudine generation passages and the uncached Darkmatter references match the traced paths. [Review 1 ledger](./review-1.md#finding-ledger), [Atom test](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L694), [Pool guide](simplified-schema/docs/topics/shipped-artifacts.md#pooled-definitions), [Loading diagram](simplified-schema/docs/topics/shipped-artifacts.md#across-the-three-owners) | None at the repaired sites. |

## Unblocked Findings

### R4-F1 (high) — The round-trip test misses property reordering in typed trigger shapes

**Authority — specification, Verification, and plan, Phase 3 Wave 2.** The specification says to “check definition and nested property order” in the served-versus-prepared comparison. The plan calls for “compact serialized equality for each lowered schema, typed definition table, shape, and union-arm list.” [Verification](./spec.md#verification), [Comparison task](./plan.md#wave-2)

The defect class is an order-sensitive projection tested with equality that ignores map order. The two assertions in Claudine's round-trip test compare `SchemaShape` values directly. Simplified Schema uses `IndexMap` to retain declaration order, and its equality accepts the same keys and values in a different order. The typed object shape and the typed arms travel independently of the lowered schema and the typed definition table, so the compact equality checks on those other projections cannot catch this change. [Round-trip assertions](claudine/lib/tests/l1/shipped_artifacts.rs#L232), [Shape fields](simplified-schema/lib/src/simplified/types.rs#L87), [Registered payload fields](claudine/lib/src/composition/schema/shipped.rs#L158)

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F1.1 | Claudine `Registry::registered_payload`, typed object shape | Swapped the first two typed `shape.properties` entries in a copy of `schemas/composition.yaml`'s artifact record. | The served keys became `model`, `agent` from `agent`, `model`. The current equality assertion still passed. | The parity assertion detects the reordered properties. |
| R4-F1.2 | Same lookup, typed root-union arms | Swapped the same two properties inside the first arm of `schemas/inline-composition.yaml`'s artifact record. | The served arm's keys changed in the same way. The current arm-list equality still passed. | The parity assertion detects reordering within an arm as well as the arm order. |
| R4-F1.3 | Same lookup, typed named-definition table and its key index | A shared typed identity with a different body, plus the authored allocation order in the checked-in record. | Clean. Compact byte comparisons include each nested map in the table. Separate assertions check allocation order and generated-key lookup. | A reordered table or nested definition changes the comparison, and a wrong generated-key lookup fails. |
| R4-F1.4 | Same lookup, lowered trigger JSON Schema | Reordered the nested body of a lowered definition in the existing ordering test. | Clean. The ordering fixture checks the changed member order, and the full comparison checks compact JSON of each served trigger schema. | A change to root or nested order changes the comparison. |
| R4-F1.5 | Claudine `Registry::kinds`, lowered kind JSON Schema | Checked-in kind schemas and the fixture's absent and empty root `$defs`. | Clean. The full kind comparison checks compact JSON and root-key order, and the ordering fixture checks absent versus empty. | The comparison detects root and nested order changes and preserves the distinction between absence and emptiness. |

Use the test's existing `compact` helper for `shape` and `union_arms` in the full comparison. The current artifact already exercises object and union records. The two assertion changes cover their full nested content. [Round-trip test](claudine/lib/tests/l1/shipped_artifacts.rs#L220), [Ordering fixture](claudine/lib/tests/l1/shipped_artifacts.rs#L400)

### R4-F2 (high) — The pool tests miss a repeated key inside an entry

**Authority — specification, When a section is read, and plan, Input robustness matrix.** The specification requires `MalformedArtifact` for “a repeated JSON key in a pool.” The plan calls for a raw duplicate pool-key case and for covering “nested repeated keys through the existing deferred walker and one pool entry case.” [Refusal contract](./spec.md#when-a-section-is-read), [Input matrix](./plan.md#input-robustness-matrix)

The defect class is a loader test that covers a repeated key in its outer map and skips a repeated key in the entry bytes passed to a second decoder. Claudine's repeated-key fixture duplicates the digest key in the pool map. The typed and lowered pair readers both borrow raw entry bytes and decode them after Simplified Schema's recursive duplicate-key check. The current implementation handles the nested case. A regression that stops walking inside a pair would escape the pool-map test. In a lowered definition, the repeated member would then reach the fingerprint check and lose the malformed JSON diagnostic at the nested key. [Pool-entry decoder](claudine/lib/src/composition/schema/shipped/pool.rs#L34), [Shared decoder](simplified-schema/lib/src/shipped/wire.rs#L181), [Pool-map fixture](claudine/lib/tests/l1/shipped_artifacts.rs#L996)

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F2.1 | Claudine typed and lowered pool entry validation through the common deferred decoder | Copied the accepted artifact. In separate runs, repeated `name` in the typed pair's identity and `type` in the lowered pair's body. Checked each with the shipped example's `--check --artifact`. | Control exited 0. Both edits exited 1 with empty stdout and `MalformedArtifact`. The pointers ended in `2cd44edf0182840c/0/name` and `9c40a444079810b4/1/type`, with coordinates. The automated suite has no pool-entry fixture for either shape. | One public-reader test locks in the recursive check and the nested pointer within a pool entry. |
| R4-F2.2 | Pool map validation and generator candidate checks | The L1 fixture repeats a typed pool digest key. The generator test uses that edit in emit, check, and write. | Clean. The shared section checker catches the repeated pool key before pair decoding. Each command returns the pool pointer and the test checks that no file is published. The lowered map uses the same section checker. | Refuse a repeated digest key at its pool-map pointer and publish nothing. |
| R4-F2.3 | Shared deferred loader for ordinary sections | L1 repeats `x` in a section object and exercises invalid syntax and content after the document. | Clean. The located repeat refusal precedes record validation. A single recursive decoder handles Claudine's registered and kind sections, both pools, and Darkmatter's deferred sections. | Reject repeated keys, invalid syntax, and trailing content. |
| R4-F2.4 | Shared eager loader used by Simplified Schema | L1 repeats a top-level key and a `$schema` key inside a payload record. | Clean. Both report `MalformedArtifact` at the repeated key, including the nested path. | Refuse the whole document with the offending key located. |

Add one raw edit to the Claudine public `Registry` refusal rows, preferably the lowered pair's repeated `type` member. Assert `MalformedArtifact`, the nested pointer, and coordinates. Both pools use the same recursive checker, and publication and view fallback already have separate coverage. [Public refusal rows](claudine/lib/tests/l1/shipped_artifacts.rs#L925), [Candidate safety test](claudine/lib/tests/l1/shipped_artifacts.rs#L1491)

### R4-F3 (low) — Regeneration references misstate which artifacts the command reads or writes

**Authority — specification, Version and regeneration and Documentation.** The specification directs maintainers to use the root recipe, requires validation before replacement, and keeps Claudine's lifecycle artifact format outside the version change. A maintainer inspecting either regeneration route needs to know which inputs it can reuse and which files it can replace. [Regeneration and documentation requirements](./spec.md#version-and-regeneration)

- The root Python coordinator's module description says every example prepares without reading any checked-in artifact and repeats that generation never reads one. The coordinator invokes Claudine's full example. Its schema payload preparation reads both compiled lower registries, and its lifecycle event registry reads Claudine's compiled catalog when available. The root and package commands both work with fallback on refusal, and emit compares any supplied lower candidates with its fresh bytes. Describe those distinctions in the script, using the corrected shared guide as the reference. [Coordinator description](scripts/shipped_schemas.py#L2), [Claudine example](claudine/lib/examples/shipped_schemas.rs#L26), [Root command guide](simplified-schema/docs/topics/shipped-artifacts.md#what-the-root-command-does)
- Claudine's generator test says “emitting checks no lower artifact.” The test passes stale values as the compiled-lower comparison inputs and checks that emit succeeds. Its generation function still reads the lower registries, and other emit cases validate supplied lower candidates. Scope the assertion label to the compiled-byte freshness check. [Emit assertions](claudine/lib/tests/l1/shipped_artifacts.rs#L1283), [Candidate validation](claudine/lib/examples/shipped_schemas.rs#L254)
- Claudine's schema guide says `just shipped-schemas` run inside `claudine/` rewrites only Claudine's shipped artifact. The recipe writes its schema artifact and the separate lifecycle artifact. The L1 generator test made both stale, ran the write path, and verified both replacements. The guide should name both files and say that `--check` checks both. The package recipe's own comments already do. [Claudine guide](claudine/docs/topics/schemas.md#L1576), [Package recipe](claudine/justfile#L492), [Write assertions](claudine/lib/tests/l1/shipped_artifacts.rs#L1290)

### R4-F4 (low) — Claudine's public Rust documentation links to an inaccessible pool type

**Authority — specification, Share whole definitions in Claudine and Documentation.** The public shipped-artifact reference should explain how the pool encoding relates to the complete prepared records a caller sees. [Pool contract](./spec.md#share-whole-definitions-in-claudine)

`cargo doc --locked --offline -p claudine --no-deps` reported two broken references to the pool's wire representation. The public shipped module links to the private `pool::PooledPayload`. The public `ClaudinePayload` docs use `PooledPayload` unqualified, which also fails resolution since the type moved into the private module. Replace both links with public-facing descriptions that point to the pooled-definitions guide. The wire type can remain private. [Module reference](claudine/lib/src/composition/schema/shipped.rs#L15), [Public payload reference](claudine/lib/src/composition/schema/shipped.rs#L110), [Pool guide](simplified-schema/docs/topics/shipped-artifacts.md#pooled-definitions)

## Recurrence

**R4-F3** is a newly found sibling of **review-3.md, R3-F1 — Claudine's generator and lifecycle comments overstate uncached preparation** and **review-2.md, R2-F1 — Artifact references misstate when shipped data is read or refused**. It also repeats the generation-reference class in **review-1.md, R1-F2 — The shipped-artifact reference gives incorrect examples and loading rules**. The previous repairs corrected the named guidance and comments. The sweep should also have checked the root recipe's Python coordinator, the example's emit assertion text, and the package-local invocation described in Claudine's guide. The new instances need wording changes within the existing command behavior.

## Verification

| Requirement | Evidence |
| --- | --- |
| Byte caps, versions, and revisions | Checked-in sizes are **2,418,904 bytes** for Claudine (cap **2,500,000**), **1,212,723 bytes** for Darkmatter (cap **1,250,000**), and **7,003 bytes** for Simplified Schema. All are wire version 2. The preparation revisions are 8, 6, and 6, respectively. The published registration tree and separate lifecycle artifact have no byte differences from `9a7718c9f`. |
| Freshness and candidate validation | All three declared L1 `shipped_artifact_is_fresh` tests passed on Linux. Claudine's actual `just shipped-schemas --check` exited 0. The L1 example tests cover emit, check, and write and verify that a refused candidate publishes nothing. Claudine's pool implementation belongs to Claudine, so a change selects its L1 suite through the production source change. The higher owners' cross-package source-input rules and declarations still cover the shared encoding and digest code. [Candidate tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1283), [Test-input rules](docs/cicd/test-inputs.md#another-packages-source-source-inputs) |
| Prepared lookups and compact fields | L1 checks reconstituted typed definition tables, generated-key lookup, lowered property order, recursive references, root-union content, imported default provenance, and stored validator digests. The order probe found the typed shape and union-arm assertion gap in R4-F1. The Simplified Schema L1 matrix verifies all four compact defaults and non-default values, including an explicit empty description. [Claudine comparison](claudine/lib/tests/l1/shipped_artifacts.rs#L220), [Compact atom tests](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L652) |
| Deferred decoding and fallback | L1 work counters confirm cold accepted lookups do no runtime preparation. Missing references and damaged pools refuse the relevant views, and every owner refuses version 1. The dependent-section tests confirm that refusal details survive propagation and that each section counts its refusal once. [Claudine consumer tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1090), [Shared dependency tests](simplified-schema/lib/tests/l1/shipped_sections.rs#L153) |
| Cold registered read | The implementation log records **67.5 ms before** and **44.9 ms after** from the same release probe with the header already accepted. The new measurement includes both pool reads, fingerprint verification, and reconstruction. This review used the recorded measurement. [Release timing](./implementation-log.md#release-timing) |

The focused Linux runs passed **164 Claudine, 54 Darkmatter, and 155 Simplified Schema L1 tests**, with no test reaching five seconds. The test binaries are declared, the affected files are included as modules, and the Claudine and Simplified Schema runs enabled `work-counters`. L1 exercises the applicable public API and file-generation behavior. The verification also used the shipped Claudine example for the two nested-key cases. Cross-OS freshness remains part of normal CI coverage.

### Input robustness

The eager reader checks the whole JSON document, and the deferred owners check layout and header before reading section bodies. A malformed section is withheld, an independent view can still serve, and generator validation withholds a refused candidate. The focused runs covered absent, null, wrong-type, mixed-element, wrong-element, and empty shapes across the compact atom and pool validators. The raw-layout and JSON checks covered trailing content, invalid syntax, and duplicate keys. R4-F2 records the missing nested pool-entry fixture. [Eager loader](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L238), [Deferred loader](simplified-schema/lib/tests/l1/shipped_sections.rs#L87), [Pool refusal tests](claudine/lib/tests/l1/shipped_artifacts.rs#L938)

- Omitted atom flags and constraint lists restore their defaults. An omitted or null description restores no description. Empty text is preserved, `ty` is required, and unknown fields are refused.
- An empty typed list restores an empty table. An absent root `$defs` stays absent. An empty list restores an empty `$defs` object in place. These shapes skip the relevant pool, and an empty pool is valid when no record needs it.
- The trigger's `payload` field is required. Explicit null is a matcher-only record. A non-null payload carries both the shape and union-arm fields, with exactly one carrying the prepared value.

The load-bearing defaults and nullable fields follow these listed cases. The serving accessors use cached refusals to choose the text fallback. The implementation log now describes the historical aggregate fallback counter and the current per-view assertions separately. [Implementation log correction](./implementation-log.md#tests-added-implemented-directly-no-subagents)

## Repair

> **started at:** 2026-12-01T18:17:59+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R4-F1 | The round-trip test misses property reordering in typed trigger shapes | fixed | Class: an order-sensitive projection compared with equality that ignores map order (`IndexMap`/`Map` equality). Every child below is closed, including the discovered sibling R4-F1.6 and the Claudine and Simplified Schema sibling sites listed there. |
| R4-F1.1 | Typed object shape: reordered `shape.properties` fails the parity assertion | fixed | `the_checked_in_artifact_round_trips_to_fresh_preparation_in_order` now also compares `compact(&served.shape)` with `compact(&expected.shape)`. New test `a_reordered_typed_shape_or_arm_fails_only_the_compact_comparison` swaps the first two properties of `schemas/composition.yaml`'s served shape (`IndexMap::swap_indices(0, 1)`) and asserts the copy still compares `==` while its compact encoding differs, so the assertion is load-bearing. Claudine shipped-artifacts slice: 88/88 passed; new test 0.22 s. |
| R4-F1.2 | Typed root-union arms: reordering within an arm fails the parity assertion | fixed | The same round-trip test compares `compact(&served.union_arms)`; the new test swaps two properties inside arm 0 of `schemas/inline-composition.yaml` and asserts both the arm and the whole arm list change compact form but stay `==`. |
| R4-F1.3 | Typed definition table and key index (reviewer: clean) | clean | Already compared by `compact(&*served.definitions)`, the `allocation(..)` order check, and the `key_for_json` lookup loop in the round-trip test; unchanged. |
| R4-F1.4 | Lowered trigger JSON Schema (reviewer: clean) | clean | Already compared by `compact(&*served.json_schema)` and `root_keys`; the ordering fixture compacts each `$defs` member; unchanged. |
| R4-F1.5 | Lowered kind JSON Schema (reviewer: clean) | clean | The kind comparison already uses `compact(&*served.json_schema)` and `root_keys`. Sweep sibling in the ordering fixture fixed: the `kinds()[2].json_schema["$defs"]` check was a plain `Value` comparison and now uses `compact`. |
| R4-F1.6 | Sweep sibling: Darkmatter fallback-parity checks compare views with order-insensitive equality | fixed | `darkmatter/lib/tests/l1/shipped_artifacts.rs`: `assert_falls_back` adds compact comparisons for the global catalog (via a `globals_view` over `GlobalCatalogRecord::of`), `baseline_json_schema`, `inline_baseline`, `function_catalog`, and `effect_catalog`; the version-1 test compacts the baseline comparison. Claudine siblings fixed the same way: the round-trip globals check, `assert_falls_back`, and `assert_views` (new `globals_view`). Simplified Schema sibling: `a_definition_table_round_trips_as_ordered_pairs` now also compares the re-encoded bytes. Darkmatter slice: 55/55 passed. |
| R4-F2 | The pool tests miss a repeated key inside an entry | fixed | Class: a loader test covers a repeated key in the outer map but not inside entry bytes that a second decoder reads. Sweep of second-pass decoders: Claudine `shipped/pool.rs` (`&RawValue` entries) had no nested test, now added; Simplified Schema `wire.rs` eager `decode_payload` (R4-F2.4) and deferred `decode_section` (R4-F2.3) already covered; Darkmatter `shipped.rs` has no `RawValue` and uses the shared `decode_section`; `numeric/ingress.rs` `RawValue` is JSON input admission, not shipped-artifact decoding. |
| R4-F2.1 | Repeated key inside a pool entry refuses as `MalformedArtifact` at the nested pointer, with coordinates, through the public `Registry` | fixed | Helper `repeated_key_in_first_entry(pool, index, key)` finds the first entry of a pool in the checked-in text (no hard-coded digest) and repeats one key inside it, keeping the old digest. `refusal_rows!` rows `a_repeated_key_in_a_typed_identity` (`/payload/typed_definitions/<digest>/0/name`) and `a_repeated_key_in_a_lowered_body` (`/payload/json_schema_definitions/<digest>/1/type`) assert `MalformedArtifact`, the exact nested pointer, line and column, and a cached refusal through the public `Registry`. Isolation tests `a_repeated_key_in_a_typed_entry_falls_back_for_triggers_alone` and `a_repeated_key_in_a_lowered_entry_falls_back_for_triggers_and_kinds` check fallback with work counters and that globals (and kinds, for the typed pool) still serve. Times alone: 0.31, 0.22, 1.94, 2.10 s. An exact-pointer assertion fails if the refusal moves to the pool-map pointer or becomes a fingerprint `UnusableRecord`. |
| R4-F2.2 | Repeated pool digest key (reviewer: clean) | clean | `a_repeated_pool_key` row and `a_refused_pool_stops_every_mode_and_publishes_nothing` pass unchanged. |
| R4-F2.3 | Shared deferred loader for ordinary sections (reviewer: clean) | clean | `simplified-schema/lib/tests/l1/shipped_sections.rs::a_repeated_key_inside_a_section_refuses_that_section` refuses `{"x":1,"x":2}` at `/payload/limit/x` through the shared `decode_section`. |
| R4-F2.4 | Shared eager loader (reviewer: clean) | clean | `simplified-schema/lib/tests/l1/shipped_artifacts.rs` covers a repeated top-level key and a repeated `$schema` inside a payload record at `/payload/definitions/0/json_schema/$schema`. |
| R4-F3 | Regeneration references misstate which artifacts the command reads or writes | fixed | Class: a description of a regeneration route misstates which artifacts it reads or which files it replaces. All three named sites and the sweep sibling R4-F3.4 are corrected; the sweep checked the root, Claudine, Darkmatter, and Simplified Schema recipes, the three `shipped_schemas` examples, Claudine `lifecycle/mod.rs`, the shipped modules, the area docs that name `shipped-schemas`, the three repo skills, and the caller skills, and found them accurate. |
| R4-F3.1 | Root Python coordinator's module description | fixed | `scripts/shipped_schemas.py` module docstring (docstring only) now says no example reads its own crate's artifact, Claudine's schema preparation reads the compiled-in Simplified Schema and Darkmatter registries and its lifecycle registry reads Claudine's host catalog, each with text fallback on refusal, emit compares `--lower` candidates with fresh bytes, and publication replaces the three artifacts plus Claudine's lifecycle file. `python3 -I scripts/shipped_schemas.py --help` runs. |
| R4-F3.2 | Claudine generator test's "emitting checks no lower artifact" label | fixed | Claudine generator test label now reads "emitting does not require the compiled-in lower artifacts to equal fresh generation" (message only). Generator slice: 2/2 passed. |
| R4-F3.3 | Claudine schema guide's package-local `just shipped-schemas` description | fixed | `claudine/docs/topics/schemas.md`: `just shipped-schemas` inside `claudine/` rewrites `lib/generated/shipped.json` and `lib/generated/globals.lifecycle.json`, and `--check` checks both, matching `claudine/justfile` and the generator test's write assertions. |
| R4-F3.4 | Sweep sibling: Darkmatter generator test label "emitting checks no lower artifact" | fixed | `darkmatter/lib/tests/l1/shipped_artifacts.rs` label now reads "…does not require the compiled-in lower artifact to equal fresh generation"; Darkmatter generator slice 2/2 passed. |
| R4-F4 | Claudine's public Rust documentation links to an inaccessible pool type | fixed | Class: public rustdoc names or links an item that is private or unresolvable from its location. Both named sites and every sibling warning in the three crates' shipped-artifact files are fixed (R4-F4.3–R4-F4.5); those files give zero warnings with and without `--document-private-items`. Doc comments only. |
| R4-F4.1 | Shipped module docs link to private `pool::PooledPayload` | fixed | Module docs of `claudine/lib/src/composition/schema/shipped.rs` now say pooling is a storage encoding, every view serves complete records equal to preparation (linking the public `ClaudinePayload`), and point to `simplified-schema/docs/topics/shipped-artifacts.md` (pooled definitions). `cargo doc --locked --offline -p claudine --no-deps`: warnings 60 → 58, none in shipped files. |
| R4-F4.2 | `ClaudinePayload` docs name `PooledPayload` unqualified | fixed | `ClaudinePayload` docs describe the pool (each complete definition stored once, named by digest, rebuilt before serving) without naming the private wire type; `PooledPayload` now appears only in the private `shipped/pool.rs`. |
| R4-F4.3 | Sweep sibling: `simplified-schema/lib/src/shipped/registry.rs` module docs link the private `envelopes` | fixed | Now links the public `registry()`. |
| R4-F4.4 | Sweep sibling: `simplified-schema/lib/src/shipped/mod.rs` `accept_deferred` links the private `Sections::finish` | fixed | Now links the public `Sections::take` and states that an untaken member refuses the artifact. `cargo doc -p simplified-schema --no-deps` warnings 32 → 30, none in `shipped/`. |
| R4-F4.5 | Sweep sibling: `darkmatter/lib/src/markdown/schemas/shipped.rs` links crate-private `embedded::{SHIPPED, KIND_DEFINITIONS, SHIPPED_SOURCES}` at seven sites | fixed | Links now point to the public `super::shipped_sources()` or name the item in prose. `cargo doc -p darkmatter --no-deps` warnings 184 → 177, none in `shipped.rs`. Remaining warnings in the three crates are in unrelated modules outside the shipped-artifact code. |

### Outcome

**Complete** in about 38 minutes.

- Parent findings: 4 total = 4 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
- Open findings: none.
- Final verification, run after all changes, with no subagent running:
        - `just test` in `claudine/`: 16,148 passed, 16 skipped, none at or above 5 s
        - `just test` in `darkmatter/`: 19,082 passed, 10 skipped, none at or above 5 s
        - `just test` in `simplified-schema/`: 2,729 passed (L1 with features) and 2,301 passed (minimal features), none at or above 5 s
        - `just lint` in `simplified-schema/`, `darkmatter/`, and `claudine/`: exit 0 each
        - `cargo doc --locked --offline -p {claudine,simplified-schema,darkmatter} --no-deps`: no warning in the shipped-artifact files
- No cross-OS check was run. The changes are test assertions, comments, and documentation, with no path or OS-specific code.
