---
$schema: "feature-review.yaml"
ready: false
findings:
  - id: R1-F1
    priority: high
    description: The specified corruption cases lack runtime fallback coverage
    result: fixed
  - id: R1-F2
    priority: low
    description: The shipped-artifact reference gives incorrect examples and loading rules
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.2-sol"
recurrence: false
created: "2026-12-01T16:12:29+00:00"
spec: "2026-12-01-shipped-artifact-size/spec.md"
implemented: true
description: "A **fix** review of `2026-12-01-shipped-artifact-size/spec.md`"
fix: "2026-12-01-shipped-artifact-size/review-1.md"
implemented-by: claude/opus
repaired-on: "2026-12-01T16:23:39+00:00"
next: "2026-12-01-shipped-artifact-size/review-2.md"
---

# Shipped artifact size review

**Production readiness is blocked by two findings.** Both artifacts meet their size caps, all three freshness tests passed on Linux, and direct checks confirmed the requested fallback behavior. The committed tests need to protect that behavior for the specified corruptions, and the reference needs several factual corrections. Both repairs can proceed without an author ruling.

## Findings

### R1-F1 (high) — The specified corruption cases lack runtime fallback coverage

**Authority — specification, Verification.** “Exercise missing references, a mismatched pool key, malformed pool JSON, and a version 1 artifact. Use the existing `work-counters` feature and normal consumer entry points to prove that refused data falls back to preparation from text and unaffected sections still serve.” [Specification](./spec.md#verification)

**Defect class.** Checking the reason an artifact was refused leaves the consumer’s fallback and the unaffected views unverified for that same input.

The current matrix invokes Claudine’s `Registry::check_all`, the checker that forces every section. It verifies the diagnostic for the listed reference and typed-pool corruptions. Separate runtime tests use a null typed pair and a lowered body with the wrong type. The version 1 runtime case checks fallback output without asserting the preparation counters. Those tests can pass even if a change breaks first-read fallback for one of the specified inputs. [Refusal test helper](claudine/lib/tests/l1/shipped_artifacts.rs#L870), [Runtime isolation tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1029)

I edited one field or broke one pool’s JSON in a copy of the checked-in artifact for each row. A fresh process per row loaded the edited copy, read the registered trigger profile, kinds, and globals through the public APIs, and checked the reason and pointer after the views ran. In the table, **serves** means the view did zero preparation work. **Falls back** means the relevant counters showed preparation and the resulting schemas or catalog matched the unedited control.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Registered trigger’s typed table | Replace one typed reference with an unused digest | `UnusableRecord` at `/payload/registered/0/payload/definitions/0`. Triggers fell back. Kinds and globals served. Committed test checks the diagnostic only. | Keep the located refusal and assert those three runtime outcomes in L1. |
| R1-F1.2 | Registered trigger’s lowered schema | Replace one root `$defs` reference with the same unused digest | `UnusableRecord` at `/payload/registered/0/payload/json_schema/$defs/0`. Triggers fell back. Kinds and globals served. Committed test checks the diagnostic only. | Keep the located refusal and assert those three runtime outcomes in L1. |
| R1-F1.3 | YAML kind’s lowered schema | Replace one root `$defs` reference with the same unused digest | `UnusableRecord` at `/payload/kind_definitions/0/json_schema/$defs/0`. Kinds fell back. Triggers and globals served. Committed test checks the diagnostic only. | Keep the located refusal and assert those three runtime outcomes in L1. |
| R1-F1.4 | Typed definition pool and its readers | Edit a pair without changing its key | `UnusableRecord` at the edited pool entry. Triggers fell back. Kinds and globals served. Committed checks exercise the refusal and generator, while the runtime test uses a null pair. | Assert the edited pair’s refusal and those three runtime outcomes together in L1. |
| R1-F1.5 | Lowered JSON Schema pool and its readers | Edit a pair without changing its key | `UnusableRecord` at the edited pool entry. Triggers and kinds fell back. Globals served. The committed runtime test uses a lowered body of the wrong type. | Assert the edited pair’s refusal and those three runtime outcomes together in L1. |
| R1-F1.6 | Typed definition pool and its readers | Insert an invalid comma inside the pool object | `MalformedArtifact` at `/payload/typed_definitions`. Triggers fell back. Kinds and globals served. Committed test checks the diagnostic only. | Assert the syntax refusal and those three runtime outcomes together in L1. |
| R1-F1.7 | Lowered JSON Schema pool and its readers | Insert the same invalid comma inside the pool object | `MalformedArtifact` at `/payload/json_schema_definitions`. Triggers and kinds fell back. Globals served. The committed runtime test uses valid JSON with a wrong body type. | Assert the syntax refusal and those three runtime outcomes together in L1. |
| R1-F1.8 | Claudine’s artifact loader and all three views | Change only the wire version to 1 | `UnsupportedWireVersion` at `/header/wire_version`. All three views fell back. The committed runtime test checks refusal and output parity. | Keep the runtime case and add the work-counter assertions. |
| R1-F1.9 | All three Claudine consumers | Unedited checked-in artifact | Clean. Triggers, kinds, and globals served with zero preparation in the probe and in the committed cold-lookup test. | All three views serve with zero preparation. |
| R1-F1.10 | Views with no pool references | Remove references, then provide invalid pools | Clean. The committed test reads the views first and observes zero pool refusals and zero preparation. The generator’s full check still refuses the invalid pool. | Runtime views serve. The full check rejects the invalid pool. |

The normal compiled trigger profile uses the same profile loader exercised above. The sequence grammar catalogs also use the registered-payload lookup and explicitly prepare from text when it returns no payload. Formal-sequence kind selection reads the same kind view tested above. The pool reader itself has no dependency on another section. Simplified Schema and Darkmatter already exercise the version 1 refusal through their own normal admission and validation paths. [Claudine profile loader](claudine/lib/src/composition/schema/bundle.rs#L152), [Sequence grammar catalog](claudine/lib/src/composition/sequence/removed.rs#L102), [Formal-sequence kind](claudine/lib/src/composition/schema/shipped.rs#L560), [Simplified Schema version 1 test](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L267), [Darkmatter version 1 test](darkmatter/lib/tests/l1/shipped_artifacts.rs#L335)

Extend the existing refusal cases and share their fixture edits with the runtime assertions. Read the affected and unaffected views before invoking `check_all`, then assert the reason, pointer, output parity, and preparation counters. Reuse the existing helper and keep each case in its own L1 process so cached fallback work stays observable. The probe found the expected runtime behavior, so the repair is in the tests.

### R1-F2 (low) — The shipped-artifact reference gives incorrect examples and loading rules

**Authority — specification, Proposed fix and Documentation.** The guide is to describe the compact fields and the deferred pool behavior. The spec keeps typed definitions in the registered trigger payloads, gives kinds the lowered JSON Schema pool, and reads a pool on first access to a record that references it. [Compact fields](./spec.md#omit-four-default-fields-on-the-wire), [Deferred loading](./spec.md#when-a-section-is-read), [Documentation](./spec.md#documentation)

- The compact atom example says an authored `->` with no text becomes an empty description. The public Simplified Schema parser accepts the two other examples and rejects `count: 'number -> '` with “`->` must be followed by a description.” Keep the wire example as `"description":""` and explain that it preserves an explicitly stored empty string. [Guide](simplified-schema/docs/topics/shipped-artifacts.md#L236), [Simplified Schema description parser](simplified-schema/lib/src/simplified/grammar.rs#L1817)
- The pooling introduction says every old trigger and kind carried the same 96 definitions in both forms. The version 1 artifact shows two trigger records with 90 and four with 96. Kinds carry 96 lowered definitions each and have no typed table. Describe the pools as sharing definitions across records, with each record selecting the entries it needs. [Guide](simplified-schema/docs/topics/shipped-artifacts.md#L260), [Claudine pool writer](claudine/lib/src/composition/schema/shipped/pool.rs#L211)
- The cross-owner diagram puts pool decoding before decoding the referring section. The shared reader decodes the referring section first, then the owner follows its references during validation. The guide also says version 1 is refused before anything else is read, although layout and header syntax are checked before the version check. Clarify those two sequences and qualify the Claudine test module’s blanket refusal comment to distinguish a refused header from a refused section. [Guide diagram](simplified-schema/docs/topics/shipped-artifacts.md#L427), [Guide version check](simplified-schema/docs/topics/shipped-artifacts.md#L219), [Simplified Schema deferred loader](simplified-schema/lib/src/shipped/mod.rs#L604), [Section read and validation](simplified-schema/lib/src/shipped/mod.rs#L719), [Claudine test module](claudine/lib/tests/l1/shipped_artifacts.rs#L5)
- The Rust documentation for Claudine’s `generate` function says generation consults no process registry. The namespace and kind preparation paths consult the lower registries. A fresh-process run counted three artifact decodes and acceptances, one for each compiled-in lower artifact and one for the new candidate. Clarify that generation skips Claudine’s checked-in artifact and checks the new candidate against the freshly generated dependency fingerprints. [Claudine generator](claudine/lib/src/composition/schema/shipped.rs#L677), [Claudine preparation](claudine/lib/src/composition/schema/shipped.rs#L568), [Generation counter test](claudine/lib/tests/l1/shipped_artifacts.rs#L592)

## Verification

| Requirement | Evidence |
| --- | --- |
| Regenerated bytes and size caps | Measured the checked-in artifacts. Claudine is **2,418,904 bytes**, below **2,500,000**. Darkmatter is **1,212,723 bytes**, below **1,250,000**. Simplified Schema is **7,003 bytes**. The headers are version 2 with preparation revisions 8, 6, and 6, respectively. |
| Freshness, generation, and unchanged formats | The three L1 freshness tests regenerated and compared the checked-in bytes. Claudine’s L1 generator tests verified refusal without publication in emit, check, and write modes. The diff from before this fix shows the published registration files and lifecycle artifact are byte-identical. A CI plan for the new pool module alone schedules Claudine’s full L1 suite with `work-counters`. |
| Prepared versus served | Claudine’s L1 tests compared the shipped trigger and kind views with uncached preparation, including order, recursion, root union arms, default provenance, and validator digests. Additional L1 cases distinguish equal content in different member orders and the same identity with different definition bodies. |
| Compact defaults and input robustness | The L1 field and document matrices exercise refusal diagnostics, default restoration, and valid controls at the public results described below. |
| Cold lookup and fallback | L1 work counters showed zero preparation on accepted Claudine lookups. The public-API probe confirmed the isolated fallback outcomes in R1-F1. Neither terminal rendering nor native input is part of this contract, so L1 is the applicable test level. |
| Release first read | The implementation log records **67.5 ms** before and **44.9 ms** after on the same Linux release profile, with the header accepted and pool decoding, fingerprinting, and reconstruction included in the second sample. I reviewed the measurement boundary and used the logged timing. |

On Linux, the focused Claudine run passed **85** tests and the Darkmatter run passed **50**. Simplified Schema passed **150** focused tests with work counters and **2,301** tests without default features. The Simplified Schema area’s `test-slice` recipe could not reuse its build, so I used the area’s `just test` with its narrow filter. No test in these runs reached five seconds. The repository’s normal CI supplies the remaining operating-system freshness evidence.

### Input robustness

Invalid input produces a located refusal. The rejected data cannot be served or published. The committed L1 tests use the shared eager and deferred JSON loaders for document shape and edit raw pool text for syntax and duplicate-key cases. The public-result tests exercise required pool sections, map and pair shapes, missing and wrong-type entries, and typed and lowered reference lists. They establish the refusal reason and pointer. R1-F1 covers the remaining runtime assertions. [Shared artifact matrix](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L238), [Deferred loader matrix](simplified-schema/lib/tests/l1/shipped_sections.rs#L202), [Claudine refusal matrix](claudine/lib/tests/l1/shipped_artifacts.rs#L890)

- Omitted atom flags and constraint lists restore their defaults. Explicit empty lists are accepted. An omitted or null description restores no description. An explicit empty string survives. The type is required. [Compact atom tests](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L652)
- An empty typed reference list restores an empty table. An absent root `$defs` stays absent and an explicit empty list restores an empty object. Empty pool maps are accepted when no records reference them. [Claudine no-reference control](claudine/lib/tests/l1/shipped_artifacts.rs#L482)
- Explicitly null trigger payloads are accepted for matcher-only records. The optional catalog description, trigger payload, shape, and union arms retain their presence checks. A prepared trigger must carry exactly one of an object shape and root-union arms. [Required nullable field cases](claudine/lib/tests/l1/shipped_artifacts.rs#L795), [Trigger shape validation](claudine/lib/src/composition/schema/shipped.rs#L413)

## Implementation decisions (informational)

Two independent reviewers read the implementation log and specification before this comparison. These choices can be kept within the existing spec.

- Regenerating in Phase 1 after the format bump kept all three intermediate artifacts usable. Regenerating again in Phase 2 after the Claudine revision bump verified the actual pooled artifact and moved two served-versus-prepared test updates forward. The final regeneration confirmed the resulting bytes. [Implementation log](./implementation-log.md#L30)
- The seven narrow error-transport guard exceptions retain the existing generation-message and located-refusal contracts. Changing the shared error contracts would expand the fix across all three owners. Moving pool reading and writing into one private module satisfied the source-file size guard and kept existing module links and tests. Six exceptions moved with the code. [Implementation log](./implementation-log.md#L58)
- The implementer handled shared-file work in sequence. The refusal tests reuse the checked-in artifact, hash edited pairs when a test needs to reach shape validation, and edit raw JSON when a parser must see a syntax error or duplicate key. The test expectations were adjusted to the pointers actually returned. The full matrix, isolated fallback checks, and docs were staged across phases. [Implementation log](./implementation-log.md#L400)
- The implementer used one matching release sample per version, removed the temporary probe, and kept the earlier Apple timing labeled as version 1. The release result met the spec’s timing goal, so the conditional profiling work was unnecessary. Normal CI supplies cross-platform proof. Caller skills have no artifact layout to republish. [Implementation log](./implementation-log.md#L484)
- The author’s existing decision caps Claudine at 2.5 MB and limits pooling to whole definitions. Reducing remaining resolver copies belongs to the named follow-on fix, whose worktree edits the implementer left in place. Dropping lowered schemas and splitting the registered section are outside the agreed scope. [Specification](./spec.md#decisions)
- The review corrected the implementation log’s direct-dependent count in place. Both `claudine-cli` and `claudine-contract` are direct dependents and participate in the area’s `just test` recipe. [Dated log correction](./implementation-log.md#L598)

## Repair

> **started at:** 2026-12-01T16:23:39+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | The specified corruption cases lack runtime fallback coverage. Defect class: a refusal test asserts only the refusal diagnostic, leaving the consumer's first-read fallback and the unaffected views unverified for the same input | fixed | Every child below is verified. `assert_pool_isolated` became `assert_views(case, FallsBack { triggers, kinds, globals }, reason)` in `claudine/lib/tests/l1/shipped_artifacts.rs`. It reads the control before any counter snapshot. Then it reads triggers through `bundle::profile_of_with(.. registered_payload ..)`, kinds, and globals, each under its own snapshot, and asserts output parity and preparation counters. It reads every view a second time and checks every `ArtifactFallback*` counter. It calls `check_all` for the reason and pointer only after that. The refusal rows and runtime rows share named fixture edits. Sibling sweep: each of the spec's four categories now has a runtime row for each pool and each view that reads it. The refusal-only rows outside those categories (missing pool section, pair shapes, duplicate keys, two references to one identity) assert their diagnostic only, as the spec requires. A mutation check made the control expect globals to fall back and the typed-syntax row expect kinds to fall back; both failed on counter assertions, and the file was restored |
| R1-F1.1 | Typed reference to an unused digest: located `UnusableRecord`; triggers fall back, kinds and globals serve, asserted in L1 | fixed | `a_typed_reference_to_no_entry_falls_back_for_triggers_alone`. The shared fixture appends the reference, so the pointer is the last list index rather than `/definitions/0`. The behavior matches the review |
| R1-F1.2 | Root `$defs` reference of a trigger to an unused digest: located `UnusableRecord`; triggers fall back, kinds and globals serve | fixed | `a_root_reference_to_no_entry_falls_back_for_triggers_alone`, with an appended reference as in R1-F1.1 |
| R1-F1.3 | Kind root `$defs` reference to an unused digest: located `UnusableRecord`; kinds fall back, triggers and globals serve | fixed | `a_kind_reference_to_no_entry_falls_back_for_kinds_alone`: `UnusableRecord` at `/payload/kind_definitions/0/json_schema/$defs/N`; kinds `ShippedRuntimePreparation` = 1; trigger merge and compile checks = 0; globals preparation = 0 |
| R1-F1.4 | Typed pair edited without rekeying: `UnusableRecord` at the entry; triggers fall back, kinds and globals serve | fixed | `a_typed_entry_under_another_digest_falls_back_for_triggers_alone`. It shares its fixture with the refusal row `an_entry_under_another_digest` |
| R1-F1.5 | Lowered pair edited without rekeying: `UnusableRecord` at the entry; triggers and kinds fall back, globals serve | fixed | `a_json_entry_under_another_digest_falls_back_for_triggers_and_kinds`, plus the new refusal row `a_json_entry_under_another_digest` (the lowered sibling had no mismatched-key row before) |
| R1-F1.6 | Invalid comma in typed pool: `MalformedArtifact` at the pool; triggers fall back, kinds and globals serve | fixed | `a_typed_pool_that_is_not_json_falls_back_for_triggers_alone`, sharing `pool_that_is_not_json` with the refusal row `a_pool_that_is_not_json` |
| R1-F1.7 | Invalid comma in lowered pool: `MalformedArtifact` at the pool; triggers and kinds fall back, globals serve | fixed | `a_json_pool_that_is_not_json_falls_back_for_triggers_and_kinds`, plus the new located refusal row `a_json_pool_that_is_not_json` |
| R1-F1.8 | Version 1 artifact: `UnsupportedWireVersion`; all three views fall back with work-counter assertions | fixed | `a_version_1_artifact_falls_back_for_every_view` now goes through `assert_views(.., EVERY_VIEW, ..)`: every view prepares, `ArtifactFallbackWireVersion` = 1, and the pointer is `/header/wire_version`. It dropped `assert_falls_back`, which prepared the cached fallbacks before counting |
| R1-F1.9 | Unedited artifact control: all three views serve with zero preparation | already fixed | `cold_accepted_lookups_prepare_nothing` already asserted zero preparation on the process registry. The new `the_accepted_artifact_serves_every_view` runs the same helper over a re-encoded control: zero preparation in every view, every fallback counter 0, and `check_all` = `Ok` |
| R1-F1.10 | Views with no pool references over invalid pools: views serve, full check refuses | clean | `views_naming_no_pool_entry_serve_without_reading_a_pool` reads the registered and kind views before `check_all`, asserts zero `ShippedRuntimePreparation` and `ArtifactFallbackMalformed`, then asserts the refusal at `/payload/typed_definitions` |
| R1-F2 | The shipped-artifact reference gives incorrect examples and loading rules. Defect class: reference prose asserts an artifact fact or a loading or generation sequence that the code or data does not bear out | fixed | All four children are fixed and two sibling sites corrected. Sweep checked: `claudine/docs/topics/schemas.md`, `simplified-schema/README.md`, the `simplified-schema`, `darkmatter`, and `claudine` repo skills, the Claudine and Darkmatter `docs/use-skills`, the doc comments in `shipped/pool.rs`, `shipped.rs` `Prepared`, `simplified-schema/lib/src/shipped/{mod,registry}.rs`, and Darkmatter's `shipped.rs`. None of them repeats the wrong claims (clean). No caller skill changed, so `publish-skills` was not needed |
| R1-F2.1 | Compact atom example claims `->` with no text yields an empty description | fixed | `simplified-schema/docs/topics/shipped-artifacts.md` keeps `"description":""` and says an explicitly stored empty string is preserved, distinct from no description, and cannot be written in the type-string grammar (`grammar.rs` refuses `'number -> '`) |
| R1-F2.2 | Pooling introduction claims every trigger and kind carried the same 96 definitions in both forms | fixed | Rewritten: each record carried its own copy of every definition it used. A registered payload had both forms; a kind had only lowered `$defs`. The pools share definitions across records, and each record selects entries by digest. Checked against `git show 9a7718c9f:claudine/lib/generated/shipped.json`: two triggers had 90 definitions and four had 96; each of the four kinds had 96 lowered definitions and no typed table. The counts are left out of the doc |
| R1-F2.3 | Cross-owner diagram and version-check order; Claudine test module's blanket refusal comment | fixed | The diagram now decodes the section first, and its records' references then read the pools they name. A new paragraph follows it (`Section::get_with_dependencies`, `mod.rs:719`; `restore_definitions`/`restore_json_schema` in `pool.rs`). The header table row and the version paragraph now say layout, JSON, and header decoding precede `check_header`, where `wire_version` is compared first. The test module's comment now separates a load-time refusal (every view falls back) from a section or pool refusal (only dependent views fall back) |
| R1-F2.4 | Claudine `generate` docs claim generation consults no process registry | fixed | The `generate` docs in `claudine/lib/src/composition/schema/shipped.rs` now say that namespace and kind preparation read the Simplified Schema and Darkmatter registries (bundle scope has no uncached mode), that Claudine's own artifact is never read, and that the candidate is checked against the fresh lower fingerprints. The test `generation_consults_no_artifact_but_the_lower_registries_for_namespaces_and_kinds` bears this out |
| R1-F2.5 | Sibling: the guide's "How to regenerate" and "Fresh generation" sections said generation reads no checked-in artifact | fixed | Both sections now give the same Claudine namespace-and-kind exception as R1-F2.4 |
| R1-F2.6 | Sibling: Darkmatter's `generate` docs say it consults no checked-in artifact or process registry | clean | By contract, `prepare_payload` runs every table, catalog, inline baseline, and kind under `PreparationMode::Uncached(fresh)` (`darkmatter/lib/src/markdown/schemas/shipped.rs:567`), so the claim holds |

### Outcome

**Complete.** Elapsed: about 31 minutes (16:23:39 to 16:54:52 UTC).

Parent findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. No finding or child row is open.

Final verification on Linux:

- `claudine`: `just test` passed 16,143 of 16,143, with none at or above 5 s. An earlier attempt was stopped at the tool's 10-minute background limit and then rerun in full. `just lint` passed. `just check-tier-coverage claudine` reports 0 stranded tests.
- `simplified-schema`: `just test` passed 2,729 tests (none at or above 5 s) and 2,301 without default features. `just lint` passed.
- No cross-OS check was run: the changes are in-memory L1 test edits and documentation, with no path or OS-specific code.
