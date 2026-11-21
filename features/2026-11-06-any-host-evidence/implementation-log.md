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
source_files_during_phase_2:
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/qualification/advisory.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/environment.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/execution.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- scripts/ci-push/host.rs
- scripts/ci/affected_scope.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_resolved_plan.py
docs_updated_during_phase_2:
- .github/ci/schemas/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/qualification.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
source_files_during_phase_3:
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- Cargo.lock
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/capture.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/tests/l1/capture.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/cell_record.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/capture.rs
- evidence-client/lib/src/recording/capture/checkout.rs
- evidence-client/lib/src/recording/capture/session.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/tests/l1/attempt_proofs.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/producers.rs
- just/ci-local.just
- justfile
- scripts/ci-push.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/capture.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/mod.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/parity.rs
- scripts/ci-push/tests/run.rs
- scripts/ci/seed.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_3:
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/recording.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/os/build-hosts.md
- .claude/skills/rust-devops/ci-cd.md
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
- |-
  The verifier recognizes a WSL2 environment by its plan name (the "wsl2-" prefix) and
  reads every other execution fact (archive-only, which record builds for it, target,
  runtime architecture, nextest, build settings) from the plan's environment records. The
  plan asks to compare what the plan carries rather than special names. The alternative is
  to classify WSL2 from the record itself (an archive-only Linux guest built by a Windows
  record), or to add an explicit flag to environments.json. Changing it touches one
  function in qualification/plan/environment.rs.
- |-
  The Rust toolchain version is not compared, because the plan carries no toolchain pin
  that a proof can be checked against, and a nextest setting of "latest" accepts any
  recorded version. Scheduled lint/check commands are not compared on profile or linker
  (tests are). The alternative is to add the build identity's rust version to the
  comparison. That is a small change in qualification/execution.rs, but every proof writer
  (Phase 3) would then have to record it.
- |-
  When the inbox cannot be read, affected cells cannot be reused, but durable failures
  stay reported. An inbox that is simply not configured (a deliberate no-bucket or
  no-inbox reader) does not block reuse. When the sources keep changing for all three
  rounds and an inbox is configured, the verifier returns per-cell "unavailable" outcomes;
  without an inbox it keeps the older behavior of returning an error. The alternative is
  to always return an error on exhaustion. That changes callers and tests.
- |-
  For a version 9 plan the Rust verifier alone decides lint and check reuse, including
  the L1-for-check substitution, and ignores the plan's "reusable" flag. Its decision
  document gains accepted_policy ("resolved" for v7/v8, "decided" for v9). A direct
  command acceptance carries covered_by "command" and no test counts. Python's
  cell_evidence takes v9 lint/check only from that per-cell answer. The alternative is to
  let the planner's flag gate the verifier. Reversing it means changing both sides.
- |-
  Command supersession (retry ordering for lint/check) stays in commands.rs, separate
  from the test resolver's lineage code. Both use the same ancestry and explicit-retry
  rules, but they are not one shared function as the plan's "same ordering rule" could be
  read. Merging them is a larger refactor that was not needed for correct results.
- |-
  Command (lint/check) collections submitted through the Git inbox are not yet read as
  candidates. Only durable R2 command records are. A lint or check proved only through an
  open inbox submission therefore stays unproved until ingestion. Wiring it needs the
  inbox command projection that Phase 3's transport v2 work produces.
- |-
  A version 9 plan is selected only by an explicit --plan-generation 9 argument
  (calculate_scope/apply_accepted_cells plan_generation). The default stays 8 and its
  output is byte-identical to before: 105 recorded scenarios were compared before and
  after. Wiring the choice to the live authority and pin is left to Phase 4's scope join.
  On a v9 plan the planner selects every cell before applying evidence or constraints. A
  v8 plan keeps the old order, in which evidence for an inherited cell removes it from a
  coverage anchor's required cells. So a v9 plan's coverage_anchors.required_cells and
  policy delta can now list cells that evidence satisfies. The alternative is to keep the
  old order and accept that planning with evidence and overlaying it later can disagree.
- |-
  On a pull request the deferred (Windows/WSL2) requirement rows come from a second
  selection over all environments, while the rows for dispatched environments always come
  from the dispatch selection, so the two cannot disagree. Other events require exactly
  their dispatched cells, including reopened and policy-delta cells, but not inherited
  ones. Environments a pull request already proved (a push's proven environments) are
  not reporting environments. A dispatched package's gates list also widens to name the
  gates of its deferred rows, because schema.py refuses a requirement whose gate the
  package does not list. The alternative is relaxing that schema rule.
- |-
  In a version 9 plan, lint cells and cells with ordinary companions are reusable,
  leaving the verifier to prove every companion activity. A check that compiles
  dependents and any cell carrying archive-path-guard are never reusable in any
  generation. Narrowed test-input cells now apply evidence before a constraint in both
  the direct and the overlay path; before, the two paths disagreed for a prohibited
  narrowed cell. Fresh-output guard demand ignores constraints as well as evidence, so
  the arrays stay byte-identical under any overlay. Keeping companion cells non-reusable
  instead is a one-line change in package_cells.
- |-
  Hook lint and check results are still not recorded as command proof. The command
  observation format would accept a local run identity. But the public inbox admits a command
  observation only when its workflow is `.github/workflows/ci.yml`
  (`public_proof::project_public_command` and `inbox/payload.rs::safe_metadata`). An honest
  local label would make the whole submission invalid, and a CI label would be false. The plan
  asks the hook to record lint and direct check. Doing that needs one policy change: allow a
  named local workflow label (for example the hook's) in those two allowlists. After that, the
  hook would write a status and completion record per lint/check cell. Nothing built so far
  would need redoing.
- |-
  Standalone `just ci-local` runs are labeled smoke and record nothing, rather than running
  in a private checkout as the plan says. Only the pre-push hook, which already makes a
  private worktree, produces reusable local proof. A second checkout for ci-local would cost a
  full extra build for every standalone run, and it would duplicate what the hook does. Making
  standalone runs reusable means calling `capture::snapshot` in ci-local and passing its path
  to the gates.
- |-
  The pre-push hook now ignores edits or a HEAD move in the developer checkout during an
  isolated run, and judges only its private worktree's before and after checks. Isolated runs
  share the build cache `target/ci-push` inside the worktree's target setting, so a push does
  not rebuild from scratch. Under legacy writes, only checkout problems withhold evidence. Other
  preflight smoke reasons (host mismatch, an unknown contract, native on an archive-only
  environment, a filter mismatch) are printed, but publication behaves as it does today. A
  stricter choice would change today's notes publishing on WSL2. It is one condition in
  `scripts/ci-push/capture.rs`.
- |-
  Some build facts are declared rather than observed. The hook records the linker as
  `default` and the Cargo config identity of an empty list. The hosted native producer takes
  build facts from the plan's environment build record. Runner tools from the plan
  (`l2-serial` and similar) are capabilities, not versioned programs, so no producer records
  them. When proof writes are switched on, the verifier may therefore refuse cells that declare
  runner tools or a user-level Cargo config. That is the conservative direction. Recording
  observed values means reading Cargo's effective config and the linker in each producer.
- |-
  A capture never fakes a missing proof for a smoke run. It writes a truthful proof whose
  recorded facts the verifier already refuses (a failed check, a shared checkout, the filter,
  features or mode actually used). A test observation that has no expected listing in the run
  root gets no proof and is reported as unproved. If that observation also has no proof digests,
  the older rule could still credit it. Closing that means either requiring the listing in
  `capture::finish` or changing the verifier. A narrowed cell run on another environment's host
  is smoke at capture time, although the verifier would allow it.
- |-
  Explicit retry predecessors chosen before launch are enforced only for command
  observations. Test collections already refuse a `retry_of` that crosses collections, so a
  retry across separate test runs cannot be expressed yet. Adding that means a recording change
  that links a new collection's observation to an earlier collection's observation.
- |-
  Inbox proofs may cite only bytes the submission already carries (a digest and size the
  observation names). Every proof string must be a public token: letters, digits and
  ` ._+-:,@=()`, at most 256 bytes, never starting with `NAME=`. The inbox version follows the
  records: a submission is v2 exactly when a staged record is cell_record v2, so producers have
  no knob. The alternatives are letting a proof add its own blob members (more payload to
  validate), and an explicit generation argument as on the hosted side.
- |-
  A hosted proof is bound in transit to the envelope's own one-observation collection,
  because the producer cannot know the run's collection ID. Import checks that binding, then
  rebinds the proof to the assembled run collection. Lint and check proofs travel in their own
  artifact (`attempt-proof-{pkg}-{gate}-{env}`), because the proof must cite the completion
  record, which is written after the status upload. The alternatives are leaving the binding
  unset in transit, and carrying the proof inside the status artifact (which would mean
  overwriting an upload).
- |-
  A remote cross-check leg runs `capture begin` on the remote twice, once before and once
  after the tests. The developer's host then judges both sessions and finishes the capture,
  because the native Windows rig has no Python and the reports are judged locally. Each
  captured leg builds the tested revision's own evidence client on the host, which costs one
  extra build per leg. Native-mode legs run `git clean -fdxq -e /target` in the standing clone
  first. Version-1 rig records are still filed only for `wsl2-ubuntu` and `windows-latest`. The
  alternative is to run `capture finish` remotely, which would need the plan and the reports
  there.
- |-
  The hosted workflows gained an `evidence-proof` input (default `legacy`) that selects proof
  capture. The plan says no second production switch is needed beyond the pin and the
  authority. This input is a seam, not a switch: Phase 4 must pass it from the single capability
  check, and no caller sets it today. The alternative is to compute the capability inside each
  producer job. That would repeat the pin check in every job.
message_to_agent: |-
  Phase 3 built capture and the v2 transports, and wired every producer. Everything is still
  dormant: every producer passes ProofWrites::Legacy and writes today's bytes.
  1) Phase 4 must route ONE capability decision (authority r2 + pin advertising
     resolved-plan 9, cell_record 2, attempt_proof 1, inbox_submission 2,
     hosted_observation_envelope 2) to these seams:
     - the hook: PushRequest::proof_writes (set in scripts/ci-push.rs);
     - the rig: publish-receipt --kind rig --proof-writes (cross-check.sh passes legacy);
     - capture finish: --proof-writes;
     - the hosted workflows: _package-ci.yml / _wsl-ci.yml input `evidence-proof`
       (default legacy; ci.yml and _area-ci.yml pass nothing yet);
     - hosted emit: --envelope-version 2.
     .github/ci/evidence-client-pin.json does not exist yet, so the hosted proof-mode client
     setup would fail and fall back to the Python v1 recorder.
  2) Proof mode must only run under r2: hosted_observations.py (the notes path) refuses v2
     envelopes.
  3) The hook records no lint/check command observations, because the inbox workflow
     allowlist refuses a local run (see decisions_for_review). It records no companion proof
     either.
  4) Some build facts are declared, not observed: the hook's linker is "default" with the
     cargo config of []; hosted native build facts come from the plan; no producer records
     runner_tools. Expect execution-tools or build refusals once proof writes are on.
completed_phase: 3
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
## Phase 2

- Started 2026-11-21. Wave 2 ran as two parallel foreground subagents with disjoint file
  ownership: (A) Rust "Resolve candidate evidence" in `evidence-client/lib/src/qualification`,
  `release/readiness.rs`, `github.rs` and `cli/src/readers.rs`; (B) Python "Project canonical
  scope" in `scripts/ci/affected_scope.py` and its tests. Each ran only scoped tests. The
  orchestrator ran the phase gates once, after both finished and with the host otherwise idle.
- The author's tooling committed the working tree during the run (commits `64bf8d2e9`,
  `5a5c8ea73`, `fe431ea46`, `f617cf75b` at 09:17–09:18). That includes this phase's code and the
  plan check-offs. The scope calculator therefore cannot isolate this phase's changes from
  the tree, and the gates were run in full rather than skipped.
- "v8" in the plan is still read as v9 (see Phase 1).

### Task: Resolve candidate evidence (Rules 6, 8–11)

- New `qualification/plan/environment.rs` derives each environment's execution contract from
  the plan's `environments` and `reporting_environments` records (environments.json v3: the
  `archive_only` capability, the builder record named by `native_key`, target, runtime
  architecture, nextest, rustflags, the `cargo_config` identity, linker). New
  `qualification/execution.rs` compares an attempt proof with that contract and the
  requirement's coverage. Each mismatch has its own `execution-*` reason: OS, WSL2,
  architecture, target, tools, build settings, features, filter, companions, backends,
  target kinds, archive verdict, checkout isolation (`CheckoutProof::admits_pass`), and proof
  bytes. Archive-only cells need a verified, relocated archive. Native-capable cells accept a
  compatible native run or a verified archive. Command gates and L1-for-check substitution
  need a native build on the planned environment. An exact planner-narrowed filter can come
  from any environment, after its own contract is verified. No decision reads a producer name.
- Input identity: reuse across commits compares `git_inputs::gate_input_identity` at the
  recorded and requested heads. Exact-tree fallback applies for an unknown closure, and
  exact tree plus filter for narrowed cells. Missing Git objects leave the cell unproved
  with a reason.
- `commands.rs::resolve_command_proofs` takes an explicit `CommandPolicy`. Scheduling matches
  input identity and needs a qualifying native proof. Release keeps exact-head semantics
  and the exact dependent list. For v9 plans the verifier decides lint/check itself,
  including substitution. Its decision document says `accepted_policy: "decided"`, and
  direct acceptances carry `covered_by: "command"` with no test counts. A check with
  dependents and any `archive-path-guard` cell never reuse.
- Freshness transaction (`lookup.rs`): the full inbox ref/commit snapshot is read before the
  indexes and rechecked before the last index/absence check, within `FRESHNESS_ROUNDS` = 3.
  Inbox and durable candidates are merged after their original context is established.
  An unreadable inbox blocks reuse but keeps durable failures. Exhaustion with an inbox
  gives per-cell `unavailable`.
- `VerificationResult` gains the evaluated head, scope, rounds, per-source availability,
  consulted inbox ref/commit pairs, and typed per-cell outcomes (passed, failed, conflict,
  unproved, unavailable, accepted-gap). For v9 the same evaluation covers
  `reporting_requirements`; reporting-only rows never become dispatch acceptances. New strict
  `ci-evidence-advisory` v1 document (`qualification/advisory.rs`, writer plus closed-field
  validating reader), written by `evidence-client verify --advisory FILE`. That option
  refuses a pre-v9 plan with exit 2 before reading authority. Rendering it is Phase 4.
- `scripts/ci-push/host.rs` (one line): the hook's unavailable inbox round now states
  `SourceOutage::NotConfigured`.
- Docs: `evidence-client/docs/qualification.md` (execution qualification, freshness transaction,
  v9 command decisions, typed outcomes, reason codes). Two drifted claims were found and
  fixed there: a stale `resolve_command_proofs` example, and the statement that there is
  "never a per-cell Unavailable". Also updated: `docs/cli.md` (`--advisory`,
  `accepted_policy`) and `docs/contracts.md` (`#ci-evidence-advisory`).

### Task: Project canonical scope (Rules 4, 5, 9, 12, 15)

- `calculate_scope` now selects first, then projects. `project_cell` applies evidence first,
  and a constraint only to a cell that still executes. On a v9 plan, a PR adds a second
  selection over all four environments for the deferred rows. It emits
  `reporting_environments` (full environments.json entries), `reporting_requirements`
  (pre-overlay rows with coverage contracts) and `fresh_output_guards`. The guards come from
  pre-reuse archive demand through the shared `archive_demand` helper, which
  `derive_build_records` also uses now. Deferred-only packages are carried as
  `reporting_only: true` and create no cells, builds, areas or rows. `legacy_scope_document`
  and the overlay's gating list skip them.
- Generation selection is explicit: `--plan-generation 8|9` (default 8). v8 output is
  byte-identical to before: 105 recorded scenarios (direct plans, `--apply-to` overlays, the
  synthetic workspace) matched before and after, and all 105 also produce valid v9 plans.
  That comparison was a one-off script. The committed test proves v9 dispatch equals v8
  apart from the `reusable` flag. Applying overlays under `plan_generation=9` to a v8 plan
  raises a `scope-schema:` miss.
- `cell_evidence`: v9 lint/check take only the verifier's per-cell result (no
  whole-environment note, no Python substitution). v7/v8 keep the old notes projection.
  `never_reusable` covers checks with dependents and `archive-path-guard` cells in every
  generation.
- The test-input search runs once per change list, so the second PR selection costs no
  more git reads.
- `cell_contract.py` is unchanged: `resolve_cell` already refuses a row naming a cell that
  does not exist, so no deferred requirement can be dispatched through it.
- Docs: `.github/ci/schemas/README.md` "Plan generations" now describes how the planner fills
  the v9 arrays and the explicit opt-in. `docs/cicd/schema-versions.md` already states that
  the planner writes 8 and reads 9, which remains true until activation.

### Requirement-to-test mapping

- Input identity (docs-only commit, merge with preserved inputs, changed manifest, lockfile,
  recipe, dependency): `input_identity::a_pass_is_reused_across_docs_only_commits_and_merges_and_refused_when_an_input_moves`.
- Each execution mismatch reason (17 cases): `execution::each_execution_mismatch_is_refused_with_its_own_reason`.
  Also: `execution::backends_companions_and_proof_bytes_are_required_where_the_plan_names_them`,
  `execution::a_pinned_nextest_and_runner_tools_are_compared_exactly`,
  `execution::a_plan_without_the_environment_record_credits_no_proof_bearing_pass`.
- Native Windows and archive WSL2 qualify: `execution::a_qualifying_proof_credits_native_windows_and_archive_wsl2`.
- Legacy pass/failure without proof: `execution::a_legacy_pass_without_proof_keeps_its_standing_and_a_failing_proof_never_hides_a_failure`,
  `inbox::an_unreadable_inbox_keeps_a_stable_durable_failure_without_its_proof`.
- Narrowed filter from another environment: `execution::an_exact_narrowed_pass_from_another_environment_must_satisfy_its_own_contract`.
- Native vs archive L1 substitution: `execution::only_a_native_full_tier_l1_pass_on_its_own_environment_stands_in_for_its_check`.
- Invalid/cyclic retries, unordered same-commit and divergent attempts: `execution::retries_order_attempts_only_through_valid_links_or_ancestry`.
- Scheduling vs release command policy: `qualification::scheduling_needs_a_qualifying_native_proof_and_release_keeps_exact_head_dependent_checks`.
- Freshness: `inbox::an_inbox_failure_added_during_evaluation_is_read_before_the_pass_is_credited`,
  `inbox::an_inbox_ref_removed_after_ingestion_is_credited_from_the_durable_copy`,
  `inbox::an_attempt_in_both_the_inbox_and_the_bucket_is_one_candidate`,
  `inbox::an_inbox_ref_that_moves_during_evaluation_is_read_again_at_its_new_commit`,
  `inbox::an_inbox_that_changes_every_round_leaves_the_cell_unavailable`. The existing
  `evaluate::evidence_that_changes_while_read_is_evaluated_again` covers a changed ETag,
  `evaluate::a_failure_published_at_an_absent_pull_request_key_before_the_recheck_is_seen` an
  index that appears after absence, and `evaluate::evidence_that_keeps_changing_is_unavailable_after_the_last_round`
  exhaustion without an inbox.
- Checkpoint (static v9 plan with a mutating fake inbox and R2 gives one typed decision per
  requirement; dependent compilation and scans survive):
  `inbox::a_version_9_plan_gets_one_typed_outcome_per_requirement_while_its_sources_change`,
  `inbox::a_version_9_check_that_compiles_dependents_is_never_reused`.
- Advisory envelope (matrix row 4): the 11 `advisory::*` tests, including
  `each_list_refuses_absence_null_a_wrong_type_and_wrong_members`,
  `outcomes_are_exactly_the_plans_requirements_in_order`,
  `a_missing_index_is_an_explicit_null_etag`, `the_reader_is_strict_json`. CLI wiring:
  `evidence-client-cli readers::verify_advisory_needs_a_version_9_plan_before_reading_the_authority`.
- Planner, v8 default and v9 validity: `test_resolved_plan.ReportingGenerationTests.test_version_8_stays_the_default_and_states_no_reporting_facts`,
  `test_every_reporting_plan_validates_and_dispatches_what_version_8_does`.
- Ordinary PR, all-OS PR, empty plan, advisory creates no work:
  `test_an_ordinary_pull_request_reports_every_environment_but_dispatches_two`,
  `test_an_all_os_pull_request_requires_exactly_what_it_dispatches`,
  `test_an_empty_plan_states_zero_requirements_explicitly`,
  `test_an_accepted_deferred_result_creates_and_removes_no_work`.
- Direct planning equals the overlay, and the arrays stay byte-identical:
  `test_planning_with_evidence_equals_overlaying_it_and_keeps_the_requirements`,
  `test_all_reused_execution_keeps_requirements_and_guard_demand`,
  `test_a_constraint_changes_dispatch_but_not_the_requirements`,
  `ReportingNarrowedInputTests.test_the_requirement_keeps_the_filter_that_dispatch_sheds`.
- Late failure reopening an inherited cell: `ReportingAnchorTests.test_a_late_failure_reopens_an_inherited_cell_as_a_requirement`.
- Deferred-only package: the four `ReportingDeferredOnlyPackageTests`.
- Scope-receipt miss: `test_a_version_8_receipt_on_the_reporting_path_is_a_scope_schema_miss`,
  `ReportingCliTests.test_apply_to_refuses_another_generation_as_a_scope_schema_miss`.
- Rule 9 in the planner: `ReportingCommandEvidenceTests.*` (3 tests),
  `ReportingCliTests.test_the_synthetic_workspace_projects_alike_in_both_generations`.
- Guards (Rule 12): `ReportingFreshOutputGuardTests.test_each_selected_producer_runs_the_guard_once`,
  `test_an_empty_or_unrelated_selection_runs_no_guard`, `test_reused_tests_keep_the_guard_demand`.

### Not finished in this phase (carried forward)

- Inbox command collections are not yet verifier candidates; this needs the Phase 3 inbox
  v2 command projection.
- `scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json` environment records lack build
  settings, so a proof-bearing pass against that sample is refused with
  `execution-contract-unknown`. Real planner output carries full environments.json entries.
  The Rust tests merge those settings in.
- The ci.yml wiring of `--plan-generation`, the `--advisory` output, and guard rows in
  `build_owner_matrix` are Phase 4.

### Gates (run by the orchestrator after both subagents finished)

- `just test` in `evidence-client/`: 630 passed, 1 skipped, none at or above 5 s.
- `just lint` in `evidence-client/`: clean (0 warnings).
- `just check-tier-coverage evidence-client`: 0 stranded.
- Python (from `scripts/ci/`): `test_affected_scope` 533 tests OK (963 s);
  `test_resolved_plan test_schema test_completion test_publish_gaps` 449 tests OK (96 s).
- Downstream: `just test repo-deps` (the only evidence-client consumer; also owns the changed
  `scripts/ci-push/host.rs`): 962 passed, 1 skipped, none slow.
  `cargo clippy -p repo-deps --all-targets --all-features -- -D warnings`: clean.
- The scope-calculator skip check does not apply: the gates were run in full. The phase's
  code had already been committed by the author's tooling, so the tree no longer isolates it.
- Cross-OS check skipped: the phase adds comparison logic and planner projection, with no
  path, process or `cfg(windows)` code.
## Phase 3

- Started 2026-11-21. "v8" in the plan is still read as resolved-plan v9 (see Phase 1).
- The task "Implement shared capture" ran as two parallel foreground subagents with
  disjoint file ownership: (A) the capture model and its CLI in
  `lib/src/recording/capture*` and `cli/src/capture.rs`; (B) the inbox v2 and hosted
  envelope v2 transport in `lib/src/inbox*`, `lib/src/hosted.rs` and
  `qualification/{inbox,lookup}.rs`. Wave 3 (local, remote, hosted producers) ran after
  both had finished, as three parallel foreground subagents.
- A sixth foreground subagent closed the gaps Wave 3 reported (hook listing name, a dead
  rig-eligibility function, a duplicated proof-upgrade helper) after all five had finished.
  The orchestrator ran every gate once, after that, with no subagent running.

### Task: Implement shared capture (Rule 7, transport half of Rule 15)

- New `evidence_client::recording::capture` (`capture.rs`, `capture/session.rs`,
  `capture/checkout.rs`) and CLI `evidence-client capture begin|finish` (`cli/src/capture.rs`).
  `begin` validates the selection against the plan and the environment's execution
  contract, checks the checkout before launch (HEAD, tree, index, tracked, untracked, and
  ignored paths outside declared outputs), writes an immutable session document into a
  private staging directory, and prints the cells, the mode and `reusable` or
  `smoke: <reason>` before anything runs. `finish` re-verifies the session digest, runs
  the after-check, copies each member once into staging and never rereads it, records
  through `recording::record_with_commands`, and keys an `AttemptProof` by each original
  observation ID. Failed, cancelled and incomplete attempts are retained and never pass.
- `capture::snapshot` makes a private detached worktree for standalone runs. Host facts
  (`HostFacts`) and checkout inspection (`CheckoutInspector`) are seams. The CLI and hook
  implement host facts on `sniff`. The library does not depend on `sniff`.
- Dormancy (Rule 15): writers take `ProofWrites::{Legacy, AttemptProof}` (CLI
  `--proof-writes`, default `legacy`). Legacy stages the same bundle, byte for byte, as
  `recording::record`. Every producer passes Legacy today, and Phase 4 wires the capability.
- Transport: `inbox_submission` v2 carries a required `attempt_proofs` map. The writer
  emits it exactly when a staged record is cell_record v2, and v1 parsing is unchanged.
  Ingestion and the read-only open-inbox path both validate it with the cell-record map
  validator (shared `ProofSubject`/`subject_problems`). Proof bytes travel only as existing
  attachment members. The hosted envelope reader accepts v1 and v2. The writer defaults to
  v1 (`build_envelope_with` with `EnvelopeGeneration::V2` opts in). Inbox command
  observations are now verifier candidates (the Phase 2 carry-over). Submission results
  are typed `SubmissionState::{Submitted, Stored}`: a reconciled lost acknowledgment is
  `submitted`, and only a verified durable ingestion receipt is `stored`. The compatibility
  document advertises `inbox_submission: 2` and `hosted_observation_envelope: 2` under
  `introduced`.
- Drift fixed: `docs/cicd/schema-versions.md` listed the cell record at 1, although
  `INTRODUCED` already had 2, and said `hosted emit` writes only 1.

### Task: Wire local producers

- The pre-push hook (`scripts/ci-push/{capture,mod,evidence,bucket,host}.rs`) runs a reviewed
  plan in the private worktree `PushSession::materialize` makes, never in the developer
  checkout, and calls `capture::begin` before the gates. It refuses a plan whose head is not
  the outgoing HEAD. Every other run is labeled smoke and is neither captured nor published.
  Under `notes` the `record-cells`/`publish-receipt` arguments and receipts are unchanged.
  Under `paused`/`r2`, `capture::finish` replaces `recording::record`. Isolated runs get
  `BISCUIT_CI_TARGET_DIR=<worktree>/target/ci-push` and `PYTHONDONTWRITEBYTECODE=1`, so
  `__pycache__` does not fail the after-check. The hook writes each projected public listing as
  `{pkg}-{gate}.expected.json` in the run root, so its test observations are proved.
- Intended behavior change: an edit or HEAD move in the developer checkout no longer
  withholds an isolated run. The worktree's own before/after checks do, with the new
  withhold reasons `SnapshotChanged` and `CaptureUnavailable`.
- `just/ci-local.just` writes `build-facts.json` (rustc, nextest, RUSTFLAGS) for a hook run
  and labels a standalone run `Evidence: none (smoke)`. Plain `just test` is unchanged.

### Task: Wire remote producers

- `scripts/cross-check.sh --mode native|archive` is parsed before forwarded arguments and
  applied to every leg. An unknown or unsupported mode exits 2 before any leg starts, and so
  does archive mode combined with a Cargo feature flag. Defaults are unchanged. Native mode
  runs `just _expected_manifest` and `just _test`, in PowerShell on native Windows. On WSL2
  it is announced as smoke. Each captured leg runs `capture begin` in the remote checkout
  before and after the tests, and ships both sessions with the archive verdict.
- `publish-receipt --kind rig` judges a leg only by those captured facts (both sessions bind
  the same plan, cell and tree, no smoke reason, unchanged checkout, verified archive in
  archive mode), then calls `capture::finish`. `--tested-tree`, `--remote-dirty` and
  `--run-filters` are removed, and so is the library's `staged::cross_check_rejection`.
  Producer-name eligibility is gone, except that version-1 (legacy) rig records are still
  filed only for `wsl2-ubuntu` and `windows-latest`.
- `seed.py`: under r2, Windows legs run native and WSL2 legs archive. The same verifier
  refreshes after every leg. A host with no bucket reader is reported `inbox-only`. A
  passing but unverified attempt stays unproved. Every unproved cell is listed, governed
  gaps are counted separately, and the exit is nonzero while work remains. A defect was
  found and fixed: `render` bound `sys.stdout` when the function was defined.

### Task: Wire hosted producers

- `hosted emit --envelope-version 2` with capture flags carries the producer's proof, and a
  failed gate yields a retained failing proof. The new `hosted command-proof` writes a
  lint/check proof as its own artifact (`attempt-proof-{pkg}-{gate}-{env}`). It is separate
  because the proof cites the completion record, which is written after the status upload.
  `collect_run` checks it against the assembled command observation and exact members.
  `publish_collected` writes cell_record v2 with `attempt-proof-member` attachments for a
  group with proofs. A group without proofs keeps the old bytes.
- `_package-ci.yml` and `_wsl-ci.yml` gain an `evidence-proof` input (default `legacy`). In
  proof mode each producer sets up the pinned client, runs `capture begin` before the gate and
  finishes on `!cancelled()`. WSL2 installs the verified Linux client in the guest with
  `install.py --dest` (no Cargo). Capture steps are `continue-on-error` and use no secrets.
  No caller passes the input yet (Phase 4), and the pin file does not exist yet, so proof
  mode cannot run today. `evidence-ingest.yml` needed no change.

### Requirement-to-test mapping

- Preflight and smoke reasons: `capture::begin_prints_the_cells_the_mode_and_reusable_and_writes_a_private_session`,
  `capture::each_known_smoke_reason_is_named_before_launch`, CLI `capture::begin_prints_the_session_and_its_preflight_before_launch`,
  `capture::usage_errors_exit_2_before_anything_is_written`, ci-push `capture::the_capture_preflight_is_printed_before_the_gates_run`.
- Snapshot isolation with a deterministic edit and restore: `capture::a_snapshot_keeps_the_run_reusable_while_the_developer_checkout_changes_and_restores`,
  `capture::an_edit_inside_the_snapshot_is_caught_after_the_run_and_retained_without_a_passing_proof`,
  ci-push `editing_the_checkout_during_an_isolated_run_does_not_withhold_it`, `a_reusable_run_executes_in_the_private_worktree_and_not_the_checkout`.
- Ignored inputs vs declared outputs: `capture::an_accidental_ignored_input_is_refused_and_a_declared_build_output_accepted`.
- Changed session, tampered members: `capture::a_changed_session_document_is_refused`,
  `capture::a_member_changed_after_its_copy_is_never_read_again_and_a_mismatched_one_is_unavailable`,
  `hosted::a_command_proof_from_another_run_or_with_a_tampered_member_is_rejected`.
- Failed, cancelled and missing completion: `capture::failed_cancelled_and_incomplete_attempts_are_retained_and_never_pass`,
  `hosted::a_failed_gate_records_a_retained_failing_proof`, `hosted::incomplete_or_forged_hosted_test_proofs_earn_nothing`.
- Lost push acknowledgment, submitted vs stored: `inbox::a_lost_push_acknowledgment_is_submitted_only_when_the_ref_holds_the_same_submission`.
- Nothing private in the public inbox: `capture::no_home_path_environment_variable_or_credential_reaches_a_proof_or_a_staged_member`,
  `inbox::the_public_inbox_admits_only_protocol_member_paths`, `inbox::an_inbox_proof_must_supplement_an_observation_and_carry_only_public_values`.
- Map validator at the inbox and hosted v2 boundaries (matrix row 1): `inbox::inbox_proof_map_shapes_are_refused_at_their_pointer`,
  `inbox::the_read_path_refuses_a_version_2_submission_that_prepare_would_refuse`, `hosted::hosted_proof_map_shapes_and_members_are_refused_per_envelope`,
  `hosted::an_equal_duplicate_hosted_proof_collapses_and_a_conflicting_one_is_rejected`; round trip
  `inbox::a_version_2_submission_round_trips_and_a_version_1_manifest_is_unchanged`, `hosted::a_version_1_envelope_is_the_default_and_version_2_is_written_only_when_asked`.
- Session document reader (field and document shapes): `capture::the_session_reader_refuses_absent_null_wrong_type_and_empty_load_bearing_fields`.
- Legacy dormancy: `capture::legacy_writes_stage_exactly_what_recording_stages_today`, ci-push `legacy_writes_are_the_default_and_stage_version_1_records`,
  `hosted::a_version_1_run_still_writes_version_1_records`, workflow `the_attempt_proof_capture_is_dormant_and_credential_free`.
- Proof keyed by original ID: `capture::attempt_proof_writes_key_each_proof_by_its_original_id_and_bind_the_original_context`,
  ci-push `attempt_proof_writes_stage_version_2_records`, `a_hook_l1_observation_is_proved_by_the_listing_the_gates_ran_with`.
- Inbox candidates reach the verifier: `inbox::an_inbox_test_proof_reaches_the_execution_qualifier`,
  `inbox::an_inbox_command_observation_qualifies_through_the_shared_resolver_before_and_after_ingestion`.
- Local producers: ci-push `a_dirty_working_tree_runs_as_smoke_and_records_nothing`, `a_refused_constraint_runs_and_captures_nothing`,
  `an_interrupted_run_stages_and_submits_nothing`, `the_submission_result_never_rewrites_the_gate_status`,
  `a_worktree_that_is_not_the_outgoing_tree_proves_nothing`; `test_ci_local` `test_a_standalone_run_is_labeled_smoke_and_a_hook_run_is_not`,
  `test_a_hook_run_records_the_build_facts_of_the_checkout_it_runs_in`.
- Remote producers: `test_cross_check` `test_without_a_mode_every_leg_runs_and_captures_the_archive`,
  `test_an_explicit_native_windows_leg_runs_the_native_recipes_in_powershell`, `test_an_explicit_wsl2_archive_leg_runs_the_archive`,
  `test_a_native_wsl2_leg_is_announced_and_captured_as_smoke`, `test_unknown_and_unsupported_modes_are_refused_before_any_leg`,
  `test_only_the_planners_narrowing_is_captured_as_the_runs_filter`, `test_an_incomplete_remote_capture_passes_no_fact_it_did_not_record`;
  CLI `producers::a_rig_leg_is_judged_by_its_captured_facts_not_by_its_producer`, `an_incomplete_remote_capture_publishes_nothing`,
  `a_smoke_capture_never_publishes_and_a_native_wsl2_leg_is_smoke`, `only_the_planned_narrowing_of_a_cell_can_publish_a_filtered_rig_leg`;
  `test_seed` `test_a_resumed_r2_seed_without_a_bucket_reader_is_inbox_only_and_lists_what_remains`,
  `test_a_passing_leg_whose_attempt_was_never_verified_completes_nothing`, `test_a_cell_proved_elsewhere_during_the_pass_is_reused_not_run`.
- Hosted producers and source parity: `hosted::the_same_complete_work_from_a_hosted_rig_or_local_source_earns_the_same_qualification`,
  `hosted::a_relocated_archive_qualifies_only_when_its_verification_accepted_it`,
  `hosted::a_command_proof_travels_in_its_own_artifact_and_is_stored_with_its_command`; workflow
  `every_command_cell_uploads_its_attempt_proof_after_its_completion_record`. Fork artifacts stay refused by the existing run-refusal test.

### Not finished in this phase (carried forward)

- The hook stages no lint/check command observation. The `command_observation` format
  would accept a local run, but the public inbox's `project_public_command` (and
  `inbox/payload.rs::safe_metadata`) admit only `.github/workflows/ci.yml` as the workflow.
  An honest local label would invalidate the whole submission, and a hosted label would be
  false. Recorded under `decisions_for_review`. No companion proof from the hook either.
- No hermetic test drives `cross-check.sh` against the real client (the shell tests use a
  stub client), and the "unsupported mode" refusal is untested because every transport
  currently supports both modes.
- The hosted equivalence test compares hosted, local-capture and rig-capture records. The
  inbox path is not part of it, because `inbox::prepare` needs a real Git repository, and is
  covered by its own inbox tests.
- A check proof covers the package's own `cargo check`, not the second check of unchanged
  dependents. Those cells stay non-reusable (Rule 9), so no credit depends on it.
- Proof mode needs Phase 4's caller wiring, the capability join and the committed client pin.

### Gates (run by the orchestrator after every subagent finished; host load about 10 on 10 cores)

- `just test` in `evidence-client/`: 670 passed, 1 skipped, none at or above 5 s.
- `just lint` in `evidence-client/`: clean. `just check-tier-coverage evidence-client`: 0 stranded.
- `just test repo-deps` (root; the ci-push hook and the only evidence-client consumer): 988
  passed, 1 skipped, none slow. `cargo clippy -p repo-deps --all-targets --all-features -- -D warnings`: clean.
- `just test test-toolkit` (workflow contracts): 590 passed, 4 skipped, none slow. Clippy clean.
- Python (from `scripts/ci/`): `test_cross_check test_seed test_hosted_observations
  test_completion test_local_evidence test_ci_local test_schema`, 588 tests OK (428 s).
- `git diff --check`: clean. No changed doc names a feature or fix.
- The scope-calculator skip check does not apply, because this phase changed source and
  the gates were run in full.
- Cross-OS (the capture adds Unix permission code, Git spawns and path canonicalization):
  - `just cross-check evidence-client --os windows`, attempt 1: 607/608. The failure was
    `capture::a_snapshot_keeps_the_run_reusable_while_the_developer_checkout_changes_and_restores`,
    which read `committed\r\n`. Git for Windows' `core.autocrlf=true` reached the production
    `git worktree add`. The fixture repository now writes `core.autocrlf = false` into its own
    `.git/config`, as the `os` skill already advises, so no skill update was needed.
  - Attempt 2: 608 passed, 1 skipped.
  - `just cross-check repo-deps --os windows`: 977 passed, 1 skipped.
  - Linux and WSL2 are left to CI.
- Process note: two subagents each ran nextest once with `--no-fail-fast`, against the brief.

## Phase 4

- Started 2026-11-21. "v8" in the plan is still read as resolved-plan v9 (see Phase 1).
- Wave 4 ran as three parallel foreground subagents with disjoint file ownership: (A) guard
  jobs (`affected_scope.py` owner projection, the `ci.yml` build job, `produce.cjs`, workflow
  contracts); (B) advisory rendering (`scripts/ci-rollup.rs` and its tests); (C1) the single
  capability decision of Rule 15 (`evidence_client::activation` and `evidence-client activation`).
  The join ran after those three finished, split into workflow wiring and local-caller wiring.
