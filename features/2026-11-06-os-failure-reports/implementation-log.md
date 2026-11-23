---
spec: "/Volumes/coding/rusty-biscuit/features/2026-11-06-os-failure-reports/spec.md"
plan: "/Volumes/coding/rusty-biscuit/features/2026-11-06-os-failure-reports/plan.md"
implemented_by: "claude/opus"
started_phase: "1"
---

# Implementation Log for 2026-11-06-os-failure-reports (4 phases)

## Phase 1

### Prerequisites at phase start

- The prerequisite producers named by plan Rule 1 now exist on this branch:
  `ci.yml`'s advisory `post-merge-record` job, `scripts/ci/post_merge_report.py`
  (writer and strict reader of `ci_post_merge_record` v1), the `ci_admission`
  and `ci_artifact_binding` contracts in `evidence-client/lib/src/run_records.rs`,
  and frozen fixtures under `scripts/ci/fixtures/run-records/`. Phase 1 builds
  on them directly rather than on synthetic stand-ins.
- Unavailable live capabilities (checked only at deployment, per Rule 13): the
  R2 authority (`scripts/ci/evidence_client.py authority` reports `notes`
  here), the R2 writer/reader credentials, and a trusted production pin. The
  phase uses the scoped producer/attempt fixtures and the in-memory object
  store, as the plan prescribes.

### Wave 1 — record schemas

- Moved `evidence-client/lib/src/run_records.rs` to `run_records/mod.rs` (contents
  unchanged) and added `run_records/contracts.rs` with the strict documents:
  `PostMergeRecord` (`ci_post_merge_record`, generation 2, reads 1),
  `BuildClassification` (`ci_build_classification` 1), `RunRecordManifest`,
  `RunRecordStart`, `RunRecordReference` (`ci_run_record_manifest`/`_start`/`_ref`
  1), `RunRecordReceipt` (`ci_run_record_receipt` 1) and `IngestionSource`
  (`ci_ingestion_source` 1, `source.json`). All use `Document`/`Fields`
  (`canonical::load_strict` underneath): kind then version, unknown fields
  refused, `null` distinct from absent.
- A version-1 build row has no classification and never proves a build or a
  compile failure (`RecordBuildRow::{proves_build, compile_failure, interrupted}`);
  a v2 row proves a build only with `built`/`compatible-reuse`, an archive
  identity, and a completed `compile` stage.
- Keys added to the crate `Keys` builder (`keys.rs`): `run_member`,
  `run_index_prefix`, `run_index`, `parse_run_index`, `anchor_certification`,
  with `RUN_MEMBERS` and `RUN_INDEX_ENTRIES`. Positive decimal IDs and full
  object IDs only; `parse_run_index` accepts exactly what `run_index` builds.
  The new keys coexist with the existing `rb/runs/<run>/<attempt>/audit/…`.
- Generations registered in `contracts::INTRODUCED`, so `evidence-client
  compatibility` advertises them (Rule 13). The report-proposal format belongs
  to Phase 3 and is not advertised yet.
- Frozen `scripts/ci/fixtures/run-records/post-merge-record-v2.json`, derived
  from the v1 fixture by one edit per build row; the v1 fixture stays frozen.
- In-code builders `run_records/fixtures.rs` behind the existing
  `test-fixtures` feature, shared by the producer, importer and reporter tests.
- Docs: `docs/cicd/schema-versions.md` (summary rows and the attempt-bound
  table) and `.github/ci/schemas/README.md`.
- Tests: `evidence-client/lib/tests/l1/run_record_contracts.rs` (15 tests, all
  passing: both generations round-trip byte for byte, v1 rows prove nothing,
  Linux compile failure attributed to the WSL2 cells it blocked, unknown
  versions refused before any field, duplicate keys/trailing content refused
  once through the strict loader, one edit per shape for every v2 build field,
  plan presence rules, classification invariants, bounded diagnostic text,
  stored-set binding, exact keys, receipt states, ingestion attribution).
  `generations.rs` now asserts the advertised record version equals
  `post_merge_report.py::RECORD_SCHEMA_VERSION`.
