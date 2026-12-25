---
$schema: "feature-review.yaml"
ready: false
findings:
  - id: R5-F1
    priority: low
    description: Root regeneration references misstate what gets replaced and when
    result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.2-sol"
recurrence: true
created: "2026-12-01T18:56:06+00:00"
spec: "2026-12-01-shipped-artifact-size/spec.md"
implemented: true
implemented-by: "claude/sonnet"
repaired-on: "2026-12-01T19:10:14+00:00"
description: "A **fix** review of `2026-12-01-shipped-artifact-size/spec.md`"
fix: "2026-12-01-shipped-artifact-size/review-5.md"
previous: "2026-12-01-shipped-artifact-size/review-4.md"
next: "2026-12-01-shipped-artifact-size/review-6.md"
---

# Shipped artifact size review, iteration 5

**Production readiness is pending one documentation finding.** All four repairs from review 4 are verified. The regenerated files match the checked-in bytes, both size caps are met, and the reader and generator checks passed. The root command reference still gives an incomplete account of what the command replaces and what happens if publication fails.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R4-F1 — The round-trip test misses property reordering in typed trigger shapes** | R4-F1.1–R4-F1.6 | **verified fixed** | **.1–.2** Claudine compares compact bytes for the object shape and union arms. The new test swaps properties in each, observes unchanged structural equality and changed bytes, and passed. **.3–.4** The typed table, generated-key lookup, and lowered trigger schema retain their order checks. **.5** Both the complete kind comparison and the fixture's restored kind `$defs` check compare compact bytes. **.6** Claudine and Darkmatter fallback comparisons now check order in the affected views, and Simplified Schema compares re-encoded definition-table bytes. All affected L1 tests passed. [Claudine parity and ordering tests](claudine/lib/tests/l1/shipped_artifacts.rs#L220), [Claudine fallback tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1154), [Darkmatter fallback tests](darkmatter/lib/tests/l1/shipped_artifacts.rs#L281), [Simplified Schema table test](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L734) | None. |
| **R4-F2 — The pool tests miss a repeated key inside an entry** | R4-F2.1–R4-F2.4 | **verified fixed** | **.1** Raw edits repeat `name` in a typed pair and `type` in a lowered pair. The public Claudine registry tests assert `MalformedArtifact`, the exact nested pointer, and coordinates. The fallback tests confirm that the typed refusal affects triggers and the lowered refusal affects triggers and kinds, while globals still serve. **.2** The repeated digest and generator publication tests passed. **.3–.4** The shared deferred and eager tests passed for nested duplicates in a section and in a lowered payload. [Claudine refusal tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1051), [Claudine fallback tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1291), [Generator safety tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1560), [Deferred reader tests](simplified-schema/lib/tests/l1/shipped_sections.rs#L107), [Eager reader tests](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L257) | None. |
| **R4-F3 — Regeneration references misstate which artifacts the command reads or writes** | R4-F3.1–R4-F3.4 | **verified fixed** | **.1** The Python coordinator now documents the lower registries, Claudine's lifecycle catalog read, and all four output files. **.2, .4** Claudine and Darkmatter's emit assertions now describe compiled-lower freshness. Both generator tests passed. **.3** Claudine's guide names both files in its package-local recipe, matching the write test. The actual package `just shipped-schemas --check` exited 0. [Coordinator description](scripts/shipped_schemas.py#L2), [Claudine generator tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1352), [Darkmatter generator tests](darkmatter/lib/tests/l1/shipped_artifacts.rs#L551), [Claudine guide](claudine/docs/topics/schemas.md#L1574) | None at those claims. R5-F1 covers the root command's publication scope and write guarantee. |
| **R4-F4 — Claudine's public Rust documentation links to an inaccessible pool type** | R4-F4.1–R4-F4.5 | **verified fixed** | **.1–.2** Claudine explains the private pool encoding through the public payload and shared guide. **.3–.4** Simplified Schema's links resolve to the public registry and section accessor. **.5** Darkmatter uses public source links or names the sources in prose. `cargo doc --locked --offline -p claudine -p darkmatter -p simplified-schema --no-deps` produced zero warnings in the shipped-artifact source files with and without `--document-private-items`. [Claudine module](claudine/lib/src/composition/schema/shipped.rs#L15), [Claudine payload](claudine/lib/src/composition/schema/shipped.rs#L113), [Simplified Schema registry](simplified-schema/lib/src/shipped/registry.rs#L1), [Deferred acceptance](simplified-schema/lib/src/shipped/mod.rs#L576), [Darkmatter module](darkmatter/lib/src/markdown/schemas/shipped.rs#L1) | None. |

Reviews 1–3 left no outstanding finding after the subsequent repairs. The current runs also exercised their fallback, compact atom, generation, and dependent-section cases. [Review 4's verification of earlier findings](./review-4.md#previous-finding-verification)

## Unblocked Findings

### R5-F1 (low) — Root regeneration references misstate what gets replaced and when

**Authority — specification, Version and regeneration and Documentation.** The spec says to “validate every candidate before replacing files” and to keep “Claudine's separate lifecycle artifact format out of the version change.” The publication instructions should name the separate file and limit the guarantee to candidate validation. Maintainers use these instructions to decide which changes to expect and what state the tree is in after a failed run. [Specification](./spec.md#version-and-regeneration)

- The shared guide's root-command diagram and publication step show three files. The coordinator includes Claudine's `lib/generated/globals.lifecycle.json` as a fourth output. Its command-line contract test observes that file being replaced and named in the output. A temporary copy with only the lifecycle file stale also replaced that file alone. The coordinator contract test's module comment and failed-generation test name still count three, although the tests check all four. [Shared guide](simplified-schema/docs/topics/shipped-artifacts.md#what-the-root-command-does), [Coordinator output collection](scripts/shipped_schemas.py#L173), [Coordinator contract tests](tools/test-toolkit/tests/shipped_schemas_coordinator_contracts.rs#L1)
- The root recipe says a failure leaves every file as it was. The Python module and Simplified Schema repo skill call the operation “all or nothing.” The coordinator stages all four accepted outputs, then replaces each file in turn. In a temporary copy with the three schema files stale and a directory occupying the lifecycle destination, publication failed on the fourth path. The three earlier files contained the new bytes and the staged lifecycle temporary file was still present. Candidate refusal is covered by a different test, which verifies all four old files and no temporary files. [Root recipe](justfile#L84), [Publication code](scripts/shipped_schemas.py#L140), [Simplified Schema repo skill](.claude/skills/simplified-schema/shipped-and-identities.md#L17), [Lifecycle refusal test](tools/test-toolkit/tests/shipped_schemas_coordinator_contracts.rs#L277)

Describe all four outputs in the shared guide and coordinator test references. Make the root recipe, Python description, and repo skill say that a generation or validation failure leaves all published files intact, and that publication then replaces changed files individually. Claudine's guide already names both of its outputs and scopes the guarantee to validation. The Darkmatter and Simplified Schema package recipes each write their own schema artifact. The repair is a wording change within the spec's validation contract. [Claudine guide](claudine/docs/topics/schemas.md#L1574), [Darkmatter recipe](darkmatter/justfile#L94), [Simplified Schema recipe](simplified-schema/justfile#L78)

## Blocked Findings

None.

## Recurrence

R5-F1 is a newly found sibling of **review-4.md, R4-F3 — Regeneration references misstate which artifacts the command reads or writes**. It repeats the reference drift identified in **review-3.md, R3-F1 — Claudine's generator and lifecycle comments overstate uncached preparation**, **review-2.md, R2-F1 — Artifact references misstate when shipped data is read or refused**, and **review-1.md, R1-F2 — The shipped-artifact reference gives incorrect examples and loading rules**. Review 4 fixed its named package-local claim and added all four outputs to the Python text. That sweep should also have followed the root recipe through its publication diagram, its test references, and the individual writes behind the short “all or nothing” descriptions. [Review 4 finding](./review-4.md#r4-f3-low--regeneration-references-misstate-which-artifacts-the-command-reads-or-writes)

## Verification

| Requirement | Evidence |
| --- | --- |
| Size, versions, and format boundary | Claudine is **2,418,904 bytes** against a **2,500,000-byte** cap. Darkmatter is **1,212,723 bytes** against **1,250,000**. Simplified Schema is **7,003 bytes**. All are wire version 2, with preparation revisions 8, 6, and 6, respectively. The published registration inputs and separate lifecycle artifact have no differences from the version 1 baseline at `9a7718c9f`. |
| Regeneration and freshness | All three L1 `shipped_artifact_is_fresh` tests passed on Linux. The root `just shipped-schemas` printed `every shipped artifact is current`. Claudine's package `--check` and all six root coordinator L1 tests passed. The coordinator tests verify that a refused schema or lifecycle candidate prevents publication. The new pool module belongs to Claudine and is covered by its L1 run. Both higher owners continue to declare the shared cross-package freshness inputs. [Claudine freshness test](claudine/lib/tests/l1/shipped_artifacts.rs#L140), [Coordinator tests](tools/test-toolkit/tests/shipped_schemas_coordinator_contracts.rs#L188), [Source-input rules](docs/cicd/test-inputs.md#another-packages-source-source-inputs) |
| Prepared lookups and compact fields | Claudine's L1 API tests compare both sets of prepared records, including property and definition order, recursive references, root-union arms, default source locations, and validator digests. The round-trip fixture distinguishes a changed definition body from an otherwise equal body in a different order. Pool unit tests verify exact-byte reuse and collision refusal. Simplified Schema's L1 tests cover the four compact defaults and preservation of non-default values. [Claudine round trip](claudine/lib/tests/l1/shipped_artifacts.rs#L220), [Ordering fixture](claudine/lib/tests/l1/shipped_artifacts.rs#L429), [Pool unit tests](claudine/lib/src/composition/schema/shipped.rs#L737), [Compact atom tests](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L652) |
| Deferred loading and fallback | L1 work counters verify zero preparation on cold accepted lookups, one cached refusal per affected section, and the expected views preparing from text after missing references, mismatched digests, malformed pools, and version 1 headers. The independent views still serve. [Claudine consumer tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1149), [Shared dependency tests](simplified-schema/lib/tests/l1/shipped_sections.rs#L153) |
| Cold registered read | The implementation log records **67.5 ms before** and **44.9 ms after** on the same Linux release profile. The historical probe starts its timer after header acceptance. The later sample includes both pool reads, fingerprint verification, and reconstruction. This review used the recorded comparison. [Release timing](./implementation-log.md#release-timing) |

The Linux runs passed 92 Claudine artifact tests, 8 Claudine pool unit tests, 50 Darkmatter artifact tests, 144 Simplified Schema artifact and section tests, 2,301 Simplified Schema tests without default features, and 6 coordinator tests. None reached five seconds. The L1 artifact modules are included by declared targets, with work counters enabled for the relevant normal runs. The feature exercises crate APIs and file generation, so L1 reaches every applicable verification boundary. Normal CI supplies the remaining operating-system freshness evidence.

### Input robustness

The default outcome for invalid data is a located refusal. Candidate refusals occur before publication, and a deferred refusal withholds the affected views while independent views continue to serve. L1 exercises duplicate keys at the document, section, pool-map, and nested pool-entry boundaries, along with invalid syntax and trailing content. The pool and reference rows cover omitted, null, wrong-type, mixed-element, all-wrong-element, and empty forms through the shared validators and their public callers. [Eager reader tests](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L238), [Deferred reader tests](simplified-schema/lib/tests/l1/shipped_sections.rs#L88), [Claudine refusal tests](claudine/lib/tests/l1/shipped_artifacts.rs#L972)

- Omitted atom flags and lists restore their defaults. Omitted and null descriptions restore no description. Explicit empty text survives. The atom type is required and unknown fields are refused.
- An empty typed reference list restores an empty table. An absent root `$defs` stays absent, and an empty reference list restores an empty object in the same position. These shapes do not read a pool. Missing pool sections refuse the artifact even when a view would not read them.
- A trigger's `payload` field is required. Explicit null represents a matcher-only record. A prepared record must carry both nullable fields for shape and union arms, with exactly one holding the prepared value.

## Repair

> **started at:** 2026-12-01T19:10:14+00:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R5-F1 | Root regeneration references misstate what gets replaced and when. Defect class: operational prose that describes a multi-file publication as a fixed file count or as atomic, when the code validates all candidates first and then replaces files individually. | fixed | Swept every reference to the root command: `justfile`, `scripts/shipped_schemas.py`, the shared guide, the repo skill, and the coordinator tests. Claudine's guide and both package recipes were already accurate. Coordinator suite: 6 passed. `python3 scripts/shipped_schemas.py` reports every artifact current, so no generated bytes changed. |
| R5-F1.1 | Shared guide diagram and publication step name all four outputs. | fixed | Intro names `claudine/lib/generated/globals.lifecycle.json`; diagram node and step 4 say changed files, three artifacts and the lifecycle file. |
| R5-F1.2 | Coordinator test module comment, fixture doc, and failed-generation test name count four files. | fixed | Module comment, scratch-tree doc, and test renamed to `a_failed_generation_leaves_all_four_files_in_place`; the old name has no other references. |
| R5-F1.3 | Root recipe says a generation or validation failure leaves files intact, then publication replaces each changed file. | fixed | `justfile` comment rewritten. |
| R5-F1.4 | Python module description makes the same scoped claim. | fixed | Docstring title and publication paragraph rewritten, including that a filesystem failure partway can leave earlier files replaced. |
| R5-F1.5 | Repo skill no longer says "all or nothing". | fixed | `.claude/skills/simplified-schema/shipped-and-identities.md` now names the lifecycle file and the validate-before-replace guarantee. |
| R5-F1.6 | Sibling sites: Claudine guide, Darkmatter and Simplified Schema package recipes. | clean | Claudine guide names both outputs and scopes the guarantee to validation; each package recipe writes only its own artifact (read in review, unchanged). |

### Outcome

**Complete.** 1 parent finding: 1 fixed, 0 already fixed, 0 blocked, 0 unresolved, 0 disputed. No open rows.

Verification:

- `cargo nextest run -E 'binary(shipped_schemas_coordinator_contracts)'` in `tools/test-toolkit`: 6 passed.
- `python3 scripts/shipped_schemas.py`: every shipped artifact is current.
- Changes are documentation, comments, and one test rename; `just test` and `just lint` for the affected areas were not rerun.
