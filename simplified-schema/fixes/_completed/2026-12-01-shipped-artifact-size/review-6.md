---
$schema: "feature-review.yaml"
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: "codex/gpt-6.1-sol"
recurrence: false
created: "2026-12-01T19:10:59+00:00"
spec: "2026-12-01-shipped-artifact-size/spec.md"
implemented: false
description: "A **fix** review of `2026-12-01-shipped-artifact-size/spec.md`"
fix: "2026-12-01-shipped-artifact-size/review-6.md"
previous: "2026-12-01-shipped-artifact-size/review-5.md"
---

# Shipped artifact size review, iteration 6

**The fix is production ready.** The previous finding is verified fixed at all six required instances. This review found no new defects, incomplete repairs, or missing verification required by the specification. Both size caps are met, all three freshness tests passed, and root regeneration left every artifact current.

## Previous Finding Verification

The finding in review 5 was **R5-F1 — Root regeneration references misstate what gets replaced and when**. Its repair ledger lists the six instances below. Each was checked against the current implementation, rather than accepted from the ledger's disposition.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R5-F1 — Root regeneration references misstate what gets replaced and when** | R5-F1.1–R5-F1.6 | **verified fixed** | All six checks below passed. The coordinator collects four outputs, stages them after validation, and replaces changed files individually. The documentation now describes that contract. | None. |
| R5-F1.1 — Shared guide's output list and publication guarantee | Introduction, command diagram, and publication step | **verified fixed** | The [shared guide](simplified-schema/docs/topics/shipped-artifacts.md#what-the-root-command-does) names the three schema artifacts and Claudine's separate lifecycle file. Step 4 explains both validation before replacement and the possibility of partial publication after a filesystem failure. This matches [the coordinator](scripts/shipped_schemas.py). | None. |
| R5-F1.2 — Coordinator test references count the outputs correctly | Module comment, fixture documentation, and failed-generation test name | **verified fixed** | The [test module](tools/test-toolkit/tests/shipped_schemas_coordinator_contracts.rs) describes four outputs and scopes the unchanged-files guarantee to failed generation or validation. The renamed `a_failed_generation_leaves_all_four_files_in_place` ran and passed. All six coordinator tests passed, including successful replacement and repeat-run behavior. | None. |
| R5-F1.3 — Root recipe's failure guarantee | `shipped-schemas` recipe description | **verified fixed** | The [root recipe](justfile) limits its guarantee to generation or validation failure, then explicitly says publication replaces each changed file in turn. Running that recipe exited 0 with `every shipped artifact is current`. | None. |
| R5-F1.4 — Python description's publication guarantee | Module title and publication paragraph | **verified fixed** | The [Python module description](scripts/shipped_schemas.py) names all four outputs and explains that a filesystem failure during individual replacements can leave earlier files replaced. Its description matches `replace_all` and the generation checks that precede it. | None. |
| R5-F1.5 — Repository skill's regeneration summary | Shipped-artifact instructions | **verified fixed** | The [Simplified Schema skill](.claude/skills/simplified-schema/shipped-and-identities.md) names Claudine's lifecycle file and promises validation before any replacement. It no longer describes multi-file publication as “all or nothing.” | None. |
| R5-F1.6 — Sibling package instructions | Claudine guide; Darkmatter and Simplified Schema package recipes | **verified fixed** | The [Claudine guide](claudine/docs/topics/schemas.md#how-the-built-in-copy-is-prepared) names both package-local outputs and scopes its guarantee to candidate checks. [Darkmatter's recipe](darkmatter/justfile) and [Simplified Schema's recipe](simplified-schema/justfile) each describe their single schema artifact. Their generator tests passed in the focused runs. | None. |

Reviews 1–4 left no still-open finding after the verification in review 5. The current code inspection and L1 runs also confirmed their repairs: **R1-F1** (runtime fallback coverage), **R1-F2**, **R2-F1**, **R3-F1**, **R3-F2**, and **R4-F3** (generation and loading descriptions), **R4-F1** (order-sensitive comparisons), **R4-F2** (duplicate keys inside pool entries), and **R4-F4** (public Rust documentation references). None is partially fixed or regressed, and no newly found sibling remains. There are no author rulings awaiting implementation in these reviews.

## Unblocked Findings

None.

## Blocked Findings

None.

## Recurrence

No recurring finding. The reference drift reported in review 5 is repaired at every listed site.

## Verification

| Specification requirement | Verification level and evidence |
| --- | --- |
| Artifact sizes and versions | Direct byte measurements: Claudine **2,418,904 bytes**, below **2,500,000**; Darkmatter **1,212,723 bytes**, below **1,250,000**; Simplified Schema **7,003 bytes**. All headers use wire version 2. Preparation revisions are Claudine 8, Darkmatter 6, and Simplified Schema 6. |
| Freshness and validation before publication | **L1:** all three `shipped_artifact_is_fresh` tests passed. The real root `just shipped-schemas` exited 0 and reported every artifact current. The six coordinator command-line tests passed, including refusal without publication for schema and lifecycle candidates. Claudine's generator tests also exercise emit, check, and write with refused pooled data. |
| Exact prepared values and ordering | **L1:** Claudine's [prepared-versus-served comparison](claudine/lib/tests/l1/shipped_artifacts.rs#L220) compares compact encodings for lowered schemas, typed tables, object shapes, union arms, kinds, and globals. Separate assertions check generated-key lookup, allocation order, recursive references, default provenance, and validator digests. The reordered-shape test and same-identity/different-body fixture passed. |
| Exact-byte pooling and stable references | **L1:** all eight [pool unit tests](claudine/lib/src/composition/schema/shipped.rs#L737) passed. They exercise exact reuse, different member orders, different bodies, first-use order, unrelated insertions, collision refusal, raw-byte fingerprints, and restoration in place. Code inspection confirms that only complete typed and lowered definitions enter the two Claudine-owned pools. |
| Compact atom defaults | **L1:** [compact-atom tests](simplified-schema/lib/tests/l1/shipped_artifacts.rs#L652) passed for omission and restoration of the four defaults, explicit non-default values, empty descriptions, required type expressions, and unknown-field refusal. Other required nullable fields retain their presence checks. |
| Deferred reads, refusal isolation, and text fallback | **L1:** the [Claudine consumer tests](claudine/lib/tests/l1/shipped_artifacts.rs#L1154) passed with work counters enabled. They read each normal consumer before forcing the full artifact and verify output parity, per-view preparation, and cached refusals for missing references, mismatched keys, malformed pools, nested duplicate keys, and version 1. The accepted control performs no runtime preparation. Shared dependent-section tests and Darkmatter's version 1 fallback test passed too. |
| Unchanged external formats and freshness scheduling | The diff against `9a7718c9f` is empty for `claudine/registration/` and `claudine/lib/generated/globals.lifecycle.json`. The new pool module is owned by Claudine, whose source changes already select its L1 suite. Both higher owners retain the shared preparation files in their freshness-test inputs and manifest declarations. |
| First registered read does not slow down | The [implementation log](./implementation-log.md#release-timing) records the required matched Linux release measurements: **67.5 ms before**, **44.9 ms after**. The timing starts after header acceptance; the new sample includes both pool reads, fingerprint checks, and reconstruction. This review inspected the reader's boundary and uses that recorded before/after evidence; it did not repeat the historical measurement. |
| Documentation and repository skills | Inspected the shared guide, Claudine guide, README, three owners' shipped-artifact documentation, and repository skill passages against the current generation and loading paths. They describe version 2, compact defaults, achieved sizes, and the pool dependency/refusal rules. |

The contract concerns prepared data and file generation. L1 reaches the applicable library and command-line boundaries; the specification contains no terminal rendering or native keyboard behavior requiring L2 or L3. Cross-OS freshness evidence remains with the repository's normal CI coverage, as the spec requires.

### Input robustness

Invalid JSON, duplicate keys, invalid field shapes, and unresolved references produce located refusals. Generation checks refuse candidates before publication. At runtime, a refused pool withholds its dependent views while independent views continue to serve. The current L1 runs exercise both the eager and deferred JSON loaders, including duplicate keys nested inside pool pairs, invalid syntax, and trailing content. The pool-map, pair, and reference tests cover the shared validators through the public registry; no new loader or configuration field was introduced by the latest repair.

The defined exceptions remain local: omitted atom flags and lists restore defaults; omitted or null atom descriptions restore no description, while an empty string survives. Empty typed reference lists restore empty tables. Absent root `$defs` stays absent, and an empty reference list restores an empty object without reading a pool. Explicit null trigger payloads represent matcher-only records, but omitted payload, shape, and union-arm fields remain errors. The code-smell sweep found no newly introduced permissive parse fallback in the pooled reader.

### Commands run

All commands ran on Linux in this worktree, sequentially by package:

| Command | Result |
| --- | --- |
| Claudine: `just test-slice 'test(/^shipped_artifacts::/) \| test(/^composition::schema::shipped::/)'` | **100 passed**, including 92 artifact tests and 8 pool unit tests; slowest 2.891 s. |
| Simplified Schema: `BISCUIT_TEST_NARROW='test(/^shipped_artifacts::/) \| test(/^shipped_sections::/) \| test(/^simplified::definitions::tests::/)' just test` | **150 focused tests passed**, followed by **2,301 passed** without default features. No test reached 5 s. |
| Darkmatter: `just test-slice 'test(/^shipped_artifacts::/)' --status-level fail --final-status-level slow` | **50 passed**; total test execution 0.792 s. |
| Root: `BISCUIT_TEST_NARROW='binary(=shipped_schemas_coordinator_contracts)' just test test-toolkit` | **6 passed**; slowest 0.273 s. |
| Root: `just shipped-schemas` | Exit 0; `every shipped artifact is current`. |

The artifact tests are included by declared L1 targets, and the relevant CI feature declarations enable work counters. No test run here, or passing run recorded for this implementation, identifies an outstanding slow test. This review changes only review records; production code and generated artifacts were not edited. No verified-false behavior statement requiring correction was found in the implementation log.
