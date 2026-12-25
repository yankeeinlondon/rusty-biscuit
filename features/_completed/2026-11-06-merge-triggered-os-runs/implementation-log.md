---
spec: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/spec.md
plan: /Volumes/coding/rusty-biscuit/features/2026-11-06-merge-triggered-os-runs/plan.md
implemented_by: claude/opus
started_phase: '1'
source_files_during_phase_1:
- evidence-client/lib/src/run_records.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/cli/src/actions.rs
- evidence-client/lib/tests/l1/run_records.rs
- evidence-client/lib/tests/l1/common/stub_forge.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/run-records/binding-v1.json
- evidence-client/tests/fixtures/run-records/attempt-jobs-page.json
- scripts/Cargo.toml
- scripts/ci-rollup.rs
- scripts/ci-rollup-tests.rs
- scripts/ci/affected_scope.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/local_evidence.py
- scripts/ci/post_merge_report.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/ci/test_local_evidence.py
- scripts/ci/fixtures/run-records/admission-v1.json
- scripts/ci/fixtures/seed/schedule-windows-wsl2-projection.json
- .github/ci/schemas/contract.json
- justfile
docs_updated_during_phase_1:
- evidence-client/docs/cli.md
- evidence-client/docs/qualification.md
- docs/cicd/schema-versions.md
- docs/cicd/release-planning.md
- docs/topics/ci-cd.md
- .github/ci/schemas/README.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/rust-devops/ci-cd.md
packages:
- evidence-client
- evidence-client-cli
- repo-deps
- test-toolkit
decisions_for_review:
- |-
  Plan version. The plan's Rule 7 asks for a bump to "version 8"; the
  repository was already at 10 (default) and 11 (reporting), and the
  known-failure state Rule 7 refers to already existed. I added the new
  optional cell field blocking_evidence to 10 and 11 in place, without a
  bump, because an absent field keeps today's meaning and the Rust plan
  readers accept extra cell fields. The alternative, a bump to 12/13,
  would also need main's evidence-client pin and the activation decision
  to move together. If a bump is preferred: change the version constants
  and their mirrors listed in docs/cicd/schema-versions.md, regenerate
  contract.json, and update the fixtures.
- |-
  Origin of a typed known failure. A cell made a known failure from
  --blocking-evidence gets origin "local", because the existing
  known-failure check only admits local or prior-local. "prior-local" is
  the alternative. Changing it touches one line in affected_scope.py and
  its tests.
- |-
  A known failure carries exactly one proof: the legacy evidence locator or
  the typed blocking_evidence. Carrying both is refused. Allowing both
  would mean relaxing schema._cell_consistency and the rollup check.
- |-
  Slice proof inputs. ci-rollup now writes coverage-proof.json beside
  ci-results.json and reads the skip baseline (new optional --baseline and
  --today inputs) so the proof makes the same skip judgment as the verdict.
  An unreadable baseline becomes a global finding that invalidates the
  slice, rather than failing the rollup. A clean NOTHING TO RUN is not
  "proven". Either choice can be reversed in ci-rollup.rs alone.
- |-
  Seed environment selector. The plan from --environment records no event
  (as plain --all does) and lists unselected environments as deferred. The
  flag is refused with file lists, --deleted, --renamed-from, and every
  event, anchor, receipt, release, and overlay input; --constraints is
  allowed. The frozen comparison fixture comes from a synthetic workspace,
  because the live table no longer schedules anything on "schedule".
- |-
  Decision blocking_evidence entries. A legacy (non-reporting) check
  accepted through its L1 while its own check evidence failed keeps its
  "blocked" row but gets no typed entry. Strict parity with "blocked"
  would emit one. Lint and check command cells cite their survivors
  through a new public CommandDecision.survivors field.
- |-
  Artifact selection is strict. If GitHub's job facts say a job was
  retained from attempt k but an upload newer than k is listed, the result
  is "unavailable" rather than "current wins". Only "<logical>-<k>" names
  are read. Status and build artifacts carry no attempt in their name, so
  they are meant to be selected by producer job ID plus binding; that path
  is not wired until Phase 2. ci_admission and ci_artifact_binding are
  registered in contracts::INTRODUCED, so `evidence-client compatibility`
  lists them.
- |-
  A stale or unverifiable retry fails the admission job. On attempt > 1 of
  a push or re-check, if attempt 1's admitted head is no longer main's tip (or
  attempt 1's admission cannot be read and bound), the admission job fails with
  a coded "stale"/"unavailable" error and outputs no head, so nothing is planned
  or run. The plan said "write a diagnostic, emit no head, dispatch nothing" and
  did not say whether the job passes. A passing job would leave a green run that
  tested nothing, which could read as main passing; failing it keeps that visible
  and means such an attempt can never authorize anything. Reversing it: make the
  admit step exit 0 with an empty head, and update the attempt-2 contract test.
- |-
  Admission is written before the main checkout and the authority read, but
  after a sparse checkout of scripts/ci at the workflow's own revision. The plan
  says admission is uploaded "before checkout". The writer is a repository
  script, so some checkout must come first; the sparse one reads only the
  tooling, at the commit whose workflow is running. The alternative is writing
  admission.json with inline jq in the workflow, which duplicates the contract
  the Python and Rust readers share.
- |-
  Full-recovery reasons: a failed R2 anchor read plans every push
  environment in full as `api-failure`; the notes and paused authorities as
  `policy-uncertified` (no authority certifies anchors). The plan said "existing
  api-failure or policy reasons" without assigning them. `bootstrap-no-run`
  would also fit the notes case. Changing the code is a one-word edit in ci.yml
  plus the matching test expectations in test_ci_local.py and the contract
  tests.
- |-
  A pinned evidence client whose decision has no `blocking_evidence` key is
  treated as reporting none: an empty list is overlaid and a warning printed, so
  its known failures execute again while its accepted passes are still reused.
  A present value that is not a list is a verifier failure (no reuse). The strict
  alternative, treating absence as a verifier failure, would cost every scoped
  run all reuse until main's pin is moved to a client with the typed output.
- |-
  A re-check dispatched on a ref other than main now runs the admission job
  and fails it with a message pointing at main (it used to be skipped, leaving
  an empty run). This is what the plan asked for; noted because it turns those
  runs red.
- |-
  Scoped slices are attempt-bound and the advisory run report reads each
  area's newest attempt's slice. Retained-producer verification on reruns covers
  status-* and build-status-* only (as planned); junit-* and completion-* are
  not bound. Status bindings carry `area: null` because the package workflow
  has no area input. The producer job ID comes from
  `fromJSON(toJSON(job)).check_run_id`, assumed to equal the REST job ID; if it
  is absent the binding names a null producer, accepted only for the attempt
  being verified. Binding junit/completion would mean another bind step per
  upload in _package-ci.yml and _wsl-ci.yml.
- |-
  ci-infra-retry: the admission artifact is downloaded and bound inside
  `runner_loss.py decide` (Python, reusing the existing gh helpers) rather than
  in workflow shell; only the main-tip read, the fence, and the POST stay in
  the final step. Any failure to read the admission declines the retry rather
  than failing the workflow. Every event other than pull_request, push, and
  workflow_dispatch (including historical schedule runs) now declines; it used
  to rerun failed jobs.
- |-
  Three new workflow-contract tests that execute workflow shell with stub
  commands are `#[cfg(unix)]`, and the new planner CLI wiring test skips on
  Windows (its stand-in cargo is a shell script), so they give no Windows
  coverage. Making them portable would need .exe stubs.
- |-
  Release authorization. A CI run now reaches the release job only when
  certification's client validated the attempt as a scoped main request
  (`scoped_request=true`), whatever coverage it earned; ingestion's own
  manual recovery still releases after a successful ingestion. Before, any
  main push, schedule, or dispatch run reached release. The plan asked for
  exactly this gate, but it means a push whose admission is missing or
  invalid, and every full dispatch, no longer releases. Reversing it is one
  `if:` in evidence-ingest.yml and two contract assertions.
- |-
  Certify exit codes. `anchors certify --run-id/--attempt` exits 0 when every
  environment was evaluated (blocked and refused environments included), 1
  when the attempt is not a validated scoped request (the workflow shows a
  notice and the job stays green), and 7 when GitHub or storage could not
  answer or any environment's anchor write failed (after all were tried).
  The alternative of failing the job on any refusal would turn every
  ordinary failing push's ingestion red. Changing it touches the CLI's
  final code, the workflow `case`, and the executed contract test.
- |-
  The legacy `anchors certify --plan` form now requires `--gate-result`
  (it used to default to `failure`), so the two input forms are fully
  mutually exclusive. Restoring the default is a clap attribute.
- |-
  How certification selects artifacts. Slices, producer statuses, and build
  statuses are found through their binding's producer job ID against the
  exact attempt's job listing, not by job display name; if more than one
  candidate validates the cell's evidence is unavailable rather than
  "newest wins". An accepted gap is proven by its area slice's
  `accepted-gap` disposition, so a gap needs its area's slice. A build's
  digest is checked against the consumer status's recorded digest, not the
  archive listing. An environment whose anchor is already at the admitted
  head is reported `unchanged` without evaluation. Each is local to
  anchors/evaluate.rs.
- |-
  Inherited cells from plans written before this change block. A plan row
  that inherits cells but has no `inherited_probe` or null source digests
  (written before this phase, or planned from the legacy notes-path anchor
  input, which carries no digests) cannot be verified, so that environment
  does not advance until a newer plan supplies them. The planner accepts
  null digests on a certified source for exactly that legacy input; the
  stricter alternative (refuse such plans) is one flag at the schema call
  site. The probe is also required to be minimal (no unreferenced package
  or build) and a kept build's `consumers` is trimmed to probe cells.
- |-
  What the post-merge record treats as fatal. An invalid admission, run
  facts, job listing, or plan writes no record; a missing or invalid slice
  or build status only makes the depending cells and builds `unavailable`
  and the record is still written (the robustness matrix asks bad slices be
  attributed to the environments depending on them). Reused, accepted-gap,
  and known-failure cells take their disposition from the plan, not the
  slice, because nothing executes for them; inherited cells are `proven`
  with the anchor as evidence. Changing either is local to
  post_merge_report.py and its examples.
- |-
  Record failure classes and latency rule. A failed planned build is
  `build-failure` when builder and consumer share an environment and
  `shared-producer-failure` otherwise; real failed tests give
  `test-failure`; a never-started, skipped, or cancelled job gives
  `not-executed`; a green job whose result never reached the slice gives
  `incomplete-publication`; otherwise the failed step's stage decides (lint
  failures count as `test-failure`, there being no separate class). The
  first OS start counts `build (windows-latest)` as a native Windows
  producer, never `build (ubuntu-latest)`, and includes jobs retained from
  earlier attempts. The record carries no request-state field; the
  classifier is a function and CLI for the downstream missing-artifact
  record. The record adds `narrowed`, `detail`, and build `artifact`,
  `job_conclusion`, `source_attempt` beyond the plan's list.
- |-
  A post-merge stale or unavailable retry is described in the operating
  docs as "runs nothing and dispatches no coverage"; the docs do not
  dwell on the admission job turning red, which is what the code does
  (Phase 1 decision). Alternative: document the red admission job as the
  expected signal in docs/topics/ci-cd.md's recovery table. Redoing it is
  one table row.
- |-
  The five new attempt-bound documents (ci_admission, ci_artifact_binding,
  ci_post_merge_record, anchor_certification_outcome, and the existing
  ci_slice_proof) are registered in .github/ci/schemas/README.md in a new
  "Attempt-bound run documents" section rather than in its top table,
  because that table is introduced as the documents defined once in
  schema.py and these are not. Alternative: one combined table. Redoing it
  moves rows within one file.
- |-
  The durable R2 copy of run records under rb/runs/{run_id}/{attempt}/
  and the missing-artifact record are documented as **planned**, owned by
  the OS failure reporting work, with no spec named (docs never name a
  spec). An "error" certification outcome is described as "the next
  scoped request tries again" rather than "rerun ingestion", since a
  rerun of ingestion was not verified to recover it.
- |-
  The client's compatibility table now lists the certification outcome
  (outcome.json, which `anchors certify` writes) but not the post-merge
  run record, which only the Python scripts write and read. Phase 4 asked
  for this to be decided. Listing both would advertise a document the
  client cannot read; listing neither leaves out a document the client
  produces, while the decision and compatibility documents it also
  writes are already listed. Reversing it means removing one entry in
  evidence-client/lib/src/contracts.rs, the new generations test, and
  the sentence under the schemas README's attempt-bound table.
completed_phase: 5
source_files_during_phase_2:
- .github/workflows/ci.yml
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci-infra-retry.yml
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/run_records.rs
- evidence-client/lib/tests/l1/hosted.rs
- scripts/Cargo.toml
- scripts/ci/affected_scope.py
- scripts/ci/artifact_binding.py
- scripts/ci/artifacts/produce.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/artifacts/publish.cjs
- scripts/ci/artifacts/publish.test.cjs
- scripts/ci/post_merge_report.py
- scripts/ci/runner_loss.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_artifact_binding.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_runner_loss.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_2:
- docs/topics/ci-cd.md
- .github/ci/README.md
- evidence-client/docs/hosted.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_3:
- .github/workflows/ci.yml
- .github/workflows/evidence-ingest.yml
- .github/ci/schemas/contract.json
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/certify_attempt.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/replay.rs
- scripts/ci/affected_scope.py
- scripts/ci/artifact_binding.py
- scripts/ci/post_merge_report.py
- scripts/ci/reuse_validation.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/fixtures/run-records/plan-push-full.json
- scripts/ci/fixtures/run-records/plan-push-inherited.json
- scripts/ci/fixtures/run-records/plan-push-mixed.json
- scripts/ci/fixtures/run-records/post-merge-record-v1.json
- scripts/ci/fixtures/run-records/slice-mixed-alpha/ci-results-alpha.json
- scripts/ci/fixtures/run-records/slice-mixed-alpha/coverage-proof.json
- scripts/ci/fixtures/run-records/replay/accepted-cells.json
- scripts/ci/fixtures/run-records/replay/resolved-plan.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-delayed-admission.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-lost-runner-retry.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-partial-rerun.json
- scripts/ci/fixtures/run-records/replay/delayed-admission/
- scripts/ci/fixtures/run-records/replay/lost-runner-retry/
- scripts/ci/fixtures/run-records/replay/partial-rerun/
- scripts/ci/fixtures/run-records/replay/pre-post-race/
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_3:
- evidence-client/docs/cli.md
- docs/topics/ci-cd.md
- .github/ci/README.md
docs_created_during_phase_3:
- scripts/ci/fixtures/run-records/replay/README.md
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_4:
- .github/workflows/evidence-store-demo.yml
docs_updated_during_phase_4:
- CLAUDE.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- docs/topics/ci-cd.md
- docs/cicd/evidence.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/schema-versions.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/README.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/os/SKILL.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/os/ci-runners.md
- .claude/skills/os/wsl.md
source_files_during_phase_5:
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/tests/l1/generations.rs
docs_updated_during_phase_5:
- .github/ci/schemas/README.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5: []
source_code:
- evidence-client/lib/src/run_records.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/document.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/cli/src/actions.rs
- evidence-client/lib/tests/l1/run_records.rs
- evidence-client/lib/tests/l1/common/stub_forge.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/tests/fixtures/run-records/binding-v1.json
- evidence-client/tests/fixtures/run-records/attempt-jobs-page.json
- scripts/Cargo.toml
- scripts/ci-rollup.rs
- scripts/ci-rollup-tests.rs
- scripts/ci/affected_scope.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/local_evidence.py
- scripts/ci/post_merge_report.py
- scripts/ci/test_post_merge_report.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/ci/test_local_evidence.py
- scripts/ci/fixtures/run-records/admission-v1.json
- scripts/ci/fixtures/seed/schedule-windows-wsl2-projection.json
- .github/ci/schemas/contract.json
- justfile
- .github/workflows/ci.yml
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci-infra-retry.yml
- scripts/ci/artifact_binding.py
- scripts/ci/artifacts/produce.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/artifacts/publish.cjs
- scripts/ci/artifacts/publish.test.cjs
- scripts/ci/runner_loss.py
- scripts/ci/test_artifact_binding.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_runner_loss.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- .github/workflows/evidence-ingest.yml
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/cli/src/maintenance.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/certify_attempt.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/replay.rs
- scripts/ci/reuse_validation.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/fixtures/run-records/plan-push-full.json
- scripts/ci/fixtures/run-records/plan-push-inherited.json
- scripts/ci/fixtures/run-records/plan-push-mixed.json
- scripts/ci/fixtures/run-records/post-merge-record-v1.json
- scripts/ci/fixtures/run-records/slice-mixed-alpha/ci-results-alpha.json
- scripts/ci/fixtures/run-records/slice-mixed-alpha/coverage-proof.json
- scripts/ci/fixtures/run-records/replay/accepted-cells.json
- scripts/ci/fixtures/run-records/replay/resolved-plan.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-delayed-admission.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-lost-runner-retry.json
- scripts/ci/fixtures/run-records/replay/post-merge-record-partial-rerun.json
- scripts/ci/fixtures/run-records/replay/delayed-admission/
- scripts/ci/fixtures/run-records/replay/lost-runner-retry/
- scripts/ci/fixtures/run-records/replay/partial-rerun/
- scripts/ci/fixtures/run-records/replay/pre-post-race/
- .github/workflows/evidence-store-demo.yml
documentation:
- evidence-client/docs/cli.md
- evidence-client/docs/qualification.md
- docs/cicd/schema-versions.md
- docs/cicd/release-planning.md
- docs/topics/ci-cd.md
- .github/ci/schemas/README.md
- .claude/skills/rust-devops/ci-cd.md
- .github/ci/README.md
- evidence-client/docs/hosted.md
- scripts/ci/fixtures/run-records/replay/README.md
- CLAUDE.md
- docs/cicd/evidence.md
- docs/cicd/evidence-ingestion.md
- evidence-client/docs/anchors.md
- evidence-client/README.md
- .claude/skills/os/SKILL.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/os/ci-runners.md
- .claude/skills/os/wsl.md
phase_result:
  phase: 5
  status: complete
  checks:
  - command: just test (evidence-client)
    outcome: passed
    evidence: 813 passed, 1 skipped, none at or above 5.0s
  - command: just lint (evidence-client)
    outcome: passed
    evidence: clippy clean for evidence-client and evidence-client-cli
  - command: just test repo-deps
    outcome: passed
    evidence: 1151 passed, 1 skipped, none at or above 5.0s
  - command: just test test-toolkit
    outcome: passed
    evidence: 582 passed, 4 skipped, none at or above 5.0s
  - command: python3 scripts/ci/test_*.py (11 suites)
    outcome: passed
    evidence: affected_scope 565, resolved_plan 130, schema 224, evidence_reuse 180, seed 39, runner_loss 94, post_merge_report 70, artifact_binding 18, ci_local 131, reuse_validation 53, local_evidence 37; all OK
  - command: cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts
    outcome: passed
    evidence: 284 passed
  - command: cargo nextest run --locked -p repo-deps --bin ci-rollup
    outcome: passed
    evidence: 430 passed
  - command: actionlint, contract regeneration, git diff --check
    outcome: passed
    evidence: only pre-existing SC2153 infos; contract.json byte-identical; diff-check clean outside an unrelated patch file
implemented: true
---

# Implementation Log for 2026-11-06-merge-triggered-os-runs (5 phases)

## Phase 1

### Starting state

- The working tree already carried the uncommitted changes of
  `2026-10-06-archive-guard-full-tree` (85 paths), which moved the resolved
  plan to versions 10 (default) and 11 (reporting). This phase's files are
  tracked separately in the frontmatter lists; the pre-existing changes are
  not part of this phase.
- The plan's Rule 7 was written when version 7 was current and names
  "version 8". The `known-failure` cell state it introduces already exists
  (version 8, carried by 10 and 11), produced by the live
  `--failure-decision` overlay from the evidence client's `known_failures`.
  This phase extends that state with the typed `blocking_evidence` field.
- Evidence authority on main reads `paused`, so no R2 path runs in CI yet.

### What was built

Four slices ran as parallel subagents (Record contracts; Resolve dispositions;
Select seed scope; Resolve plan states followed by Emit slice proof in one
agent, because both edit `ci-rollup.rs`). The phase gates ran afterward with
no subagent running.

#### Record contracts (Rules 8–10)

New module `evidence_client::run_records` (`evidence-client/lib/src/run_records.rs`),
the Python contract `scripts/ci/post_merge_report.py`, and a reusable stub
forge (`evidence-client/lib/tests/l1/common/stub_forge.rs`) over the existing
in-memory `ObjectStore`.

**Admission v1** — `admission.json` in logical artifact `ci-admission`,
physical `ci-admission-<attempt>` (`run_records::attempt_artifact`). Closed
field set, unknown fields refused, `kind` then `schema_version` checked
before any field, every problem located as `<source>: /pointer: code: …`:

| Field | Rule |
|---|---|
| `kind` | `ci_admission` |
| `schema_version` | `1` |
| `repository` | `owner/name` |
| `repository_id`, `run_id`, `attempt` | positive integer (boolean/float refused) |
| `workflow_path` | `.github/workflows/ci.yml` |
| `event` | `push` or `workflow_dispatch` |
| `mode` | `push` or `recheck`, paired push↔push, workflow_dispatch↔recheck |
| `triggering_head`, `admitted_head` | 40 lowercase hex |
| `admitted_at` | UTC RFC 3339 with `Z`; the writer emits whole seconds |

`Admission::check_run` binds it to the exact attempt's GitHub run facts
(repository and head repository IDs, no fork, workflow path, `main`,
event, run ID, attempt, `triggering_head == head_sha`).
`verify_admission` then requires plan head = admitted head and, through
`hosted.rs::tested_head`, trigger ≤ admitted ≤ GitHub's verified main tip
with the GitHub tree matching. `read_admission` selects, downloads, parses,
and verifies in one call. Python: `build_admission`, `read_admission`
(`schema.loads_strict`), `bind_admission` returning the trusted admitted
head, and the CLI `post_merge_report.py admission write|head` that the retry
shell will call before its POST in Phase 2. Both suites read the shared
fixture `scripts/ci/fixtures/run-records/admission-v1.json`.

**Artifact binding v1** — `binding.json` sibling member: `kind:
ci_artifact_binding`, `schema_version: 1`, `run_id`, `source_attempt`,
`admitted_head`, `plan_sha256` (64 hex), `artifact` (logical name),
`area` (string or explicit null; absent refused), `producer_job_id`
(positive int or explicit null; absent refused), `members` (nonempty
name → SHA-256, never listing `binding.json`). `check_members` requires
every listed member present with its digest and refuses any unlisted JSON
member. `bound_members` checks the expected `{run_id, source_attempt,
admitted_head, plan_sha256, artifact}`.

**Exact-attempt selection** — new `RunArtifacts::attempt_jobs_page` for
GitHub's `GET /actions/runs/{run}/attempts/{attempt}/jobs` (real
implementation in `evidence-client/cli/src/actions.rs`), parsed into
`JobFacts` with nullable `conclusion`, `started_at`, `completed_at`,
`html_url` (present-but-null allowed, absent refused).
`select_artifact` picks `<logical>-<k>` where k is the producing job's
`run_attempt` in attempt N's job list: k = N is `Current`, k < N is
`Retained` (caller must validate its binding), and a missing, duplicated,
expired, foreign, or newer-than-k candidate is `Unavailable`. A job that
reran in attempt N never falls back to an older upload.

Both kinds are registered in `contracts::INTRODUCED`, so they appear in
`evidence-client compatibility`. **Handed to Phase 4:** add
`ci_admission` 1 and `ci_artifact_binding` 1 rows to
`docs/cicd/schema-versions.md`; nothing writes `binding.json` in production
until Phase 2.

#### Resolve dispositions (Rule 5)

`evidence_client::qualification::{BlockingKind, EvidenceReference,
BlockingEvidence}` and a `blocking_evidence` map on `Resolution` and
`VerificationResult`, populated at the resolver's existing failure and
conflict branches, from per-plan-key survivors (after input identity and
whole/narrowed matching), references unique by `(identifier, source)` in
survivor order with full identifiers. `source` reuses the accepted entry's
`evidence.ref` construction: `refs/notes/ci-local/<env>` (note),
`r2:<index_key>#<id>` (record), `inbox:<ref>@<commit>#<id>` (inbox),
`r2:<key>` (legacy). Lint/check command cells cite their command survivors'
locators (new `CommandDecision::survivors`); a check that compiles
dependents never qualifies its own command evidence for scheduling, so it
always executes, and a failed L1 is keyed only to the L1 cell. `finish`
keeps an entry only while the cell's blocker equals its reason, so churn,
integrity problems, and advisory cells drop it.

The decision document stays version 1: each `cells[]` entry gains
`blocking_evidence` (object or `null`) and the document gains a top-level
sorted, unique `blocking_evidence` array of `{package, environment, gate,
kind, reason, references}`. `blocked`, `accepted`, and `known_failures`
are byte-identical to before (tested). The frozen notes verifier gains
`local_evidence.blocking_dispositions(...)` and the opt-in
`verify --cells --blocking-evidence FILE`; default stdout, `--rejections`,
and `blocking_evidence()` are unchanged.

#### Select seed scope (Rule 15)

Repeatable `affected_scope.py --environment NAME`, requiring `--all
--resolved-plan` and refused with `--event`, `--all-environments`,
`--proven-event`, `--anchors`, `--artifact-repo`, `--release-packages-file`,
`--release-comparison`, `--apply-to`, `--accepted-cells`,
`--accepted-environment`, `--evidence-rejections`, `--deleted`,
`--renamed-from`, or a file list. Unknown and repeated names are refused
before a plan is written. The explicit set replaces the event split in
`schedule_environments`; `producing_environments` then adds the cell-less
`ubuntu-latest` producer for WSL2 unchanged. The plan records no `event`
(as plain `--all` already does). `seed.py::resolve_plan` now passes
`--environment windows-latest --environment wsl2-ubuntu`; seed help and
the root `ci-seed` recipe comment no longer name the nightly. The frozen
comparison fixture `scripts/ci/fixtures/seed/schedule-windows-wsl2-projection.json`
was generated before the change from a synthetic workspace using the
former schedule table, because the live table no longer names `schedule`.

#### Resolve plan states (Rules 6–7)

`affected_scope.py --apply-to … --blocking-evidence FILE` (refused without
`--apply-to` and together with the live `--failure-decision`, which stays
until Phase 2 switches the caller). The strict reader
`read_blocking_evidence` refuses unsorted or duplicate keys, unknown
members, cells absent from the plan, and an entry whose cell is also an
accepted pass; all field shapes go through one shared validator
`schema.blocking_evidence_problems`. Overlay: on a reusable pending or
prohibited cell, `failure` → `state: known-failure`, `execution: omit`,
`origin: local`, `failure_reason` = reason, `blocking_evidence`;
`conflict` → the cell keeps executing and carries the field (a prohibited
cell stays prohibited). A known failure carries exactly one proof form:
the legacy `evidence` locator or a failure-kind `blocking_evidence`. Gaps,
reused, and non-reusable cells are untouched. Builds, rows, and outcome
fields are recomputed; audit routing (`scheduled_areas`, area rows) comes
from package gates and is preserved for an area of only known failures
(tested). `ci-rollup` projects a typed known failure as the existing
off-run `FAIL` (`cell-failed`), citing `references[0].source` with the
reason, owing no completion, and not excusable by a skip baseline; a
conflict adds a context line and still needs its producer's result.

#### Emit slice proof (Rule 11, proof part)

`ci-rollup rollup --out FILE` also writes `coverage-proof.json` beside the
result, after the result and before the verdict is enforced, so it exists
when the verdict fails: `{kind: ci_slice_proof, schema_version: 1, cells:
[{package, environment, gate, disposition, findings}], global_findings}`.
Dispositions: `proven`, `proven-narrowed`, `failed`, `missing`,
`accepted-gap`, `skipped-excused`, `nothing-to-run`, `unproved`; only
`proven` claims the whole cell. Findings are the verdict's own rule codes
(`completion-unproven`, `cell-failed`, `policy-gap-expired`, …); codes no
plan cell owns, plus `baseline-unreadable` and `plan-absent`, go to
`global_findings`, which invalidate the slice. The rollup gained optional
`--baseline` (default `.github/ci/ci-baseline.toml`) and `--today` inputs
so the proof uses the verdict's skip judgment. `ci-results.json` stays at
version 5 with unchanged serialization. **Phase 2** must add
`coverage-proof.json` to the slice upload in `_area-ci.yml`.

### Requirement-to-test mapping

| Requirement | Tests |
|---|---|
| Admission v1 loader, shapes, version-first, duplicate/trailing, GitHub binding, ancestry | `evidence-client` `run_records::` (24 tests); `scripts/ci/test_post_merge_report.py` (14 tests) |
| Binding v1 loader and member check | `run_records::` binding cases |
| Exact-attempt selection (current, retained, rerun-stale, ambiguous, newer upload) | `run_records::` selection cases |
| Typed failure/conflict, ordered retry, descendant pass, stale inputs, narrowed, unavailable inbox, duplicate observation, L1 never blocks check, command survivors | `qualification::blocking_*` (9), `inbox::a_failure_in_an_inbox_that_changes_every_round_is_unavailable_and_blocks_nothing_typed` plus two extended inbox tests |
| Decision document shape and legacy projections unchanged | `readers::the_decision_document_carries_typed_blocking_evidence_beside_the_legacy_projections` |
| Notes verifier opt-in output | `test_local_evidence.BlockingDispositionTests` (5) |
| Seed selector, refusals, frozen schedule comparison | `test_affected_scope.SeedEnvironmentSelectionTests` (8); `test_seed.PlanSelectionTests` (2 new/rewritten) |
| Overlay semantics, audit routing, build pruning, conflict, empty array, idempotence, reader matrix, CLI | `test_affected_scope.BlockingEvidenceOverlayTests` (7) |
| Plan field validation and historical 7/8/9 refusal of the new field | `test_schema.BlockingEvidenceValidationTests` (4) |
| Rollup FAIL for test and command cells, no completion owed, baseline cannot excuse, malformed refused, conflict context | `ci-rollup` `a_typed_known_failure_rolls_up_failed_and_owes_no_producer`, `a_skip_baseline_cannot_excuse_a_typed_known_failure`, `blocking_evidence_its_cell_cannot_carry_is_refused`, `a_null_disposition_and_a_doubly_proven_known_failure_are_refused`, `a_conflict_cell_still_executes_and_shows_its_context` |
| Slice proof dispositions and findings | `ci-rollup` `the_proof_marks_a_proven_cell_and_is_a_strict_round_trip`, `the_proof_is_written_when_the_verdict_fails_on_a_missing_completion`, `unexpected_evidence_invalidates_the_slice_globally`, `a_genuine_failure_is_failed`, `a_narrowed_l1_never_claims_the_whole_cell`, `a_gap_is_accepted_only_while_unexpired`, `exact_skip_exceptions_are_projected_from_the_skip_rules`, `the_proof_cannot_vouch_without_its_baseline` |

Fixture proof only (needs post-merge observation later): none of this phase's
behavior runs in CI yet; Phase 2 wires the overlay, admission, and proof
upload.

### Gates (run once, after every slice merged, no subagent running)

- `cd evidence-client && just lint`: clean.
- `cd evidence-client && just test`: 779 passed, 1 skipped, none at or
  above 5.0 s.
- `just check-tier-coverage evidence-client`: 0 stranded.
- `just test repo-deps` (root): 1151 passed, 1 skipped, none at or above
  5.0 s (includes `ci-rollup` and `ci-push`, the evidence client's
  dependents in this repository).
- `cargo clippy --locked -p repo-deps --all-targets -- -D warnings`: clean.
- Python companion suites: `test_post_merge_report` 14 OK, `test_seed` 39
  OK, `test_schema` 219 OK, `test_local_evidence` 37 OK,
  `test_resolved_plan` 130 OK, `test_evidence_reuse` 180 OK,
  `test_completion` 76 OK, `test_affected_scope` 553 run with 1 failure:
  `SuiteOwnershipRegistryTests.test_every_registered_suite_has_exactly_one_owner`,
  because the new `test_post_merge_report.py` suite was registered without
  adding it to that test's expected-owner table. Added it; the class reran
  alone with 13 OK. The rest of the suite had already passed, and the
  13-minute run was not repeated for a one-line table entry.
- Scope calculator over the working tree: `packages` = darkmatter,
  evidence-client, evidence-client-cli, repo-deps, test-toolkit;
  `change_class` = package. darkmatter and test-toolkit come only from the
  pre-existing archive-guard changes; gates were not skippable.
- No cross-OS run: the changes are JSON contracts, planner logic, and
  in-memory tests with no path, process, or `cfg` code. CI covers the
  other OSes.

### Drift fixed

- `.claude/skills/rust-devops/ci-cd.md` said "canonical v8 plan"; it now
  names versions 10/11 and the `--blocking-evidence` overlay.
## Phase 2

### Starting state

- Phase 1 is uncommitted in the working tree, beside the unrelated
  `2026-10-06-archive-guard-full-tree` changes. This phase's own files were
  identified by snapshotting the tree's file hashes before any edit.
- Already true before this phase (delivered by the R2 evidence feature): the
  shared `ci-post-merge` queue group without cancellation, the
  `mode: recheck|full` dispatch input, the admission step that reads main's
  tip, promotion before anchors, and `evidence-client anchors read`. The
  environment table already had no `schedule` entry and `ci.yml` no
  `schedule:` trigger, so "remove the schedule from the table" needed no edit.
- Evidence authority on main reads `paused`. Under this phase's Rule 3 a
  scoped run with an unavailable authority plans every push environment in
  full (coded `policy-uncertified`), so until R2 is active every push to
  main and every re-check runs the full gated workspace on all four
  environments. That is the plan's rule, not a choice made here; it is the
  cost of never covering a replaced request with one push's diff.

### Wire scoped lane (`ci.yml`, Rules 1–4)

- `validation` is now `Admit CI request`, with outputs `head`, `mode`
  (`pull_request`, `push`, `recheck`, `full`), `authority`, and
  `admission_attempt`; the `reuse` step, its outputs, and the 100-minute
  wait are gone, and `pull-requests: read` was dropped (nothing reads it).
  A step named exactly `mode-full` succeeds only for a full dispatch; the
  retry workflow reads it from the exact attempt's job facts.
- A re-check dispatched on another ref now runs the admission job and fails
  it with a diagnostic directing the caller to main (previously the job was
  skipped and the run did nothing). The concurrency expression is unchanged.
- Scoped admission: a sparse checkout of `scripts/ci` at the workflow's own
  revision, main's tip from the Git ref API, `post_merge_report.py admission
  write`, and the upload of `ci-admission-<attempt>` (90 days), all before
  the full checkout and the authority read. On attempt > 1 the job downloads
  `ci-admission-1`, binds it to `/actions/runs/{id}/attempts/1`, and runs
  only while its admitted head is main's tip (`admission recheck`); a stale
  or unavailable original fails the job with a coded diagnostic and no head,
  so scope is skipped and nothing dispatches.
- `promote` routes on mode and now recovers recent runs' artifacts
  (`hosted ingest --recent 20`) on both scoped modes, not only re-checks.
- `scope`: both scoped modes plan as `--event push` from a zero base.
  `r2` reads `evidence-client anchors read --event push`; a failed read
  becomes `--full-recovery-anchors api-failure`, and every other authority
  `--full-recovery-anchors policy-uncertified` (new planner flag, below).
  The receipt (`scope-verify`) path serves ordinary pull requests only. The
  Git-note nightly anchors, the in-scope note recovery, `--proven-event`,
  `PROVEN_BY_PULL_REQUEST`, the PR validation receipt upload, and the
  `coverage_environments` output are removed.
- Typed overlay: on a scoped request the r2 path writes the decision's
  top-level `blocking_evidence` to `blocking-evidence.json` and the notes
  path asks `local_evidence.py verify --cells --blocking-evidence`; either
  way `--blocking-evidence` replaces `--failure-decision` and is always
  passed (empty included), so the overlay always runs. Pull requests pass
  none. A pinned client whose decision has no `blocking_evidence` key gets an
  empty list and a warning (its failures execute again); a present non-list
  value is a verifier failure.
- Scoped plan/policy artifacts are `ci-resolved-plan-<attempt>` /
  `ci-scope-<attempt>`, published as `scope` outputs `plan_artifact`,
  `scope_artifact`, `attempt_bound`, and read by `release-guard`, `build`,
  `area-ci`, and `ci-reporting`. Pull requests and full dispatches keep the
  historical names.
- `certify-nightly` and the "earlier nightlies" note publication step are
  deleted; `publish-observations` keeps publishing the run's own notes on
  push and re-check. `permission-scope` lost its `REUSED` bypass and still
  compares the event's own base and head with the base commit's checker.
- `ci-reporting` lost the reused-PR mode (two modes now) and reads only each
  area's `ci-results-<slug>.json`, keeping the newest attempt's slice per area.

### Planner: full-recovery anchor rows (Rule 3)

`affected_scope.py --full-recovery-anchors REASON` synthesizes one row per
environment the `--event` schedules, built from
`schema.ANCHOR_INPUT_ENTRY_FIELDS` (`mode: full`, `source.kind: none`, null
anchor, source identifiers, and covered cells), validated by the same
`coverage_anchor_groups` path as `--anchors`, so the plan carries
`coverage_anchors` and `required_cells`. REASON must be a `(full, none)`
reason; `--event` is required; it is refused with `--anchors`, a file list,
`--environment`, and the other inputs `--anchors` refuses, before anything is
written. A plan from it is byte-identical to one from an `--anchors` file
carrying the same rows (in-process and through the CLI).

### Bind reusable outputs (Rule 9, the Rule 11 proof upload)

- `_area-ci.yml`, `_package-ci.yml`, `_wsl-ci.yml` take `plan-artifact`
  (default `ci-resolved-plan`), `scope-artifact` (default `ci-scope`), and
  `attempt-bound` (default false); every plan/policy download uses them and
  the download paths are unchanged, so PR and full runs are unchanged.
- The area slice is staged with `coverage-proof.json` in every mode. When
  attempt-bound it is `ci-results-<slug>-<attempt>` and carries
  `binding.json` (area, admitted head, exact plan SHA-256, producer job ID).
- `status-*` and `build-status-*` artifacts carry a sibling `binding.json` on
  scoped runs (`area: null` for status, which has no area input). Build
  archives are not renamed; their build status binds their digest.
- New `scripts/ci/artifact_binding.py` (`write`, `verify`) mirrors the Rust
  `Binding` rules. On a scoped rerun (attempt > 1) the coverage audit fetches
  the exact-attempt jobs listing and removes every `status-*` /
  `build-status-*` directory whose binding does not name a listed job whose
  `run_attempt` equals the binding's source attempt, so a stale result
  cannot fill a missing current one; the rollup then reports MISSING.
- The producer job ID is read as `fromJSON(toJSON(job)).check_run_id`,
  because the pinned actionlint (v1.6.23) does not know `job.check_run_id`.
  An absent value binds a null producer, accepted only for the attempt being
  verified.
- `hosted.rs::plan_of`: a main run that lists no `ci-resolved-plan` but lists
  `ci-resolved-plan-<k>` selects the plan uploaded in the attempt where
  `Choose required work` last ran (`run_records::select_artifact` over the
  exact-attempt jobs). An unavailable selection is a rejection, never another
  attempt's plan; a jobs-listing failure is transient. `collect_run`, and so
  ingestion and `anchors certify`, read scoped plans.

### Fence runner retries (Rule 10)

- `runner_loss.py decide --event EVENT` routes: pull requests and dispatches
  whose admission job shows `mode-full` = `success` → `rerun-failed-jobs`;
  scoped runs → read `ci-admission-<k>` (k from the admission job's
  `run_attempt`), bind it to `/attempts/{k}`, take the admitted head;
  a dispatch with missing or ambiguous mode evidence, any other event
  (including historical `schedule`), and an unreadable admission decline.
- The workflow reads main's tip immediately before the POST, runs
  `runner_loss.py fence`, and POSTs `/actions/jobs/{admission_job_id}/rerun`
  only while the tip equals the admitted head. A stale head is reported in the
  step summary and not retried.
- `post_merge_report.py admission recheck` (exit 0 admitted head, 3 stale, 1
  unbindable) is the attempt-2 guard `ci.yml`'s admission job calls.
- `Record post-merge observations (advisory)` / `post-merge-record` is
  excluded from retry classification ahead of Phase 3.

### Prove queue contracts

- `ci_workflow_contracts.rs`: 28 tests updated for the new wiring (several
  renamed to their new contract, e.g. `no_ci_job_certifies_coverage_from_git_notes`,
  `the_scoped_lane_admits_then_promotes_then_reads_anchors_then_plans`,
  `no_scoped_request_is_excused_by_a_pull_requests_validation`), and new
  tests for the request-mode routing (including a foreign re-check), the shared
  uncancelled queue, no schedule trigger or table entry, admission upload
  before checkout and authority, the stale/unavailable attempt-2 guard, and
  the retry fence order (tip read, fence, POST). The three that execute the
  workflow shell with stubs are `#[cfg(unix)]`.
- `test_affected_scope.QueueCarryForwardTests`: a real synthetic history
  A0→A3 (A1 manually cancelled, A2 replaced) planned from the anchor at A0
  selects all three changed packages at the admitted tip; the previous-push
  diff alone would select only the last.
- `test_ci_local.WorkflowScopeStepTests` drives the real scope step with
  `MODE`: receipt behavior is now exercised on pull requests, scoped push and
  re-check are proven never to consult a matching receipt, to plan with
  `--full-recovery-anchors policy-uncertified` under notes/paused, and to pass
  `--blocking-evidence` (empty included; a qualifying failure becomes
  `known-failure`); pull requests pass none. The R2 branch of the step
  (anchors read, `api-failure`) is covered by the contract tests' text
  assertions only, not by an executed stub.
- Minimal doc drift fixed so docs do not describe removed behavior:
  `docs/topics/ci-cd.md` (job list, retry routing), `.github/ci/README.md`
  (post-merge lane replaces the PR-reuse section; slice naming),
  `evidence-client/docs/hosted.md` (scoped plan selection),
  `.claude/skills/rust-devops/ci-cd.md`. Phase 4 owns the full rewrite.

### Requirement-to-test mapping

| Requirement | Tests |
|---|---|
| Rule 1 routing, dispatch modes, shared group, foreign re-check refused, no schedule | `the_request_mode_routes_each_event_and_refuses_a_foreign_recheck`, `push_and_main_recheck_share_the_uncancelled_post_merge_queue`, `ci_recheck_and_full_dispatch_have_distinct_admission`, `ci_has_no_schedule_trigger_and_the_table_schedules_no_nightly` |
| Rule 2 admission before checkout/authority, attempt-2 guard, no reuse/wait | `the_admission_is_uploaded_before_the_checkout_and_the_authority_read`, `a_stale_or_unavailable_retry_admits_no_head`, `no_scoped_request_is_excused_by_a_pull_requests_validation`, `test_post_merge_report.RecheckTests` (6) |
| Rule 3 carry-forward, recovery on both modes, full-recovery rows | `FullRecoveryAnchorTests` (6), `QueueCarryForwardTests` (2), `the_scoped_lane_admits_then_promotes_then_reads_anchors_then_plans`, `the_scoped_request_plans_from_per_environment_anchors_and_never_a_single_base`, `test_ci_local` scoped-request cases |
| Rules 5–6 typed overlay on scoped requests only | `the_evidence_verifier_runs_for_scoped_requests_and_skips_full_dispatch`, `test_ci_local` blocking-evidence cases (4) |
| Rule 9 attempt-bound names, bindings, retained-producer check, scoped plan in `collect_run` | `test_artifact_binding` (18), `produce/publish.test.cjs` (3 new), evidence-client `hosted::` (5 new), `the_resolved_plan_is_uploaded_for_review`, `every_selected_area_owns_an_always_coverage_audit`, `a_coverage_blocked_area_still_publishes_its_result_slice`, `WorkflowContractTests` |
| Rule 10 retry routing and fence | `test_runner_loss` `ScopedRetryTests`, `UnscopedRetryTests`, `FenceCliTests` (20 new), `the_lost_runner_retry_fences_a_scoped_rerun_on_mains_tip` |

Fixture proof only (needs post-merge observation): GitHub's actual
`job.check_run_id` value equalling the REST job ID; whether a selective
admission-job rerun enters the concurrency group as expected; real artifact
listings across attempts.

### Gates (run after every slice merged, no subagent running)

- `cd evidence-client && just lint`: clean. `just test`: 784 passed, 1
  skipped, none at or above 5.0 s. `just check-tier-coverage
  evidence-client`: 0 stranded.
- `just test repo-deps`: 1151 passed, 1 skipped, none slow.
  `just test test-toolkit`: 577 passed, 4 skipped, none slow (includes
  `ci_workflow_contracts`, 279 tests). `cargo clippy --locked -p repo-deps
  -p test-toolkit --all-targets -- -D warnings`: clean.
- Python companion suites: `test_post_merge_report` 20, `test_artifact_binding`
  18, `test_runner_loss` 94, `test_seed` 39, `test_schema` 219,
  `test_local_evidence` 37, `test_resolved_plan` 130, `test_evidence_reuse`
  180, `test_reuse_validation` 52, `test_hosted_observations` 44,
  `test_evidence_cutover` 10, `test_permission_scope` 21, `test_completion`
  76, all OK. `test_ci_local` failed 33 `WorkflowScopeStepTests` against the
  new scope step; after the harness update it ran 131 OK.
  `test_affected_scope` ran 561 twice with one failure,
  `WorkflowContractTests.test_area_rollup_download_unions_current_and_run_wide_artifacts`
  (it pinned the literal `ci-scope`/`ci-resolved-plan` download names); fixed
  and rerun alone OK. The 15-minute suite was not run a third time for that
  one-assertion change.
- `node --test scripts/ci/artifacts/*.test.cjs`: 18 passed.
- `~/go/bin/actionlint .github/workflows/*.yml`: only pre-existing findings
  (`macos-15` label in distribute-binaries.yml, SC2043 in fuzz-nightly.yml,
  two SC2153 infos in `_package-ci.yml`).
- Scope calculator over the working tree: `packages` = darkmatter,
  evidence-client, evidence-client-cli, repo-deps, test-toolkit;
  `change_class` = package. darkmatter comes only from the pre-existing
  archive-guard changes.
- No cross-OS run: the changes are workflow YAML, Python, JS, and a Rust
  artifact-selection branch with no path, process, or `cfg` code. The three
  new `#[cfg(unix)]` contract tests skip on Windows by design. CI covers the
  other OSes.
## Phase 3

### Starting state

- Phases 1–2 are uncommitted in the working tree beside the unrelated
  `2026-10-06-archive-guard-full-tree` changes. This phase's files were
  identified by hashing every dirty path before the first edit and
  comparing afterward.
- Evidence authority on main still reads `paused`; nothing in this phase
  runs in CI until R2 activation. Everything below is fixture proof.

### How the work ran

Three slices ran as parallel foreground subagents with a field contract
fixed up front (record producer; Rust per-environment certification;
planner `inherited_probe` and anchor source digests). The ingestion
workflow (Rule 12) was done directly after the Rust CLI signature existed,
and the replay checkpoint ran as a fourth subagent afterward. The phase
gates ran once, with no subagent running.

### Produce run records (Rules 13–14)

`scripts/ci/post_merge_report.py` gains the `ci_post_merge_record` v1
writer and strict reader (`record write|read`) and a request-state
classifier (`request classify`).

- Record: `kind`, `schema_version: 1`, `admission` (identity and source
  attempt), `github` (run attempt facts), `plan_sha256` and `scope_attempt`
  or a `plan_unavailable_reason` (`scope-not-listed`, `scope-skipped`,
  `scope-cancelled`, `scope-failed`, `scope-incomplete`,
  `plan-artifact-unavailable`), `environments[]` (anchor, reason, source,
  worst-cell `coverage`, counts), `cells[]` (key, `narrowed`, disposition
  `proven|failed|conflict|unproved|unavailable|accepted-gap`, provenance
  `inherited|reused|executed`, failure class `test-failure|build-failure|
  shared-producer-failure|not-executed|incomplete-publication`, real
  `failed_tests` only, source attempt, evidence references, job URL),
  `builds[]` (package, key, artifact, producer, target, profile, stage,
  result, job conclusion and URL, source attempt, affected cells), and
  `latency` (run creation as the observed request time, admission time,
  earliest started native Windows producer or WSL2 execution job,
  excluding the Linux archive producer; push-to-start seconds on pushes,
  null on re-checks; no target).
- An invalid admission, run, job listing, or plan writes no record (located
  error, exit 1); no admission exits 4 with nothing written. A missing or
  invalid slice or build status is recorded as `unavailable` on the cells
  depending on it, and the record is still written.
- Slices are read only from `ci-results-<slug>-<k>` where k is the audit
  job's `run_attempt` in the exact-attempt listing; a retained slice needs a
  valid binding (`artifact_binding.verify_artifact` gained an optional
  logical-name argument because the download directory carries the
  attempt suffix).
- Superseded is reported only with a positively bound replacement
  admission; any other cancelled request is `canceled` with cause
  `unknown`.
- `ci.yml` job `post-merge-record` / `Record post-merge observations
  (advisory)`: scoped modes with an admitted head, `always()`,
  `continue-on-error`, `contents: read` + `actions: read` only, outside
  `ci-gate`, uploads `ci-post-merge-record-<attempt>` for 90 days. Adding
  a 13th top-level job touched five existing contract lists by one entry
  each and the job count in `docs/topics/ci-cd.md`, `.github/ci/README.md`
  and the rust-devops skill (a contract test pins those sentences).
- Changed after the replay (see below): a reused cell takes its observed
  disposition from the plan (`proven`, provenance `reused`), not from its
  area's slice, because nothing ran for it in the attempt. Before, a
  missing slice in that area marked it `unavailable` while certification
  advanced the same environment.

### Evaluate environment proof (Rules 8–11)

New `evidence-client/lib/src/anchors/evaluate.rs`:
`EvidenceClient::validate_attempt` (global validity) then
`certify_attempt` (per environment).

- Global refusal, nothing written: run not completed or cancelled, not a
  same-repository `main` run of `ci.yml`, admission unselectable, invalid
  or unbound, mode not `push`/`recheck`, plan unavailable, admitted head ≠
  plan head, ancestry or tree mismatch. The `ci-gate` conclusion is never
  read.
- Slices, `status-*` and `build-status-*` are selected through their
  binding's `producer_job_id` against the exact-attempt job listing and
  checked against run, source attempt, admitted head, exact plan member
  SHA-256 (the raw uploaded bytes; `Collected` now carries `plan_member`
  and the artifact `listing`) and member digests.
- Per environment: exactly one coverage-anchor row; each `required_cells`
  entry gets one classification — inherited (current anchor pointer
  matches the row's `source.certification_sha256`/`plan_sha256`, run,
  head, and contracts; probe keys equal `inherited_cells`; the durable,
  inbox-free main verifier finds no failure or conflict over the probe),
  executed (slice `proven`, no global findings, producer status success,
  every linked build success with matching digest; reusable cells also
  need a durable pass through `cite_evidence`), reused (durable pass), or
  accepted gap (slice `accepted-gap`). `proven-narrowed` never satisfies a
  whole cell. A Linux shared-archive failure blocks only its consumers.
  Pending inbox evidence is reported unavailable.
- Certification stays v1; `anchors_used` is projected back to the v1 field
  set (no `inherited_probe`, no source digests) in the encoder and in
  `advance_anchor`'s reproducibility check.
- Each environment is attempted independently; a write error is reported
  for that environment and the rest still run.
- CLI: `anchors certify --run-id ID --attempt N --out DIR [--repo .]`
  (active) or `--plan FILE --gate-result RESULT` (legacy, both now
  required); the forms conflict. Writes `DIR/outcome.json`
  (`anchor_certification_outcome` v1) and certification directories,
  appends `scoped_request=true|false` to `GITHUB_OUTPUT`. Exit 0 evaluated,
  1 not a scoped request, 7 unavailable or any environment write error, 2
  usage/credential.
- Removed: `certify_protected_run`, `executed_jobs_passed`,
  `Collected::observed_passes`. `AnchorResolution::anchor_input` now emits
  the two source digests (null on full recovery). `contracts::INTRODUCED`
  gains `ci_slice_proof` 1.

### Planner: `inherited_probe` and source digests (Rule 11, planning side)

- No resolved-plan version bump (Phase 1's decision stands). New optional
  members: `coverage_anchors[].source.certification_sha256` and
  `plan_sha256` (both or neither; null for `none`/`nightly-legacy`; 64 hex
  when non-null) and `coverage_anchors[].inherited_probe` `{packages,
  cells, builds}`, filtered to the final inherited keys after reopening
  and minimal (only referenced packages and builds; a kept build's
  `consumers` trimmed to probe cells). The current planner always writes
  them; full-mode rows get null digests and an empty probe.
- `schema.certification_anchor` projects a row to the v1 `anchors_used`
  shape; frozen certification fixtures are unchanged.
- `contract.json` regenerated (`python3 scripts/ci/schema.py`).

### Protect workflow callers (Rule 12)

`evidence-ingest.yml`:

- `certify` runs on `!cancelled()` (so after a failed or partial
  ingestion), R2 only, `workflow_run` of `.github/workflows/ci.yml` on the
  default branch for `push` or `workflow_dispatch`; `schedule` no longer
  certifies (archived schedule runs are still ingested). It calls
  `anchors certify --run-id "$RUN_ID" --attempt "$RUN_ATTEMPT" --repo .
  --out certifications`, treats exit 1 as a notice, fails on anything
  else, and exposes the client's `scoped_request` as a job output.
- `release` now needs, for a CI run, `needs.certify.outputs.scoped_request
  == 'true'` (whatever coverage was earned), or this workflow's own manual
  recovery after a successful ingestion. A full dispatch, an unadmitted or
  invalid attempt, or a cancelled one no longer reaches release.
- Writer credentials are unchanged (`evidence-operator` holders list
  passes); the record job is outside `ci-gate`.

### Replay mixed attempts (integration checkpoint)

Shared fixtures in `scripts/ci/fixtures/run-records/replay/` (generated by
the real tools; regeneration documented in its README), driven end to end
by `evidence-client/lib/tests/l1/replay.rs` (ingestion through
`collect_run`/`publish_collected`, then `validate_attempt` +
`certify_attempt`, then the stored anchor PUTs per environment) and by
`test_post_merge_report.py` (`ReplayFixtureTests`,
`ReplayExampleRecordTests`, `ReplayRaceTests`):

| Scenario | Attempt 1 | Attempt 2 | Final anchors (env → certifying attempt) |
|---|---|---|---|
| delayed admission (trigger ≠ admitted head) | all four created at the admitted head | — | all → 1; none at the trigger |
| lost-runner retry, head current | ubuntu, macos, wsl2 created; windows blocked (producer status unavailable) | windows created | ubuntu 1, windows 2, macos 1, wsl2 1 |
| push in the pre-POST/admission race | as above | refused globally, nothing ingested or written; `admission recheck` exits 3, `runner_loss.py fence` declines, `record write` exits 4 | ubuntu 1, macos 1, wsl2 1 |
| explicit partial rerun | ubuntu, macos created; windows write error (injected); wsl2 blocked | windows created from alpha's retained outputs; wsl2 blocked — `ci-results-beta-2 is not listed`, the stale `-1` slice refused | ubuntu 1, windows 2, macos 1 |

Example v1 records for downstream consumers:
`post-merge-record-{delayed-admission,lost-runner-retry,partial-rerun}.json`
(none for the race, which writes no record). The replay changed one
`evaluate.rs` diagnostic (names the missing current slice).

**Corrected 2026-11-22 during review 2:** The original entry said duplicate
`observation-*` names were an unfixed ingestion defect outside the plan.
That described the Phase 3 implementation but is no longer true after the
review-1 repair. `collect_run` selects the imported attempt's observation,
resolves its cited report and completion by digest, and qualification
orders verified attempts of the same hosted run. The public-API replay
`a_failed_producer_rerun_certifies_the_later_attempts_pass_and_keeps_the_earlier_failure`
verifies ingestion, Windows certification, retained earlier failure, and
subsequent planning. It passed in review 2's `just test` in
`evidence-client/` (826 passed, 1 skipped, none at or above 5 seconds).

### Fixture proof versus post-merge observation

Fixture proof: every scenario above, the record dispositions and failure
classes, request classification, slice/status/build exact-attempt
selection, per-environment independence including a write error, probe and
digest validation, and the ingestion workflow's exit routing (executed
with stubs). Needs post-merge observation on real GitHub: whether
unsuffixed names (`status-*`, `build-status-*`, `observation-*`) are listed
once per attempt; `job.check_run_id` equalling the REST job ID (slice and
status bindings depend on it); the run-attempt `created_at` on a rerun; real
`started_at`/`steps` of queued, skipped and cancelled jobs; that an
admission-job rerun reruns every dependent; that `workflow_run.path` is
`.github/workflows/ci.yml`; `gh api --paginate` consistency while jobs
change.

### Docs touched outside Phase 4

Only to remove drift: `evidence-client/docs/cli.md` (the certify command
forms, flags, outputs and exit codes), plus the job-count sentences named
above. Phase 4 owns the full rewrite (anchors.md, evidence-ingestion.md,
schema-versions.md rows for `ci_post_merge_record` 1,
`anchor_certification_outcome` 1, `ci_slice_proof` 1, and the new plan
fields).

### Requirement-to-test mapping

| Requirement | Tests |
|---|---|
| Rule 13 record fields, dispositions, failure classes, latency, strict loaders, round trip | `scripts/ci/test_post_merge_report.py` (70 tests; record, request-state, zero-work, writer, replay classes) |
| Rule 14 try-to-report: failure before scope, before build publication, during tests, canceled, superseded vs canceled-unknown, no artifacts | `test_post_merge_report.py` record scenario classes |
| Record job wiring (scoped, `always()`, advisory, read-only, outside `ci-gate`, attempt-bound upload) | `ci_workflow_contracts` `post_merge_record_*` (4 new) |
| Rule 11 per-environment evaluation: mixed Windows/WSL2, two cells in one area, shared archive failure, missing/mismatched slices and builds, narrowed proof, canceled attempt, conflict, pending inbox, zero-work plan, inherited source moved, probe mismatch, retained slice vs rerun, independent write error | `evidence-client` `certify_attempt::` (24), CLI `maintenance::` usage cases |
| Probe and source-digest fields, v1 `anchors_used` projection | `test_schema.AnchorProbeAndDigestTests`, `test_affected_scope.InheritedProbeTests`, `FullRecoveryAnchorTests`, `test_reuse_validation.test_anchors_used_keeps_the_v1_fields_of_a_current_plan`, `anchors::` pinned fallback bytes |
| Rule 12 ingestion routing, partial ingestion, release independence, exit routing | `post_merge_ingestion_certifies_before_it_releases`, `the_certify_step_routes_the_clients_exit_and_keeps_its_verdict` (executed, unix), `release_automation_follows_successful_ci`, writer-holder test |
| Integration replay | `evidence-client` `replay::` (4), `ReplayFixtureTests`, `ReplayExampleRecordTests`, `ReplayRaceTests` |

### Gates (run once after every slice merged, no subagent running)

- `cd evidence-client && just lint`: clean. `just test`: 812 passed, 1
  skipped, none at or above 5.0 s. `just check-tier-coverage
  evidence-client`: 0 stranded.
- `just test test-toolkit`: 582 passed, 4 skipped, none slow (includes the
  whole `ci_workflow_contracts` binary). `just test repo-deps`: 1151
  passed, 1 skipped, none slow. `cargo clippy --locked -p repo-deps -p
  test-toolkit --all-targets -- -D warnings`: clean.
- Python: `test_affected_scope` 565 OK, `test_ci_local` 131 OK,
  `test_post_merge_report` 70, `test_schema` 224, `test_reuse_validation`
  53, `test_artifact_binding` 18, `test_runner_loss` 94,
  `test_resolved_plan` 130, `test_seed` 39, `test_completion` 76,
  `test_evidence_reuse` 180, all OK.
- `actionlint` on `ci.yml` and `evidence-ingest.yml`: clean. `git diff
  --check`: clean.
- Scope calculator over the working tree: `packages` = darkmatter,
  evidence-client, evidence-client-cli, repo-deps, test-toolkit;
  `change_class` = package (darkmatter only from the pre-existing
  archive-guard changes). Gates were not skippable.
- No cross-OS run: the changes are JSON contracts, workflow YAML, Python,
  and in-memory Rust tests with no path, process, or `cfg` code. The new
  executed contract test is `#[cfg(unix)]` like Phase 2's three. CI
  covers the other OSes.
## Phase 4

### Starting state

Phases 1–3 sit uncommitted in the working tree, so the scope calculator
was run on this phase's own file list (below) rather than the whole
`git status`. A snapshot of every doc tree was taken before editing to
identify exactly which files this phase changed.

### How the work ran

Three documentation subagents ran in parallel on disjoint files, each
verifying only with the scoped contract suites; I edited `CLAUDE.md` and
ran the gates once after all three finished.

### Describe recovery

- `CLAUDE.md`: dropped "Notes-mode pushes can still reuse the exact
  successful PR validation" (Phase 2 removed that path); the post-merge
  sentence now says the queue plans from evidence available when scope
  resolves, never waits for the PR run, carries coverage forward from
  each anchor, and certifies each environment on R2; added how to recover
  a superseded or lost request (next push, or a main `mode: recheck`
  dispatch). The compile-coverage example "a push proven by its pull
  request" became "Windows or WSL2 on an ordinary pull request". The
  duration section now dates the push figures as pre-lane, labels the
  nightly figure as history, and says scoped post-merge runs have no
  measured figures yet.
- `docs/topics/ci-cd.md`: new "The post-merge queue" section with a
  request-lifecycle Mermaid diagram; "Request a re-check or a full run"
  (`gh workflow run ci.yml --ref main -f mode=recheck`, `-f mode=full`);
  "Seed Windows and WSL2 Level 1 proof"; "Recover a superseded or lost
  attempt" (table plus the two `ci-infra-retry.yml` routes); "Certify each
  environment" (links `docs/cicd/evidence-ingestion.md`). Stale claims fixed:
  push/schedule observation publishing, automatic `publish --recent`
  recovery, the re-check diagram certifying on "all passed", a PR-proven
  push planning no Linux cells, the three-mode run report, the 08:00 UTC
  correctness nightly, a "separate nightly group", and coverage proof
  upload marked planned although it ships.
- `.github/ci/README.md`: post-merge lane bullets for known failures, the
  record, retries and certification, a command block, a recovery note;
  `events`/`schedule` wording; removed the PR-proven Linux push; two run
  report modes.
- `docs/cicd/evidence.md`: per-environment certification wording and an
  `api-failure` outage bullet.
- Skills: `rust-devops/ci-cd.md` gained a short "Cadence and recovery"
  paragraph (links docs) and lost seven stale nightly/gate statements
  (release after "nightly", certification reading `ci-gate`, one
  `continue-on-error` job where there are now two, ...). `os/ci-runners.md`
  no longer says a push to main cancels the in-flight main run;
  `os/wsl.md` gives both retry routes; `os/ci-evidence.md` describes
  per-environment anchors; `os/SKILL.md` cadence rule.
- `.github/workflows/evidence-store-demo.yml`: its header comment and
  `run_id` input description said "nightly"; the workflow checks no
  event, so the word was dropped (no behavior change).
- Unrelated scheduled workflows (fuzz, sniff-performance, area-drift,
  latest-stable, maintenance-audit) keep their docs.

### Document proof contracts

- `docs/cicd/evidence-ingestion.md`: new top-down Mermaid flow (queue →
  admission → evidence snapshot: recovery, inbox ingest, promotion,
  anchors, verifier → plan → fan-out → slices and `ci-gate` → record →
  ingestion → certify → four independent anchors, plus the
  `scoped_request=true` release call; the inbox step was checked against
  `ci.yml`'s `promote` job). New sections: Certify each environment
  (attempt validation, the four ways a requirement is met, what blocks,
  zero work with an `outcome.json` example, the six outcomes and exit
  codes, conditional writes and per-environment independence, source
  attempts and bindings, older documents), Read the run record (coverage
  labels, provenance, failure classes, ownership: CI owns the immutable
  artifacts; the durable `rb/runs/...` copy and missing-artifact record
  are **planned** for the OS failure reporting work), and The one release
  job (restoring the anchor `release-planning.md` links to). Fixed: plan
  "version 8 or 9" (10/11), only re-check recovering runs, notes
  publishing its own certification, gate-based certification, release
  "even if certification fails".
- `evidence-client/docs/anchors.md`: per-attempt certification
  (`validate_attempt`, `certify_attempt`, `OutcomeKind`, v1 projection,
  older plans), events now include `workflow_dispatch`, whole-run reuse
  marked unused by workflows.
- `evidence-client/docs/cli.md`: `outcome.json` output, `anchors read
  --event` default is `push` (said `schedule`), exit-2 event list, the
  `GITHUB_REPOSITORY` check.
- `evidence-client/README.md`: two overview sentences.
- `docs/cicd/schema-versions.md`: rows for admission, artifact binding,
  post-merge record, certification outcome; coverage proof readers; plan
  10/11 amendment for `inherited_probe` and source digests; certification
  1 unchanged; "Attempt-bound run documents" changelog.
- `.github/ci/schemas/README.md`: both `certify-nightly` mentions removed;
  certification and `coverage_anchors` contract rewritten; new
  "Attempt-bound run documents" section with writer/reader table and an
  admission example; document count, `nightly-anchors` reader, and
  producer-success source corrected.

### Requirement-to-test mapping

Docs only; no behavior changed, so no test was added. The docs are
guarded by existing phrase/cadence contracts, which all ran:
`active_cadence_guidance_agrees_with_the_environment_table` and the
`ci-gate` wording contract (CLAUDE.md, ci-cd.md, README, skills) in
`ci_workflow_contracts`; the schemas README reader in `ci-rollup`; the
darkmatter shipped-markdown schema corpus tests the scope narrowed to.

### Gates (run once, after every subagent finished)

- Scope: `python3 scripts/ci/affected_scope.py <the 16 phase files + plan
  + log>` → `packages` = repo-deps, test-toolkit, darkmatter;
  `change_class` = package. Not skippable. darkmatter is a narrowed cell:
  `shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively`
  and `shipped_markdown_named_type_references_resolve`.
- `just test test-toolkit`: 582 passed, 4 skipped, none ≥ 5.0 s.
- `just test repo-deps`: 1151 passed, 1 skipped, none ≥ 5.0 s.
- darkmatter narrowed filter via `cargo nextest run --locked -p
  darkmatter -E ...`: 2 passed.
- Lint: `cargo clippy --locked -p repo-deps -p test-toolkit --all-targets
  -- -D warnings` clean; `actionlint` on `evidence-store-demo.yml` clean;
  `git diff --check` clean. The root `just lint` orchestrates every area
  and was not run; no Rust source changed.
- Subagent scoped runs (before the gates): `ci_workflow_contracts` 284
  passed (three times), `ci-rollup` 430 passed, `test_schema.py` 224 OK,
  `test_ci_local.py` 131 OK.
- No cross-OS run: no code, path, or `cfg` change.
## Phase 5

### Starting state

Phases 1–4 sit uncommitted in the working tree. Unrelated work shares that
tree, for example a regenerated `features/2026-11-13-r2-evidence/notes-cleanup.patch`.
This phase verified that tree and changed four files: `evidence-client/lib/src/contracts.rs`,
`evidence-client/lib/tests/l1/generations.rs`, `.github/ci/schemas/README.md`, and
this feature's plan and log. No subagent ran; the gates ran once, at the end.

### Run focused suites

All of these ran from the repository root, one at a time:

| Command | Result |
|---|---|
| `python3 scripts/ci/test_affected_scope.py` | 565 OK (903 s) |
| `python3 scripts/ci/test_resolved_plan.py` | 130 OK |
| `python3 scripts/ci/test_schema.py` | 224 OK |
| `python3 scripts/ci/test_evidence_reuse.py` | 180 OK |
| `python3 scripts/ci/test_seed.py` | 39 OK |
| `python3 scripts/ci/test_runner_loss.py` | 94 OK |
| `python3 scripts/ci/test_post_merge_report.py` (the reporter suite) | 70 OK |
| `python3 scripts/ci/test_artifact_binding.py` | 18 OK |
| `python3 scripts/ci/test_ci_local.py` | 131 OK |
| `python3 scripts/ci/test_reuse_validation.py` | 53 OK |
| `python3 scripts/ci/test_local_evidence.py` | 37 OK |
| `cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts` | 284 passed (run before and after the README edit) |
| `cargo nextest run --locked -p repo-deps --bin ci-rollup` | 430 passed (run before and after the README edit) |
| `node --test scripts/ci/artifacts/produce.test.cjs scripts/ci/artifacts/publish.test.cjs` | 18 passed |
| `python3 scripts/ci/schema.py` | `contract.json` rewritten byte-identical (`cmp` clean), so the contract has not drifted |
| `~/go/bin/actionlint` on the seven changed workflows | only the two `SC2153` infos in `_package-ci.yml` (lines 492 and 1898). `HEAD`'s copy has the same two, and they are false positives (`COMPLETION` is set in the step's `env:`) |
| `git diff --check` | clean except `features/2026-11-13-r2-evidence/notes-cleanup.patch`, an unrelated file outside this feature, whose trailing-whitespace lines are the context lines of a stored patch |

All of this used synthetic Git histories, fixture evidence, and stubbed
GitHub and R2 APIs. No CI run was dispatched.

### Audit scope drift

- **Retired callers in `ci.yml`.** None of these remain: the `schedule:`/`cron` trigger,
  `certify-nightly`, `steps.reuse`/`outputs.reuse`, `PROVEN_BY_PULL_REQUEST`,
  `--proven-event`, `REUSED`, `--gate-result`. `ci_workflow_contracts.rs:4597`
  asserts that `PROVEN_BY_PULL_REQUEST` and `--proven-event` are absent. The other
  scheduled workflows (area-drift, fuzz-nightly, rust-latest-stable,
  maintenance-audit, sniff-performance) keep their schedules. The one remaining
  `REUSED` is in `distribute-binaries.yml` and is unrelated.
- **`ci-gate`.** It still folds exactly `validation`, `scope`, `preflight`, `build`,
  `area-ci`, `area-drift`, `permission-scope`, and `release-guard`, through
  `needs.*.result`. It reads no plan or artifact. `post-merge-record`, `ci-reporting`, and
  ingestion are not in its `needs`.
- **Jobs that read a scoped plan or slice.** Every `actions/download-artifact`
  in `ci.yml`, `_area-ci.yml`, `_package-ci.yml`, and `_wsl-ci.yml` names the plan or
  scope through `needs.scope.outputs.{plan,scope}_artifact` or the
  `plan-artifact`/`scope-artifact` workflow inputs. None hard-codes
  `ci-resolved-plan`. The one fixed name, `ci-admission-1`, is attempt 2's read of
  the original admission (Rule 10). That step is `continue-on-error`, and the
  admit step fails closed when the read finds nothing.
- **Plan/schema mirrors and strict loaders.** `contract.json` regenerates
  identically, and `ci-rollup` and the workflow contracts assert against it. The
  admission, binding, slice-proof, and record fixtures are read by both the Python
  suites and the Rust `run_records`/`certify_attempt`/`replay` tests.
- **Compatibility table (handed over by Phase 4).** `contracts::INTRODUCED` did not
  list `anchor_certification_outcome`, the `outcome.json` the client itself
  writes. It now does, built from `anchors::OUTCOME_KIND` and
  `OUTCOME_SCHEMA_VERSION`, so `evidence-client compatibility` advertises it.
  `ci_post_merge_record` stays out because no client code reads or writes it.
  The new test is `generations::the_certification_outcome_the_client_writes_is_advertised`.
  It panics ("anchor_certification_outcome missing") without the change.
  `compatibility::compatibility_prints_the_library_generation_table` covers the
  CLI table through its loop. The schemas README now says which rows the command
  lists.
- **Merging push plans the dependents check again (Phase 4's doc claim).**
  Confirmed by the planner test
  `test_an_unproven_event_plans_exactly_one_linux_dependents_check`: `event=push`
  with no `proven_event` plans one non-reusable `ubuntu-latest` check. Also,
  `ci.yml` no longer passes `--proven-event`. The flag stays on the planner for
  historical tooling only (`test_a_push_its_pull_request_proved_plans_no_dependents_check`).
- **R2 inbox dependency and production pin (observed 2026-11-22).**
  - On `main` at `b3771f58b`, `.github/ci/evidence-authority.json` returns
    `404`, so `python3 scripts/ci/evidence_client.py authority` reads
    `paused`. `activation` reads `{"state":"legacy","reason":"authority-paused","plan_generation":10}`.
  - `main` commits no `.github/ci/evidence-client-pin.json`.
  - This branch carries `evidence-authority.json` = `notes` and no pin. It is 93
    commits ahead of and 24 behind `origin/main`.
  - In `ci.yml`, the inbox read (`evidence-client inbox ingest`, before promotion)
    and earlier-run recovery run only when the activation sets
    `evidence_writes == 'true'`.
  - So in production none of this feature's R2 paths (inbox read,
    generation 11, `anchors certify --run-id`) are live until the R2 rollout lands
    on `main` and a pin is committed. Until then the fixtures are the only
    evidence for them.
- **Spec departures** (each also in `decisions_for_review` from its phase):
  - **Scoped admission-job rerun.** The spec's `ci-infra-retry` section says
    the workflow "reruns failed jobs once". For a scoped run it now POSTs
    `/actions/jobs/{admission_job_id}/rerun`, which reruns admission and every
    dependent job, including ones that had succeeded. The failed-jobs endpoint keeps
    successful outputs and would bypass the admitted-head fence. Pull requests
    and identified full dispatches keep the failed-jobs endpoint.
  - A stale or unverifiable retry fails the admission job; it does not pass with no head.
  - Release is reached only for a validated scoped request
    (`scoped_request=true`). A full dispatch no longer releases.
  - Plan generations 10/11 gained fields in place instead of the "version 8"
    bump.
  - Admission is written after a sparse `scripts/ci` checkout, not "before
    checkout".
- **Corrected 2026-11-22 during review 2:** Duplicate-name ingestion is
  repaired and verified by the failed-then-passing public-API replay above;
  the original statement that it remained open was stale. Live GitHub facts
  listed under Phase 3's "Fixture proof versus post-merge observation"
  still require the planned post-merge observation.

### Prepare review evidence

The example plan and reports are the committed replay fixtures (see
`scripts/ci/fixtures/run-records/replay/README.md`):

- **Mixed Windows/WSL2 coverage with a retained output.** `replay/partial-rerun/`
  and its `post-merge-record-partial-rerun.json`:
  - attempt 1 writes the Linux and macOS anchors, the Windows write fails by
    injection, and WSL2's `beta` L1 fails;
  - attempt 2 certifies Windows from `alpha`'s retained slice, statuses, and
    builds;
  - WSL2 stays blocked, because the stale `ci-results-beta-1` never fills the
    missing `-2` slice.
- **Other replays.** `delayed-admission` writes at the admitted head, never the
  trigger. `lost-runner-retry` reruns admission and writes Windows on attempt 2.
  `pre-post-race` has a stale recheck, writes nothing, and leaves no record.
- **Planner examples.** `plan-push-full.json`, `plan-push-inherited.json`,
  `plan-push-mixed.json`, `post-merge-record-v1.json`, and `admission-v1.json`.
- **Test outputs.** See the table under "Run focused suites" and "Gates".

Post-merge observation recipe. These are observations of default-branch
behavior, made after the review and merge. They are not branch gates.

1. **First ordinary scoped run with Windows or WSL2 work** (after activation is
   `active`). Find the run with
   `gh run list --workflow ci.yml --branch main --event push -L 5`, then
   `gh run download <id> -n ci-admission-1 -n ci-post-merge-record-1`.
   - Check that `triggering_head` ≤ `admitted_head` = `main` at admission.
   - Check that the run's start did not wait for the pull request's run (compare
     `admitted_at` with the pull request run's `updated_at`).
   - Check `latency`: `push_requested_at`, `admitted_at`, and the first native
     Windows or WSL2 `started_at`. Compare them with
     `gh api repos/{owner}/{repo}/actions/runs/<id>/attempts/1/jobs`.
   - Confirm that the unsuffixed `status-*`/`build-status-*` artifacts are listed
     once per attempt, and that `job.check_run_id` equals the REST job ID.
2. **An ordinary mixed-outcome run.** One environment fails and another passes.
   - Read the ingestion run's `coverage-audit-<attempt>/outcome.json`.
   - Confirm that each environment's anchor (`evidence-client anchors read
     --environment <env>`) advanced, or did not, independently, and that a
     blocked environment wrote nothing.
3. **The next genuinely replaced request** (two merges while a run is active).
   - Confirm that GitHub shows one cancelled pending run.
   - Confirm that the surviving run's admission names the newer head.
   - Confirm that the record reports the replaced request's coverage as carried
     forward, not proven.
4. **The first lost-runner retry on `main`.**
   - Confirm that `ci-infra-retry` POSTed the admission job rerun only while `main`
     was still the admitted head.
   - Confirm that every dependent job ran again on attempt 2.

### Requirement-to-test mapping

| Behavior changed this phase | Test |
|---|---|
| `evidence-client compatibility` advertises `anchor_certification_outcome` 1, and does not advertise `ci_post_merge_record` | `evidence-client::l1 generations::the_certification_outcome_the_client_writes_is_advertised` (new); CLI `compatibility::compatibility_prints_the_library_generation_table` (loops over `INTRODUCED`); the written bytes' kind and version are asserted in `certify_attempt` |
| The schemas README's new sentence | its readers: `ci-rollup` (430) and `ci_workflow_contracts` (284) |

No parser or loader changed, so the input robustness matrix does not apply.

### Gates

Run once, after every edit, with nothing else running. The load average was 4.0 on 10 cores.

- Scope: `python3 scripts/ci/affected_scope.py` on the whole working tree selects
  `darkmatter, evidence-client, evidence-client-cli, repo-deps, test-toolkit`
  (`change_class: package`; darkmatter is Phase 4's narrowed doc cell, already run then).
  On this phase's own five files it selects `evidence-client, repo-deps,
  test-toolkit` (`package`). The gates are not skippable.
- `just test` in `evidence-client/`: 813 passed, 1 skipped, none at or above 5.0 s.
- `just lint` in `evidence-client/`: clean (both crates).
- Dependents and README readers: `just test repo-deps` 1151 passed, 1 skipped, and
  `just test test-toolkit` 582 passed, 4 skipped, none at or above 5.0 s in either.
- No cross-OS run: the change adds one constant table entry and a test, with no
  path, process, or `cfg` code.
- Pre-existing, not this feature's: the two actionlint `SC2153` infos, and the
  `git diff --check` hits in the unrelated `notes-cleanup.patch`.
