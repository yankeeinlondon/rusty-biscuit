---
spec: /Volumes/coding/rusty-biscuit/features/2026-11-06-any-host-evidence/spec.md
plan: /Volumes/coding/rusty-biscuit/features/2026-11-06-any-host-evidence/plan.md
implemented_by: claude/opus
started_phase: '1'
source_files_during_phase_1:
- .github/ci/schemas/contract.json
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/attachment.rs
- evidence-client/lib/src/contracts/attempt_proof.rs
- evidence-client/lib/src/contracts/cell_record.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/reporting.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/attempt_proofs.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/recording.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- schemas/ci-evidence.yaml
- scripts/ci-plan-tests.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/json.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/completion.py
- scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json
- scripts/ci/publish_gaps.py
- scripts/ci/schema.py
- scripts/ci/test_completion.py
- scripts/ci/test_publish_gaps.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_1:
- .github/ci/schemas/README.md
- docs/cicd/schema-versions.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/promotion.md
- evidence-client/docs/retention.md
- evidence-client/docs/scope.md
- evidence-client/docs/storage.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages:
- evidence-client
- evidence-client-cli
- repo-deps
- test-toolkit
decisions_for_review:
- |-
  The new plan generation is version 9, not 8. The plan and the 2026-11-19 ruling say
  "7 to 8", but this branch's prerequisite had already used 8 for omitted known-failure
  cells, and the planner emits 8 today. 9 is the next free number: 8 and 7 are the
  generations that do not know the reporting and guard facts, and the compatibility
  document advertises resolved-plan 9 as the activation signal. The alternative was to
  fold the new arrays into the not-yet-merged 8. That would change the meaning of plans
  the prerequisite already produces and would leave no older generation to keep writing
  during the compatibility release. Reversing it means renumbering constants, the
  fixture, the docs and the mirror tests from 9 to 8.
- |-
  Supplemental proof bytes bind through the cell record's existing attachments with a new
  reference kind, attempt-proof-member, rather than a separate digest list inside the
  proof. Retention, release pins and availability then cover them with no new code. The
  frozen attachment manifest v1 refuses the kind, so the later inbox v2 work may need to
  lift that. A separate list would need its own retention and pin enumeration.
- |-
  Once a record holds attempt proof, a pass whose proof bytes are unavailable is treated
  as unprovable: proof_blobs and release readiness return unavailable. The alternative
  was to credit the pass on its original report bytes alone and ignore missing proof
  bytes. That is weaker and contradicts the rule that new proof must be retrievable.
- |-
  The checkout proof treats a shared checkout as unable to prove a pass even when every
  before and after check passed, following the plan's rule that matching status checks
  are not isolation. "unchecked" is a separate outcome from "fail". Relaxing this later
  only changes CheckoutProof::admits_pass.
- |-
  Attempt-proof build identity is spelled out as fields (profile, features, flags,
  config_sha256, linker), and platform as os, wsl2, architecture and target, rather than
  a single digest, so the Phase 2 verifier can give a reason per mismatch. The cost is a
  larger record. A digest would make reasons coarser.
- |-
  The plan's reporting requirement rows carry a coverage object (mode, target_kinds,
  features, invocation {check_args, runner_tools}, companions, gap, plus profile,
  test_filter, backends, dependents and companions_only where the gate allows). A
  deferred-only package is marked reporting_only: true in packages[]. Phase 2's planner
  must produce exactly this shape. A different shape would mean changing the Python
  validator, the Rust ReportingFacts reader, the fixture and the README contract.
- |-
  For a v7 or v8 plan, the fresh-output-guard fallback selects the producer of every
  schematic-gen test cell, including reused cells, rather than reporting none. This
  follows the plan's "never prune guard demand from an old plan" rule. It may schedule a
  guard that a v9 plan would not.
- |-
  The pre-push hook's plan reader (ci-push) accepts 8 and 9 but not the historical 7,
  because the hook only reads the plan its own checkout's planner just wrote. A scope
  receipt's plan_schema_version must now equal its carried plan's schema_version (a new
  scope-malformed refusal). The ci-rollup binary reuses ci-push's strict JSON loader
  through #[path], which required gating two date helpers on the local-tools feature.
  The alternative is a feature-free shared loader module.
message_to_agent: |-
  Phase 1 landed the contracts; nothing produces them yet.
  1) The new plan generation is v9 (v8 was already taken on this branch by known-failure
     cells). Read "v8" in the plan as v9, and "v7 unknown" as v7 and v8 unknown. The planner
     still writes 8 (schema.py RESOLVED_PLAN_SCHEMA_VERSION=8, REPORTING_PLAN_SCHEMA_VERSION=9).
     Phase 2's "Project canonical scope" must emit the exact v9 shape that
     scripts/ci/schema.py validates and that .github/ci/schemas/README.md ("Plan
     generations") documents. The reference instance is
     scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json. The Rust typed view is
     evidence_client::qualification Plan::reporting() -> ReportingFacts (plan/reporting.rs).
     The guard helper is affected_scope.fresh_output_guard_demand.
  2) Attempt proof: contracts/attempt_proof.rs. CellRecord::with_attempt_proofs builds
     v2, attempt_proof(id) looks a proof up, and CheckoutProof::admits_pass() is the pass
     predicate. Supplemental bytes are Attachments of kind attempt-proof-member. The writer
     capability seam is storage/append.rs append_record_within(.., generation).
  3) Running scripts/ci/test_affected_scope.py takes about 15 min (525 tests) and must run
     from scripts/ci/. Root `just lint repo-deps` ran far wider than the package; use
     `cargo clippy -p repo-deps --all-targets --all-features -- -D warnings`.
  4) The working tree also holds uncommitted r2-evidence prerequisite work. Do not attribute
     it to this feature.
completed_phase: 1
---

# Implementation Log for 2026-11-06-any-host-evidence (6 phases)

## Phase 1

- Started 2026-11-21. The working tree already held 85 uncommitted files from the
  `2026-11-13-r2-evidence` prerequisite (Phase 5 work on retirement, cutover and
  operator paths). Those are not this phase's changes; their hashes were
  snapshotted before any edit so this phase's file lists name only files it touched.
- The plan was written when `main` emitted resolved plan v7. This branch's prerequisite
  already advanced the plan to v8 (an omitted `known-failure` cell) and emits v8 today.
  The new reporting generation is therefore **v9**: everywhere the plan says "v8" this
  phase implements v9, and everywhere it says "v7 is unknown" applies to v7 and v8.
  Recorded under `decisions_for_review`.
- Wave 1 ran as two parallel subagents: (A) `cell_record` v2 + `attempt_proof` v1 in
  `evidence-client/lib/src/contracts` and its storage/promotion/retention/release
  callers; (B) resolved-plan v9 readers across Python (`schema.py`, `completion.py`,
  `publish_gaps.py`), Rust (`qualification/plan.rs`, `scope.rs`, `ci-rollup.rs`,
  `archive_guard.rs`, `ci-plan.rs`, `ci-push/documents.rs`), fixtures and docs.

### Task: Version attempt proof (Rule 3, the cell-record half of Rule 15)

- `cell_record` now reads generations 1 and 2 (`contracts/cell_record.rs`, `Document::READS_V1`
  with a per-value generation). v2 adds the required `attempt_proofs` map from original
  observation IDs to `attempt_proof` v1 (`contracts/attempt_proof.rs`, new). The proof has
  `binding` (cell, head, tree, original `collection_id` or command `run`, no scope),
  `checkout` (isolation plus before/after checks; `admits_pass()` only for a non-shared,
  all-pass checkout), `execution` (mode, platform, tools, build, `archive` required in
  archive mode and refused in native mode) and `coverage` (tests or command selection,
  backends, companions, references).
- Supplemental bytes bind through the existing attachment machinery with the new
  `ReferenceKind::AttemptProofMember`, so `proof_blobs`, retention and release pins keep
  them alive without new code paths. `AttachmentManifest` v1 refuses that kind.
- Writers still produce v1: `CellRecord::new` is unchanged and frozen v1 records round-trip
  byte for byte. `with_attempt_proofs` yields v2. Merge keeps the higher generation, and
  unequal same-ID proof is an `integrity` failure. `retain`/`with_header` never lower a
  generation. Promotion now uses `with_header`, so proof moves unchanged.
- `storage/append.rs::append_record_within(…, generation)` is the writer-capability seam. A
  v1-limited writer refuses an existing v2 record on the first read and after a lost CAS,
  and leaves it in place.
- The generation table advertises `cell_record: 2` and `attempt_proof: 1` under `introduced`.

### Task: Version plan readers (Rules 4–5, 12, 15)

- New plan generation **v9** (see the version decision above). It carries three required
  arrays: `reporting_environments`, `reporting_requirements` (`{package, area, environment,
  gate, coverage}`) and `fresh_output_guards` (`{producer, native}`). It also adds the
  package flag `reporting_only: true`. All are refused on v7/v8. The planner still writes
  v8 (`RESOLVED_PLAN_SCHEMA_VERSION = 8`; `REPORTING_PLAN_SCHEMA_VERSION = 9`), and the
  compatibility document advertises `resolved-plan: 9`.
- Readers changed together: `schema.py::validate_resolved_plan` (+ regenerated
  `contract.json`), `completion.py`, `publish_gaps.py`, Rust `qualification/plan.rs` (typed
  `ReportingFacts::{Unknown{generation}, Known{…}}` in the new `plan/reporting.rs`),
  `scope.rs` (a v8 receipt is a `scope-schema` miss for a reader that needs reporting
  facts), `ci-rollup.rs`, `archive_guard.rs`, `ci-push/documents.rs`, and `ci-plan.rs`
  (render test only). `affected_scope.py` gained only the pure helper
  `fresh_output_guard_demand`. For v7/v8 it conservatively selects every `schematic-gen`
  archive producer; v9 `[]` schedules nothing. `ci.yml` is not rewired (Phase 4).
- New sanitized fixture `scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json` with a
  deferred-only package, narrowed L1, gap, companion and selected guard. The v8 and v7
  fixtures are unchanged.
- A regression found and fixed during the work: importing the ci-push strict loader into
  `ci-rollup` broke its `--no-default-features` build, because `chrono` comes only with
  `local-tools`. The two date helpers in `ci-push/json.rs` are now `cfg(feature = "local-tools")`.

### Requirement-to-test mapping

- Cell record generations and proof map (matrix row 1): `attempt_proofs::cell_record_v1_frozen_bytes_round_trip_and_new_records_stay_version_1`,
  `…v2_round_trips_for_test_and_command_observations`, `…v2_with_an_empty_map_or_no_entry_carries_no_supplemental_proof`,
  `cell_record_proof_map_matrix`, `a_version_1_record_refuses_any_proof_map`.
- Attempt proof fields (matrix row 2): `attempt_proof_field_shapes` (68 cases), `attempt_proof_command_coverage_shapes`,
  `a_proof_reference_needs_exactly_one_member_attachment`, `a_failed_or_shared_checkout_is_retained_but_cannot_prove_a_pass`.
- Merge/retain/promotion/retention/release: `merge_dedupes_equal_proof_and_refuses_a_conflicting_one`,
  `retain_keeps_the_generation_and_drops_proofs_of_dropped_observations`, `with_header_moves_proof_to_another_scope_unchanged`,
  `promotion_moves_an_attempt_proof_to_main_byte_for_byte`, `a_sweep_compacts_a_version_2_record_and_keeps_its_proof_and_member_blob`,
  `authorization_pins_the_blobs_an_attempt_proof_cites`, `a_proven_command_pass_pins_the_blobs_its_attempt_proof_cites`.
- CAS/overflow/v1-only writer: `append::a_v1_append_that_loses_the_race_to_a_v2_record_keeps_its_proof`,
  `a_v1_only_writer_refuses_an_indexed_v2_record_and_leaves_it`, `a_v1_only_writer_refuses_a_v2_record_installed_by_a_lost_race`,
  `a_v1_only_writer_refuses_to_write_a_v2_record`, `a_v2_merge_over_the_revision_limit_keeps_the_existing_record`.
- Plan requirements and contracts (matrix row 3): Python `test_schema.ReportingPlanValidationTests` (15 tests),
  `test_resolved_plan.FreshOutputGuardDemandTests` (5), Rust `plan_generations::` (11),
  `readers::a_current_path_replays_only_a_generation_that_states_what_it_needs`,
  `readers::a_receipt_refuses_a_plan_whose_arrays_disagree_with_its_generation`.
- Strict JSON loading (matrix row 5): `cell_record_loader_reads_versions_1_and_2_only_as_integers`,
  `plan_generations::the_strict_loader_refuses_each_extension_and_names_the_input`,
  `test_the_strict_loader_refuses_each_extension_on_the_fixture`, `test_version_forms`,
  ci-rollup `a_plan_is_loaded_strictly_and_its_version_must_be_an_integer`, ci-push `only_a_readable_integer_generation_is_read`.
- CLI wiring: evidence-client-cli `readers::a_version_9_plan_is_read_and_a_mislabeled_one_refused_at_its_location`,
  `readers::scope_verify_replays_a_version_9_receipt`; ci-rollup `summarize_reads_a_version_9_plan_and_refuses_a_mislabeled_one`.
- Mirrors agree: `generations::the_plan_generation_written_and_the_generation_read_match_schema_py`,
  `SchemaChangelogVersionTests`, `ci_workflow_contracts::the_plan_schema_version_matches_the_frozen_contract`.
- Not covered in this phase: the advisory envelope (matrix row 4). It is produced and read
  in Phase 2/4, and no reader for it exists yet. The hosted/inbox v2 map boundaries are
  Phase 3.

### Gates (run by the orchestrator after both subagents finished, host otherwise idle)

- `just test` in `evidence-client/`: 599 passed, 1 skipped, none at or above 5 s.
- `just lint` in `evidence-client/`: clean.
- `just check-tier-coverage evidence-client`: 0 stranded.
- `just test` in `tools/` (test-toolkit): 588 passed, 4 skipped, none slow; `just lint` in `tools/`: clean.
- `just test repo-deps` (root): 962 passed, 1 skipped, none slow; `cargo clippy -p repo-deps --all-targets --all-features -- -D warnings`: clean.
  (`just lint repo-deps` from the root ran far wider than the package and was stopped after 10 min; clippy on the package replaced it.)
- Python: `test_schema`, `test_resolved_plan`, `test_completion`, `test_publish_gaps` OK; `test_affected_scope` 525 tests OK (891 s; run from `scripts/ci/`).
- Downstream: the scope calculator selected narrowed darkmatter cells because
  `schemas/ci-evidence.yaml` and `docs/cicd/schema-versions.md` changed. Their exact filters
  passed (darkmatter 2/2, darkmatter-cli 1/1). repo-deps (the evidence-client consumer)
  passed in full above.
- Cross-OS check skipped: the phase adds no path, process or `cfg(windows)` code. The one
  `cfg` change is feature-based.
- Process notes: subagent A once ran `--no-fail-fast` during its own scoped work (against
  the brief). Both subagents launched in the background by default; the orchestrator waited
  in-turn for both before running any gate.