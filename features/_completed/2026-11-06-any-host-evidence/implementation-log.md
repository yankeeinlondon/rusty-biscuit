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
  At the end of Phase 2, command (lint/check) collections submitted through the Git inbox
  were not yet candidates. Phase 3 completed the inbox command projection; the final
  implementation reads qualifying command proof before ingestion as well as afterward.
  Review correction (2026-11-21): the earlier present-tense statement that only durable
  R2 command records qualify was false for the completed implementation. Verified by
  inbox::an_inbox_command_observation_qualifies_through_the_shared_resolver_before_and_after_ingestion
  in the review's passing evidence-client L1 run.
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
  them. When proof writes are switched on, the verifier refuses cells requiring unrecorded
  runner tools. It cannot detect a user-level Cargo configuration mislabeled as empty, which
  can falsely match the plan. The hook's literal `default` linker instead mismatches the
  plan's `cc` or `link.exe` and refuses otherwise matching tests.
  Review correction (2026-11-21): the earlier statement that unobserved configuration takes
  the conservative direction was incorrect. Verified by reading build_facts and actual_build,
  then running public decide_with probes: `default` is refused on all four fixture environments,
  while an empty recorded configuration matches the empty planned configuration. Observing
  effective configuration and linker settings remains necessary in each producer.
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
- |-
  A client or pin "advertises" a generation only at exactly the required version. A higher
  number does not count, because a generation number names a contract, not a minimum. The
  alternative is "at least this version". That would let a later client that reads only newer
  formats activate the path. Changing it is one comparison in evidence-client's activation
  module, plus its tests.
- |-
  When the authority came from the local offline cache, or the connection dropped between the
  authority read and the pin read, the decision is "legacy" (keep the previous formats, keep
  reuse). It is not "refused" (reuse nothing). The alternative treats an unread pin like an
  unreadable one and refuses credit, which would stop all reuse on a network blip. Changing it is
  one branch of the decision function.
- |-
  When the capability check cannot run in a workflow at all (for example, the installed client
  predates the command), the run falls back to the previous formats and keeps reuse
  ("client-unavailable"). A client that predates the command cannot advertise the new formats.
  The alternative is to refuse credit, which is stricter but would stop reuse at every deployment
  step. Changing it means editing the fallback in scripts/ci/evidence_client.py and its tests.
- |-
  Under a "refused" decision, hosted CI jobs still record evidence in the previous format. Only
  the pre-push hook and cross-check honor "write nothing new". The scope job publishes
  `evidence_writes`, but no producer job reads it yet. In CI, "refused" in practice means the
  branch's pinned client differs from main's. The alternative is a third producer mode ("none")
  in the package and WSL workflows. That means adding the mode to both workflows and passing
  `evidence_writes` through the area workflow.
- |-
  The capability decision is read once per job that resolves a plan, so twice per post-merge
  run: in the promotion job and in the scope job. The plan's wording was "the scope job performs
  the single read". Promotion plans before the scope job exists, so it cannot borrow that answer.
  The alternative is to move the decision into the validation job and pass it to both jobs. That
  is a small workflow change, plus updates to the contract test that counts the reads.
- |-
  The run report's evidence section checks the advisory's plan hash for spelling only. It ties
  the advisory to the plan by the plan head and the exact list of cells. The scope job rewrites
  the plan when it overlays reused evidence, so the hash the verifier recorded is the hash before
  the overlay. The overlay never adds or removes a cell. The alternative is to upload the
  pre-overlay plan bytes with the advisory and compare hashes. That is one more file in the
  artifact and one more check in ci-rollup.
- |-
  The run report never fails because of the evidence flags. A bad authority or reason code
  renders as "invalid-argument", and a bad PR head renders as "unverified". A version 9 plan
  always gets the evidence section, which shows "artifact-missing" when no advisory reached it.
  The alternative is to exit 1 on bad flag values. That changes two small helpers in
  scripts/ci-rollup.rs.
- |-
  A build owner that only runs the fresh-output guard does not save the shared build cache
  (`save-if`), so a tree without the archive tool never seeds it. The job estimate counts only
  guard-only owners as extra jobs, because owners with builds were already not counted. If an
  owner row from an older planner lacks the guard flag, the workflow falls back to the old rule:
  run the guard when schematic-gen is built. Each of these is one line in ci.yml or
  affected_scope.py.
- |-
  Cross-check now reads the capability decision once per run, before planning, and that read
  also supplies the authority. Before, each leg read the authority on its own. The aim is that
  the plan's format and each leg's writes come from one main commit. The pre-push hook prints the
  decision even under notes. When writes are refused it still publishes its scope receipt,
  because scope receipts are outside the cutover. Release admission plans version 8 whenever the
  trusted client's decision cannot be read. Each is a small change in cross-check.sh,
  ci-push/review.rs or release_path.py.
- |-
  The test harness that runs the real CI scope steps now models Actions' step outputs. A later
  step's `${{ steps.<id>.outputs.<key> }}` environment entry gets the earlier step's output, or
  empty when it never wrote one. Without this, every scope-step test broke once the scope step
  began reading the activation step's outputs. The alternative was to inject fixed values for the
  new variables in the harness, which would not test the wiring. The model is about 20 lines in
  workflow_reading.py and test_ci_local.py.
- |-
  A host whose inbox push never reached the remote cannot resubmit that bundle today. The spec
  says such an attempt is kept "for an explicit retry". The submit path, from the prerequisite,
  writes a local attempt marker before pushing. A later retry that finds the ref absent is then
  refused, unless the evidence store has a receipt for the ref's earlier lifetime. The reason is
  that GitHub ref activity cannot tell a push that never landed from one that was ingested and
  deleted. Phase 6 documented this behavior and left the code alone, because it is the
  prerequisite's safety contract and this phase was documentation and rehearsal. The
  alternatives:
  - treat "no ref activity at all" as never landed and allow recreation. The risk is lagging
    activity data, but a re-ingested identical submission merges as an equal duplicate;
  - have the marker record whether the push command returned success.
  Either is a change in evidence-client inbox_transport.rs (Once::create and
  submit_saved_with_recovery) plus its test at lib/tests/l1/inbox.rs:382, and a doc update in
  evidence-client/docs/inbox.md and docs/cicd/evidence.md.
completed_phase: 6
source_files_during_phase_4:
- .github/workflows/_area-ci.yml
- .github/workflows/ci.yml
- evidence-client/cli/src/activation.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/authority.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/main.rs
- scripts/Cargo.toml
- scripts/ci-push.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/mod.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/run.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/artifacts/produce.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/evidence_client.py
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json
- scripts/ci/local_evidence.py
- scripts/ci/release_path.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_seed.py
- scripts/ci/workflow_reading.py
- scripts/cross-check.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_4:
- .github/ci/README.md
- .github/ci/schemas/README.md
- docs/cicd/evidence.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/overview.md
- evidence-client/docs/recording.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_5:
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/lifecycle.rs
- evidence-client/lib/tests/l1/main.rs
docs_updated_during_phase_5: []
docs_created_during_phase_5: []
skills_files_updated_during_phase_5: []
source_files_during_phase_6:
- evidence-client/cli/src/activation.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/qualification/lookup.rs
docs_updated_during_phase_6:
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/overview.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
docs_created_during_phase_6: []
skills_files_updated_during_phase_6:
- .claude/skills/os/SKILL.md
- .claude/skills/os/build-hosts.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/os/windows.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
source_code:
- .github/ci/schemas/contract.json
- .github/workflows/_area-ci.yml
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci.yml
- Cargo.lock
- evidence-client/cli/Cargo.toml
- evidence-client/cli/src/activation.rs
- evidence-client/cli/src/capture.rs
- evidence-client/cli/src/hosted.rs
- evidence-client/cli/src/inbox.rs
- evidence-client/cli/src/main.rs
- evidence-client/cli/src/producers.rs
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/capture.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/hosted.rs
- evidence-client/cli/tests/l1/main.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/attachment.rs
- evidence-client/lib/src/contracts/attempt_proof.rs
- evidence-client/lib/src/contracts/cell_record.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/inbox.rs
- evidence-client/lib/src/inbox/manifest.rs
- evidence-client/lib/src/inbox/payload.rs
- evidence-client/lib/src/inbox_transport.rs
- evidence-client/lib/src/lib.rs
- evidence-client/lib/src/migration/authority.rs
- evidence-client/lib/src/migration/authority/github.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification/advisory.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/inbox.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/environment.rs
- evidence-client/lib/src/qualification/plan/reporting.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording.rs
- evidence-client/lib/src/recording/capture.rs
- evidence-client/lib/src/recording/capture/checkout.rs
- evidence-client/lib/src/recording/capture/session.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/src/release/readiness.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/src/storage/append.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/append.rs
- evidence-client/lib/tests/l1/attempt_proofs.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/execution.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/lifecycle.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/producers.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/recording.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- just/ci-local.just
- justfile
- schemas/ci-evidence.yaml
- scripts/Cargo.toml
- scripts/ci-plan-tests.rs
- scripts/ci-push.rs
- scripts/ci-push/bucket.rs
- scripts/ci-push/capture.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/host.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/json.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/review.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/bucket.rs
- scripts/ci-push/tests/capture.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/mod.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-push/tests/parity.rs
- scripts/ci-push/tests/run.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/artifacts/produce.cjs
- scripts/ci/artifacts/produce.test.cjs
- scripts/ci/completion.py
- scripts/ci/evidence_client.py
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json
- scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json
- scripts/ci/local_evidence.py
- scripts/ci/publish_gaps.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/seed.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_publish_gaps.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/ci/workflow_reading.py
- scripts/cross-check.sh
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
documentation:
- .claude/skills/os/SKILL.md
- .claude/skills/os/build-hosts.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/os/windows.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- CLAUDE.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/dependencies.md
- evidence-client/docs/hosted.md
- evidence-client/docs/inbox.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/retention.md
- evidence-client/docs/scope.md
- evidence-client/docs/storage.md
phase_result:
  phase: 6
  status: complete
  checks:
  - command: just test (evidence-client)
    outcome: passed
    evidence: 699 passed, 1 skipped, none at or above 5.0s
  - command: just lint (evidence-client)
    outcome: passed
    evidence: clippy and fmt check clean for evidence-client and evidence-client-cli
  - command: just test test-toolkit
    outcome: passed
    evidence: 599 passed, 4 skipped, none slow (ci_workflow_contracts reads CLAUDE.md and docs/cicd)
  - command: cargo nextest run -p darkmatter -E 'test(/^shipped_schema_corpus::/)'
    outcome: passed
    evidence: 11 passed (reads docs/cicd and docs/topics)
  - command: python3 -m unittest test_schema.SchemaChangelogVersionTests
    outcome: passed
    evidence: 3 passed
  - command: just slow-tests fresh; git diff --check
    outcome: passed
    evidence: exit 0; clean
implemented: true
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
- The three Wave 4 subagents were launched in the background by mistake (the brief asked for
  the foreground). The orchestrator kept working and collected every result before going on.
  The two join subagents then ran in the foreground, in parallel: (C2a) workflows
  (`ci.yml` scope/promote/reporting, `_area-ci.yml`, `evidence_client.py`, `local_evidence.py
  scope-verify`, workflow contracts) and (C2b) local callers (hook, `cross-check.sh`, `seed.py`,
  `release_path.py`). The orchestrator ran every gate once, after all five had finished.
- The author's tooling committed the working tree during the run (`22c22486e`, "record Phase 4
  execution", and earlier `be74ca611`, `56d3d1b9b`). So the tree does not isolate this phase,
  and the gates were run in full.

### Task: Preserve guard jobs (Rule 12)

- `build_owner_matrix` now combines the fresh-output guard producers
  (`fresh_output_guard_demand(plan)`: the v9 array, or the conservative v7/v8 fallback) with the
  surviving archive records. Each owner row is `{environment, runner, packages, builds, native,
  fresh_output_guard}`. A guard-only owner has `builds: []`, and `native` includes the guard's
  prerequisites. The artifact inventories (`build_slices`, `build_artifacts`, `build_runners`) are
  unchanged. New `guard_owner_accounting` counts a guard-only owner in `job_estimate` and adds its
  runner to `preflight_os`, on both the direct and the overlay path.
- `ci.yml` `build:` job:
  - It runs when there is any owner. The `has_builds` output is replaced by `has_build_owners`.
  - The guard step reads the owner's `fresh_output_guard` flag from `scope.json`, no longer the
    reuse-pruned `.builds[]`. That was the defect: a reused `schematic-gen` test dropped the
    guard.
  - These steps run only when the owner has builds: Node/`npm ci` artifact transport, the
    producer-tool build, production, publication, the publication storage samples, and the cache
    save.
  - A failed guard still skips production and fails the job.
- `produce.cjs`: an owner with no records stages and uploads nothing and succeeds.
  `produce-owner.sh` already received only the plan's records and was not changed.

### Task: Render advisory coverage (Rule 11)

- `ci-rollup summarize` gained these flags:
  - `--evidence-advisory`
  - `--evidence-authority notes|paused|r2`
  - `--evidence-unavailable CODE`
  - `--pr-admitted-head`
  - `--pr-live-head SHA|unreadable`
- A new strict reader of `ci-evidence-advisory` v1 sits in `ci-rollup`, which cannot depend on
  evidence-client. It has the closed field set, strict JSON, and `head` equal to the plan's head.
  `outcomes` must be exactly the plan's dispatch cells and then its other requirements. Problems
  are reported at their JSON pointer and never echo a value.
- The report adds an "Evidence coverage (advisory)" section:
  - One row per reporting environment: dispatched or not, the required count, and the six outcome
    counts.
  - "No cells required" only for an evaluated v9 environment with no requirements.
  - An availability table, the consulted R2 index versions (a null ETag shows as `absent`), and
    the inbox ref/commit pairs, all Markdown-escaped.
  - The PR source head is labeled `current`, `stale`, or `unverified`, separately from the
    evaluated checkout.
- A missing or invalid artifact shows unavailable (`artifact-missing` / `artifact-invalid`), and
  the rest of the report is unchanged. A v8 plan with no evidence flag renders byte-identically
  to before.
- Shared fixture `scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json`. The real
  evidence-client reader also reads it, against the SHA-256 of `plan-v9-reporting.json`, so the
  two readers cannot drift.

### Task: Join scope wiring (Rule 15)

- New `evidence_client::activation` holds the one capability decision. `decide(authority, pin,
  runtime)` returns one of:
  - `legacy`: authority not r2, pin absent, pin unread (offline), or pin not capable;
  - `refused`: pin invalid, or the pin is capable and this client is not;
  - `active`.

  "Advertises" means the table holds that kind at exactly the required version: resolved-plan 9
  under `existing`; cell_record 2, attempt_proof 1, inbox_submission 2 and
  hosted_observation_envelope 2 under `introduced`. `read_activation` and `github_activation`
  read the authority, then the pin at the same canonical main commit. A GitHub 404 is now
  `MainFileError::Missing`, which still pauses a missing authority file.
- The decision has a CLI, `evidence-client activation [--authority A] [--pin F]`, and a Python
  launcher, `evidence_client.py activation`. A launcher failure, including an older client without
  the command, falls back to `legacy`/`client-unavailable`.
- `ci.yml`:
  - The scope job decides once, from main's pin (`git show origin/main:…`), before planning. It
    publishes these outputs: `plan_generation`, `evidence_proof`, `evidence_credit`,
    `evidence_writes`, `activation_state`, `activation_reason`, and `advisory_unavailable`.
  - `--plan-generation 9` reaches the planner, `scope-verify` and `--apply-to` only when the
    decision is active. Refused credit runs no verifier.
  - The advisory is written only for a v9 plan under r2, and uploaded by a separate best-effort
    step. Only the plan's dispatch cells reach the overlay (`dispatch-acceptances`).
  - `evidence-proof` now flows scope → `area-ci` → `_area-ci.yml` → `_package-ci.yml` →
    `_wsl-ci.yml`.
  - `ci-reporting` downloads the advisory, reads the live PR head with `gh api`, and passes the
    flags above. It has only `contents: read` and `pull-requests: read`, and it is still absent
    from `ci-gate`'s needs.
  - The orchestrator added the same decision step to the `promote` job, which resolves its own
    plan before the scope job exists.
- `local_evidence.py scope-verify --plan-generation N` treats a receipt of another generation as a
  `scope-schema` miss.
- Hook: `PushSession::evidence_activation` returns the authority and the activation from one read,
  and `Bucket` keeps it. `PushRequest::proof_writes` is removed, so a branch build cannot choose
  its own generation.
  - `active` passes `--plan-generation 9` to both planner calls and stages v2 records.
  - Refused credit verifies nothing. Refused writes withhold staging and publication
    (`WithholdReason::ActivationRefused`).
  - The gates' status never changes. One line `Evidence generations: <state> (<reason>): <detail>`
    is printed per push.
- Rig (`cross-check.sh`): one activation read per run, replacing the per-leg authority read. It
  passes `--plan-generation` and `--proof-writes` when active and publishes nothing when refused.
- Seed: the plan generation comes from the activation, and refused credit verifies nothing.
- Release admission (`release_path.py`): the trusted client's activation chooses the readiness and
  comparison plans' generation. Any failure plans 8.
- Promotion and anchor certification read stored plans, which already read both generations.
  Only `ci.yml`'s promotion plan needed routing, and it now has it.
- New `scripts/ci/test_release_path.py` is registered as a `repo-deps` companion suite in the
  three places that list suites: the registry, the owner table and `companion-suites`.
- Orchestrator fix after the join: `test_ci_local.WorkflowScopeStepTests` runs the real scope
  job's steps. It failed 33 tests, because the harness never fed one step's outputs to a later
  step's `${{ steps.<id>.outputs.<key> }}` env entries, and it had no `evidence_client.py`.
  `workflow_reading.JobStep` now carries each step's `id` and `env:` mapping. The harness feeds
  recorded outputs forward, renders a missing output empty as Actions does, and trampolines the
  real launcher. 30 of 30 now pass.
- Docs: `docs/topics/ci-cd.md` gained three new sections: guard-only owners, which evidence
  generations a run uses, and evidence coverage in the run report. It also has a table of every
  caller of the decision.
  - Other docs updated: `.github/ci/README.md`, `.github/ci/schemas/README.md`,
    `docs/cicd/evidence.md`, `evidence-client/docs/{cli,cutover,overview,recording}.md`,
    `evidence-client/README.md`.
  - Skill updated: `.claude/skills/rust-devops/ci-cd.md`.
  - Drift fixed: `.github/ci/README.md` said a reused `schematic-gen` runs no guard and that an
    all-reused plan schedules no owner. The skill said a reused `schematic-gen` runs the guard
    nowhere. `ci-rollup`'s comment said it "reads none of the arrays".

### Requirement-to-test mapping

- Guard-only, guard plus build, empty selection, unrelated package, and the v7/v8 fallback:
  `test_resolved_plan.GuardOwnerTests.{test_a_reused_schematic_producer_keeps_a_guard_only_owner,
  test_a_guard_plus_build_owner_is_one_owner_counted_by_its_cells,
  test_an_empty_selection_schedules_no_owner, test_an_unrelated_change_selects_no_guard,
  test_an_older_plan_falls_back_to_every_schematic_producer}`.
- The archive-path companion still runs on ordinary and guard-only lint, and dependent compilation
  still runs: `GuardOwnerTests.test_guard_only_owners_leave_the_archive_path_guard_and_dependent_checks_executing`.
- Workflow wiring of the guard, and a guard failure: `ci_workflow_contracts::{the_fresh_output_guard_keys_off_the_owner_flag_not_the_pruned_builds,
  archive_steps_are_gated_on_the_owner_holding_records, every_build_publishes_a_keyed_artifact_and_a_status_for_any_outcome,
  the_build_owner_expands_one_leg_per_producer}`; `produce.test.cjs` "an owner holding no records
  produces, stages, and uploads nothing".
- Advisory rendering: the `ci-rollup` `advisory::*` tests (116). They cover label and no label,
  failures and conflicts under an inbox outage, gaps, empty requirement sets, escaped refs,
  notes/paused/no-bucket, stale and unverified heads, a missing artifact, `--evidence-unavailable`,
  and v8 byte identity.
- Advisory reader matrix (row 4 of the plan's matrix): the same module's macro-generated refusals.
  They cover absent, null, wrong type and empty fields; one and all wrong array members; duplicate
  keys at the root and nested; trailing content; head mismatch; missing, unexpected, duplicate and
  out-of-order outcomes; an omitted versus a null ETag; and unknown fields. Cross-reader parity:
  `evidence-client` `advisory::the_shared_rollup_fixture_reads_against_its_plan`.
- Capability decision, through the same function with fake pins and authority:
  `evidence-client` `activation::*` (22). The named scenarios are older pin and authority, staged
  readers with legacy writes, active, missing incompatible client, and post-activation rollback
  with writes paused. The tests also cover the full authority × pin × runtime matrix, the
  `from_pin` shape matrix (17 shapes), and a pin read at the same main commit. CLI:
  `evidence-client-cli` `activation::*` (4). Python: `test_evidence_client.ScopeActivationTests` (7,
  fake client: the five scenarios plus an old client without the command) and
  `DispatchAcceptanceTests` (3).
- Workflow join: `ci_workflow_contracts::{the_scope_job_decides_activation_once_before_planning,
  the_plan_generation_reaches_every_scope_tool_only_through_activation, the_promotion_plan_takes_its_generation_from_the_activation,
  refused_evidence_credit_runs_no_verifier, the_evidence_advisory_is_a_separate_best_effort_upload,
  the_activation_evidence_proof_reaches_every_producer_workflow,
  the_advisory_report_reads_the_advisory_and_pr_heads_without_any_write}`. The executed scope step
  is covered by `test_ci_local.WorkflowScopeStepTests` (30).
- Scope receipt of another generation: `test_local_evidence.ScopeReceiptTests` (two new cases).
- Hook: `scripts/ci-push/tests/activation.rs` (7). Older pin with a capable runtime stays legacy,
  so a branch build cannot activate. An enabling pin routes plan 9 to both planner calls and v2
  staging. Refused means no bucket reads and nothing staged or published, with the gate status
  unchanged (passing and failing gates, and an invalid pin). A rollback to paused, and notes
  ignoring an enabling pin, are also covered.
- Rig, seed, release: `test_cross_check` (4 new), `test_seed` (5 new), `test_release_path` (5,
  new suite).

### Not finished in this phase (carried forward)

- `evidence_writes` is published by the scope job, but no hosted producer reads it. Under
  `refused`, hosted jobs record legacy v1 as before. In practice `refused` in CI means the
  checkout's pin differs from main's, and the setup action then verifies the client against the
  checkout's pin.
- A `just ci-local --plan` preview under r2 still reads the authority and verifies even when the
  decision is refused, so the preview can show reuse the hook would not grant.
- No hosted run has exercised a guard-only owner leg, the activation step or the advisory upload.
  Main has no pin today, so the live decision is `legacy` everywhere.

### Gates (run by the orchestrator after every subagent finished)

- `just test` in `evidence-client/`: 697 passed, 1 skipped, none at or above 5 s. Rerun after the
  last edit, with the same result.
- `just lint` in `evidence-client/`: clean. `just check-tier-coverage evidence-client`: 0 stranded.
- `just test repo-deps` (root): 1111 passed, 1 skipped, none slow. This includes the 116 new
  `ci-rollup` advisory tests and the 7 hook activation tests.
- `just test test-toolkit` (root): 599 passed, 4 skipped, none slow. Rerun after the last edit,
  with the same result.
- Clippy, all clean with `-D warnings`:
  - `cargo clippy -p repo-deps --all-targets --all-features`;
  - `cargo clippy -p repo-deps --no-default-features --bin ci-rollup --tests`;
  - `cargo clippy -p test-toolkit --tests`.
- `just slow-tests fresh`: exit 0 (the record describes the current tree).
- Python companion suites (from `scripts/ci/`), all OK:
  - `test_affected_scope`: 533 tests (938 s);
  - `test_resolved_plan`, `test_evidence_client`, `test_local_evidence`, `test_release_path`,
    `test_seed`, `test_schema`, `test_completion`, `test_publish_gaps`: 562;
  - `test_ci_local`, `test_runner_loss`, `test_evidence_retirement`, `test_hosted_observations`:
    237;
  - `test_cross_check`: 75;
  - `test_permission_scope`, `test_reuse_validation`, `test_evidence_cutover`,
    `test_setup_evidence_client`, `test_evidence_reuse`, `test_constraints`, `test_build_status`,
    `test_build_key`, `test_storage_sample`: 399.
- `node --test scripts/ci/artifacts/produce.test.cjs`: 6 passed.
- The first combined run of `test_cross_check test_runner_loss test_ci_local
  test_hosted_observations` failed 33 tests, all in `test_ci_local.WorkflowScopeStepTests`. The
  cause and fix are described under the join task, and the rerun passed.
- The scope-calculator skip check does not apply: this phase changed source, and the author's
  tooling had already committed part of the tree.
- Cross-OS (the new CLI reads pin files, and the hook's host path changed):
  `just cross-check evidence-client --os windows`, attempt 1: 631 passed, 1 skipped (archive
  mode). The rig declined to publish the leg because the uncommitted tree is not the head's tree,
  which is expected. Linux and WSL2 are left to CI.
## Phase 5

- Started 2026-11-21 at HEAD `22c22486e`. The working tree held only the Phase 4 plan and log
  edits, so this phase's tree changes are exactly the three test files below.
- "v8" in the plan is still read as resolved-plan v9 (see Phase 1).
- No production code changed. One foreground subagent wrote the chained lifecycle tests. The
  orchestrator ran every gate and every cross-OS leg after it finished.

### Task: Exercise full lifecycle

- Every link already had its own targeted tests from Phases 1–4. What was missing was one test
  that carries the *same* attempt through all of them. New `evidence-client/lib/tests/l1/lifecycle.rs`
  (declared in `main.rs`) adds two tests:
  - `lifecycle::a_host_attempt_travels_from_staging_to_release_with_its_proof`. The fixtures are
    one bare Git object database, one `MemoryStore` bucket, and one fake forge that is also the
    inbox remote. Each stage reads what the previous stage stored:
    1. Trusted staging. `prepare_members` produces a v2 manifest whose `attempt_proofs` holds the
       staged native-Windows proof, and `submit` creates the exact ref and commit.
    2. Open inbox read. `evaluate_sources` credits the cell `Passed` through the proof
       (`execution == Native`). The locator is `inbox:<ref>@…` and nothing is durable yet.
    3. Protected ingestion. Provenance is re-verified, `persist_inbox` returns exactly that cell,
       the durable branch record is generation 2 with the same proof, and the listing blob is
       stored. `acknowledge` deletes exactly that ref, and the closed disposition is
       `Ingested(<commit>)`.
    4. Durable read. With the ref gone, the same observation ID is credited from an `r2:`
       locator and no inbox ref is consulted.
    5. Merged-PR promotion. `promote` covers only the merged PR. Main's record is generation 2,
       and its groups and `attempt_proofs` JSON are identical to the branch copy.
    6. Release. `release_ready` reports `Ready` with this cell `Pass` on that observation ID.
       `authorize_release` pins exactly main's generation-2 record and the proof's listing
       blob in the `queue-v1.0.0` manifest.
  - `lifecycle::a_rollback_keeps_reading_v2_records_and_refuses_to_strip_their_proof`. This test
    runs stages 1–3 without acknowledging. Then:
    - `decide(paused, capable pin)` is `legacy/authority-paused`, and `decide(r2, pin without
      attempt_proof)` is `legacy/pin-not-capable`. Both give legacy writes and keep credit.
    - The stored v2 record still qualifies through its proof, and the inbox and bucket copies are
      one candidate.
    - A generation-1-only writer refuses the v2 record without any store call, and refuses an
      append with `IncompatibleVersion`, leaving the index bytes unchanged.
    - This build's legacy append merges and keeps generation 2 and the proof.
    - The submitted inbox ref stays at its commit, and `validate` rereads the same v2 manifest.
- `inbox.rs`: `Fixture` and its fields, `commit`, `observation_id` and `proven_fixture` became
  `pub(crate)` so `lifecycle.rs` could reuse them. Visibility only.
- A sanity check showed the chain is load-bearing: with the native-Windows proof edit removed,
  stage 2 failed with `execution-platform: … ran on macos, and windows-latest is windows`. The
  edit was then restored.
- Anchor certification is not part of the chain; release authorization is the final stage.
  Anchor creation, advance, refusal and recovery stay covered by `anchors.rs` (for example
  `a_certified_run_creates_the_anchor_and_a_descendant_advances_it`,
  `an_accepted_gap_never_counts_as_coverage`).
- The other three release environments are proofless passes appended to main. They are not inbox
  attempts, because the inbox fixture's collection is fixed to `windows-latest`.

### Requirement-to-test mapping

- Staging → inbox → ingestion and exact acknowledgment → durable read → merged-PR promotion →
  release proof: `lifecycle::a_host_attempt_travels_from_staging_to_release_with_its_proof`. The
  anchor half is covered by `anchors::*`.
- Outdated client against newer storage:
  - `append::a_v1_only_writer_refuses_an_indexed_v2_record_and_leaves_it`;
  - `append::a_stored_index_of_another_generation_is_incompatible`;
  - `attempt_proofs::cell_record_loader_reads_versions_1_and_2_only_as_integers` (version 3
    is `Incompatible`);
  - `evaluate.rs`'s schema-99 index case;
  - the generation-1 writer half of the new rollback test.
- Monotonic writes: `append::a_v1_append_that_loses_the_race_to_a_v2_record_keeps_its_proof`, and
  the legacy merge in the rollback test, which keeps generation 2 and the proof.
- Capability gaps in release readiness: `release::an_accepted_capability_gap_does_not_count_for_release`,
  `release::failures_conflicts_and_outages_are_never_ready`.
- Preserved exact-head dependent checking: `release::an_unchanged_consumer_compiles_only_inside_its_owning_check_cell`,
  `inbox::a_version_9_check_that_compiles_dependents_is_never_reused`, and
  `test_resolved_plan.GuardOwnerTests.test_guard_only_owners_leave_the_archive_path_guard_and_dependent_checks_executing`.
- Rollback through the prerequisite protocol, with fake credentials and store, reading v2 records:
  `lifecycle::a_rollback_keeps_reading_v2_records_and_refuses_to_strip_their_proof`,
  `activation::*` (post-activation rollback with writes paused), and
  `migration::cutover_and_rollback_follow_only_the_committed_main_ref`.
- Workflow contracts: `test-toolkit` `ci_workflow_contracts::*` (inside the 599 below) and
  `test_ci_local.WorkflowScopeStepTests` (inside the 115 below).

### Task: Prove four environments

- The revision under test is HEAD `22c22486e` plus this phase's three test files. `cross-check`
  ships that tree as a throwaway commit on `origin/feat/fuzz-infra-release` (`74af5da59`).
- Live authority: `python3 scripts/ci/evidence_client.py authority` prints `paused`, because
  main's `.github/ci/evidence-authority.json` returns 404 and a missing authority file pauses.
  So no leg wrote to any bucket. Each leg's capture ran (`capture: reusable`, with before and
  after digests equal), and the publisher then refused it. That is the hermetic capture route
  the plan asks for, instead of live bucket writes.

| Environment | Host | Mode | Revision | Command | Result | Proof location |
| --- | --- | --- | --- | --- | --- | --- |
| macos-latest (native) | this host | native nextest | working tree on `22c22486e` | `just test` in `evidence-client/` | 699 passed, 1 skipped, none ≥ 5 s | `target/slow-tests/current.md`, this log |
| ubuntu-latest | build-linux | archive, verified (`45ebd555…e1c3ef`), `x86_64-unknown-linux-gnu` | `02430e95f` | `just cross-check evidence-client --os linux` | 636 passed, 1 skipped | `/tmp/p5-xc-linux.log` |
| windows-latest | build-win | native (`--mode native`), `x86_64-pc-windows-msvc` | `c32215a64` | `just cross-check evidence-client --os windows --mode native` | 633 passed, 1 skipped | `/tmp/p5-xc-windows.log` |
| wsl2-ubuntu | build-wsl | relocated archive from `ubuntu-latest`, verified (`abee8849…58d658`) | `eb450058e` | `just cross-check evidence-client --os wsl` | 636 passed, 1 skipped | `/tmp/p5-xc-wsl.log` |

- Both lifecycle tests, and `execution::a_qualifying_proof_credits_native_windows_and_archive_wsl2`,
  passed on every leg.
- The environment and architecture come from each leg's expected-test manifest and listing
  banner (`on ubuntu-latest` / `windows-latest` / `wsl2-ubuntu`, plus the target triple).
  The mode comes from the capture's `capture: mode native|archive`.
- The macOS row is a plain native run, without a capture session.
- The remote count (636, or 633 on Windows) is the `evidence-client` library alone. The local
  699 also includes `evidence-client-cli`.
- Not published as reusable evidence, and why:
  - Windows and WSL2 printed `the remote tested tree a938eb2eb is not this head's tree
    532866ff2`.
  - Linux printed `ubuntu-latest is not a rig environment for a version-1 record`.
  - Both refusals are correct for an uncommitted tree under legacy writes. Qualifying rig evidence
    for these cells needs a rerun after the author's commit.
- No leg needed a retry. No compile-only probe or native WSL2 run is counted above.

### Gates (run by the orchestrator after the subagent finished; load average 8–11 on 10 cores)

- `just test` in `evidence-client/`: 699 passed, 1 skipped, none at or above 5 s.
- `just lint` in `evidence-client/`: clean. `just check-tier-coverage evidence-client`: 0 stranded.
- Root, serially: `just test repo-deps` 1111 passed, 1 skipped, none slow. `just test test-toolkit`
  599 passed, 4 skipped, none slow (includes `ci_workflow_contracts`).
- `just slow-tests fresh`: exit 0. `git diff --check`: clean.
- Python companion suites through `python3 scripts/ci/suite_runner.py <suite>.py`, all
  passed:
  - `test_resolved_plan` 131, `test_evidence_client` 33, `test_local_evidence` 32,
    `test_release_path` 5, `test_seed` 37, `test_schema` 218, `test_completion` 76;
  - `test_publish_gaps` 30, `test_ci_local` 115, `test_hosted_observations` 44,
    `test_runner_loss` 74, `test_cross_check` 75;
  - `test_affected_scope` 533 (931 s). Its log line `companion suite(s) FAILED: broken` is a
    fixture's fake failing suite, asserted by the test itself.
- `node --test scripts/ci/artifacts/produce.test.cjs`: 6 passed.
- The scope-calculator skip check does not apply, because this phase changed Rust test sources.
- Cross-OS: see the four-environment table above. All legs were green on the first attempt, so
  `os_failing` stays unset. No new OS-specific fact was learned, so the `os` skill is unchanged.
## Phase 6

- Started 2026-11-21 at HEAD `22c22486e`. The working tree held the Phase 5 edits (three
  evidence-client test files and the plan and log), which the author's tooling had not yet
  committed. So the tree does not isolate this phase.
- "v8" in the plan is still read as resolved-plan v9 (see Phase 1).
- Wave 5 ran as three parallel documentation subagents with separate files: (A) repo CI docs
  (`docs/cicd/*`, `docs/topics/ci-cd.md`), (B) evidence-client docs, README and comments,
  (C) the `rust-devops` and `os` skills and the root `CLAUDE.md`. They started in the background
  by mistake (the brief asked for the foreground). The orchestrator ran the rehearsal and the audit
  in the meantime, touching only this log and files under `/tmp`, and collected every result
  before running the gates.

### Task: Document current behavior

**(A) Repo CI docs**: `docs/cicd/{evidence,evidence-ingestion,schema-versions}.md`,
`docs/topics/ci-cd.md`. `.github/ci/README.md` was checked and already matched the code.

Drift fixed (the code was taken as correct):
- `ci-cd.md`, "The evidence authority":
  - It said the hook reads `rb/control/cutover.json` from the bucket. In fact it reads
    `.github/ci/evidence-authority.json` on canonical main: a missing, denied or invalid file
    means `paused`, and an outage uses the cached reading.
  - It said `r2` "uploads". Hosts submit to the inbox. The outcome table now matches the code's
    results.
- `ci-cd.md`, cross-check:
  - The activation is read once per run, not per leg.
  - v1 records are filed only for WSL2 and Windows under `legacy`. Under `active`, a leg on any
    environment can publish.
  - A rig leg needs a head that is an ancestor of `origin/main`.
  - Added the `refused` publisher row.
- `ci-cd.md`: added that `evidence_writes` is unused by hosted producers and the `just ci-local
  --plan` preview limitation, and changed "plan schema 7" to 8 and 9.
- `schema-versions.md`:
  - Plan 9 was described as "read but not yet written". It is written under
    `--plan-generation 9`.
  - The "Planned evidence generations" section described already-built authority reading. It is
    now "Authority and cutover documents".
  - New rows: attempt proof 1 and `ci-evidence-advisory` 1.
  - New section, "Attempt-proof generations and their rollout": who writes and reads each
    generation, the activation rule, a diagram and steps for the order (readers, then pin, then
    writers), rollback, and a statement that fixture success implies no deployment.
- `evidence.md`: "Git notes remain the authoritative evidence store" now points to the authority.
  Added an activation diagram and a "Current limitations" list.
- `evidence-ingestion.md`: "the v8 plan" became "version 8 or 9". Added the preview limitation.

The six required examples are in `docs/cicd/evidence.md` under "Worked examples":
- native Windows;
- archive WSL2, including a native WSL2 smoke leg;
- inbox-only seeding;
- dirty-tree smoke;
- failed submission and retry;
- advisory during an outage. This one has two cases: an unreadable inbox, where durable
  failures are still reported, and an unreachable bucket, where `verify` exits 7, the advisory
  reports `verifier-failed`, and the gate is unaffected.

Rig examples start from `git switch --detach origin/main`, because cross-check and seed record
only under main's scope.

**(B) evidence-client docs**: `docs/{qualification,recording,inbox,contracts,cli,overview,hosted}.md`,
`README.md`, and comment-only edits in `lib/src/qualification/lookup.rs`,
`lib/src/activation.rs` and `cli/src/activation.rs`.

Drift fixed:
- `cli.md` `verify` exit codes: storage failure or ever-changing evidence gives per-cell
  `unavailable`, not exit 7, when an inbox reader is present.
- `cli.md` was missing `verify --advisory` and `--migration-comparison`.
- `overview.md`:
  - generations: plan 9 and the v2 records;
  - `Unavailable` is returned per cell;
  - lint/check can be reused under v9.
- `qualification.md`:
  - added the missing reason codes `missing-receipt`, `command-invocation-mismatch`,
    `command-proof-missing` and `inbox-pending`;
  - added outcome rows for a bucket outage, inbox-only, and no-inbox.
- `contracts.md`: the advisory example paired `read-failed` with an impossible outcome; it now
  shows outcomes the code can produce. Added the attempt-proof sub-shapes.
- `hosted.md`: added where `evidence-proof` comes from, and that `evidence_writes` is unused.
- `recording.md`: hosts submit and do not write R2; standalone `ci-local` runs are smoke; the
  hook lint/check limitation.
- Comment drift:
  - `evaluate_sources` said failures stay visible when evidence keeps changing. They are
    cleared, and every cell becomes unavailable.
  - It called a missing bucket reader "unproved". It is treated as an outage.
  - "plan Rule 15" references were removed from the two `activation.rs` files.

Where the examples are:
- native Windows, archive WSL2 and refused native WSL2: `qualification.md` → "Execution
  qualification" → "Examples";
- dirty smoke: `recording.md` → "Before launch: `begin`";
- failed push and retry: `inbox.md` → "A failed push and its retry";
- outage: `qualification.md` → "Outcomes", and the `contracts.md` advisory example.

**Historical Phase 6 limitation, narrowed by the review-1 repair:** a failed push cannot always be retried. The spec says a failed
push keeps the attempt "for an explicit retry". `inbox_transport::submit_saved_with_recovery`
writes a local `inbox-create-attempt` marker before pushing. A retry that finds the ref absent
and the marker present is refused with exit 7:
- `an absent previously submitted ref needs its durable lifetime acknowledgment` without a bucket
  reader;
- `cannot verify the last closed inbox lifetime` with one.

The reason is that GitHub ref activity cannot tell a push that never landed from one that was
ingested and then deleted. This marker contract comes from the prerequisite and predates this
feature; `inbox::*` at `lib/tests/l1/inbox.rs:382` asserts it. A retry now also succeeds when Git positively reports that the remote rejected the push
before creating the ref: the repair removes that invocation's attempt marker. An uncertain
push still requires a durable lifetime disposition. The other successful cases are a matching
remote ref, preparation failing before any push, or a durable receipt. The
code was not changed in this phase; the choice is recorded under `decisions_for_review`. Both
`inbox.md` and `docs/cicd/evidence.md` describe today's behavior. The orchestrator corrected
the first draft of the `evidence.md` example, which implied that every retry succeeds.

**(C) Skills and instructions**: `CLAUDE.md` (the target of `AGENTS.md`),
`.claude/skills/rust-devops/ci-cd.md`, and `.claude/skills/os/{SKILL,ci-evidence,build-hosts,wsl,windows}.md`.

- `CLAUDE.md`: the receipt rule now says evidence counts for the environment its attempt proof
  verifies, from any host, once the activation is `active`. WSL2 admits only a relocated
  archive, native Windows qualifies, and the narrowed test-input exception is kept. The
  "Evidence authority" bullet gained the activation decision, and the scheduling bullet gained
  the advisory section.
- Skills drift:
  - "nightly" wording on the evidence paths (`ci.yml` has no `schedule` trigger);
  - the rig-publication rules (both modes under `paused`/`r2`, the head must be in
    `origin/main`'s history, any environment under attempt-proof writes);
  - `build-hosts.md` said the script always requests version-1 records.
- New OS facts, each checked in code:
  - native legs run `git clean -fdxq -e /target`;
  - the native Windows rig has no Python, so `capture begin` runs remotely twice and finishes
    on the developer's host;
  - WSL2 is recognized only by the `wsl2-` prefix;
  - `ci-seed` under r2 runs Windows legs native and WSL2 legs archive;
  - a symptom row for "cross-check green but published nothing", with Phase 5's refusal
    messages.
- Left alone: "nightly" in five unrelated `ci-cd.md` passages, and the existing spec names in
  `schema-versions.md`'s Source column, which predate this phase.
- Caller skills: none of `darkmatter`/`claudine` `docs/use-skills` mention these commands, so
  `just publish-skills` was not run.

Scoped checks run by the subagents:
- `test_schema.SchemaChangelogVersionTests` (3);
- `ci_workflow_contracts::{the_ci_documentation_states_the_implemented_behavior,active_ci_authority_matches_the_retirement_contract,the_observation_artifact_prefix_is_the_one_the_publisher_collects}`;
- `shipped_schema_corpus::{shipped_markdown_inline_schemas_parse_passively,shipped_markdown_named_type_references_resolve}`;
- `cargo check -p evidence-client -p evidence-client-cli --all-targets`;
- evidence-client `just lint`.

All passed.

### Task: Rehearse deployment

**Observed production state (2026-11-21, not rehearsal).** Canonical main is `b3771f58b`.
`python3 scripts/ci/evidence_client.py authority` prints `paused`, because main's
`.github/ci/evidence-authority.json` returns HTTP 404. `python3 scripts/ci/evidence_client.py
activation` and `evidence-client activation` (live read) both print `legacy` /
`authority-paused`: plan generation 8, envelope 1, `proof_writes: legacy`, credit and writes kept.
Main commits no evidence-client pin. This branch's own authority file says `notes`. No
production step in the order below has been taken, and none was taken in this phase.

**Fixture rehearsal of the production order.** The binary is this tree's `evidence-client`
(`cargo build -p evidence-client-cli`). Each stage feeds an offline `--authority` and a fixture
pin through the same `decide` function that CI, the hook, the rig, seed and release admission
call. Fixture pins are in `/tmp/p6-rehearsal/`:
- `prior-contract-pin.json`: the compatible-reader release published under the prior contract
  (resolved-plan 8, cell_record 1, inbox_submission 1, hosted envelope 1, no attempt_proof);
- `capable-pin.json`: the tables Rule 15 requires;
- `future-pin.json`: every generation one higher;
- `invalid-pin.json`: a malformed pin.

| Step | Production meaning | Input | Decision (state / reason) | Plan | Writes |
| --- | --- | --- | --- | --- | --- |
| 0 | today, observed | `paused`, no pin | legacy / authority-paused | 8 | legacy v1 |
| 1 | prerequisite cutover done: authority `r2`, inbox round-trip verified on main | `r2`, no pin | legacy / pin-absent | 8 | legacy v1 |
| 2 | compatible-reader merge, then its client released through the Release PR and pinned (prior contract) | `r2`, prior pin | legacy / pin-not-capable (detail lists each generation it lacks) | 8 | legacy v1 |
| 3 | pin merge installs the capable client | `r2`, capable pin | active / enabled | 9 | attempt-proof, envelope 2 |

In step 2 the client already reads v1/v2 cell records and v7/v8/v9 plans while writing and
scheduling under the older protocol. The reader half was tested in Phase 1
(`attempt_proofs::cell_record_loader_reads_versions_1_and_2_only_as_integers`, `plan_generations::*`).
Step 1's inbox round-trip on main is exercised hermetically by
`lifecycle::a_host_attempt_travels_from_staging_to_release_with_its_proof` (stages 1–4).

**Fallbacks.**

| Case | Input | Decision | What it shows |
| --- | --- | --- | --- |
| Rollback by authority | `paused`, capable pin | legacy / authority-paused | Pausing needs no pin change. Credit and writes stay on the old protocol. |
| Rollback to notes | `notes`, capable pin | legacy / authority-notes | The notes path is used. |
| Pin downgrade | `r2`, prior pin | legacy / pin-not-capable | A downgrade only selects legacy writes. It cannot install an older writer over v2 data (see below). |
| Pin of a newer contract | `r2`, future pin | legacy / pin-not-capable | "Advertises" means exactly the required version. |
| Unreadable pin | `r2`, invalid pin or missing file | refused / pin-invalid; `credit: false`, `writes: false` | Nothing is credited and nothing new is written. The path is never echoed. |
| Capable pin, incapable client | — | refused | Not reproducible with this binary, which is capable. Covered by `activation::*` in the library. |

- **Older writer against v2 data.** A generation-1-only writer refuses a v2 record and refuses
  the append, and leaves the index bytes unchanged. This build's legacy append keeps generation 2
  and the proof. The submitted inbox ref stays at its commit. Tests:
  `lifecycle::a_rollback_keeps_reading_v2_records_and_refuses_to_strip_their_proof`,
  `append::a_v1_only_writer_refuses_an_indexed_v2_record_and_leaves_it`,
  `append::a_v1_append_that_loses_the_race_to_a_v2_record_keeps_its_proof`. The protected
  records and submitted refs are preserved, and `migration::cutover_and_rollback_follow_only_the_committed_main_ref`
  shows the authority path follows only the committed main ref.
- **Missing read access, inbox-only coverage.**
  `test_seed.SeedRunTests.test_a_resumed_r2_seed_without_a_bucket_reader_is_inbox_only_and_lists_what_remains`:
  without a bucket reader, the seed reports that its result covers only the inbox, lists the
  gates that remain, and exits nonzero.
- **An outage leaves required work scheduled.**
  - `test_seed.AuthorityTests.test_an_r2_outage_reuses_nothing_and_says_so`;
  - `inbox::an_unreadable_inbox_keeps_a_stable_durable_failure_without_its_proof` (the cell is
    not reused, and the durable failure stays reported);
  - `inbox::an_inbox_that_changes_every_round_leaves_the_cell_unavailable`.
  The rendered advisory below shows the same outage on a PR.
- The targeted run, `cargo nextest run -p evidence-client -p evidence-client-cli -E
  'test(/^lifecycle::/) | test(/^activation::/) | …'` (the seven names above), passed 33 tests.
  The two seed cases passed through `python3 -m unittest`.
- Production cutover stays the prerequisite's runbook (`evidence-client/docs/cutover.md`), and
  release acceptance stays the existing draft Release PR with author approval. Fixture success
  here authorizes no deployment step.

### Task: Audit completion

**Rendered advisory report for a mixed-outcome PR.** The command was `cargo run -p repo-deps
--no-default-features --bin ci-rollup -- summarize --plan
scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json --evidence-advisory
scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json --evidence-authority r2
--pr-admitted-head <plan head> --pr-live-head unreadable`. The evidence section of the output
(the full output is in `/tmp/p6-rehearsal/advisory-report.md`):

```text
| environment | dispatched | required | passed | failed | conflict | unproved | unavailable | accepted gap |
| macos-latest   | yes | 4 | 3 | 0 | 0 | 0 | 0 | 1 |
| ubuntu-latest  | yes | 5 | 1 | 1 | 1 | 2 | 0 | 0 |
| windows-latest | no  | 5 | 0 | 1 | 0 | 1 | 3 | 0 |
| wsl2-ubuntu    | no  | 3 | 0 | 0 | 0 | 0 | 3 | 0 |
evidence source: advisory artifact available; durable (R2) available; inbox unavailable (read-failed)
PR source head: unverified (live head unreadable)
"The merge decision belongs to `ci-gate` and the other required checks; this report makes none."
```

The deferred Windows and WSL2 rows report failures and unavailable cells without being
dispatched. The accepted gap is counted apart from passes.

**Guard-only dispatch (plan diff).** The script `/tmp/p6-scripts/guard_demo.py` calls the real
planner (`calculate_scope`, `apply_accepted_cells`, `build_owner_matrix`) through
`test_resolved_plan`'s fixture. The change is `schematic/gen/src/lib.rs` on a pull request,
plan v9, with `fresh_output_guards` = macos-latest and ubuntu-latest.

| | macOS owner | macOS executing cells | macOS build records | job_estimate | preflight_os |
| --- | --- | --- | --- | --- | --- |
| before reuse | packages `[schematic-gen]`, builds 1, `fresh_output_guard: true` | `schematic-gen/L1`, `schematic-gen/L2` | 1 | 7 | macos, ubuntu |
| after reusing every macOS test cell | packages `[]`, builds 0, `fresh_output_guard: true` | none | 0 | 6 | macos, ubuntu |

The macOS owner survives as a guard-only job: it is counted once and its runner is still
preflighted. Ubuntu is unchanged.

**Acceptance list (spec "Verification and acceptance") → evidence.**
- Same complete proof qualifies from local, remote and hosted producers; specific refusals:
  - `hosted::the_same_complete_work_from_a_hosted_rig_or_local_source_earns_the_same_qualification`;
  - `execution::each_execution_mismatch_is_refused_with_its_own_reason` (17 reasons: wrong
    architecture, native Windows versus WSL2, build identity, dirty or changing inputs,
    filtered subset, missing proof);
  - `capture::*` smoke reasons;
  - CLI `producers::a_rig_leg_is_judged_by_its_captured_facts_not_by_its_producer`.
- Native Windows qualifies, a native WSL2 run does not satisfy an archive-only cell, and
  archive consumers keep their relocation checks:
  - `execution::a_qualifying_proof_credits_native_windows_and_archive_wsl2`;
  - `producers::a_smoke_capture_never_publishes_and_a_native_wsl2_leg_is_smoke`;
  - `test_cross_check.test_a_native_wsl2_leg_is_announced_and_captured_as_smoke`;
  - `hosted::a_relocated_archive_qualifies_only_when_its_verification_accepted_it`;
  - observed: the Phase 5 native Windows and relocated WSL2 legs.
- Inputs, features, companions and backends, target kinds, narrowed filters, legacy data,
  unavailable reports; docs-only and merge commits reuse only equivalent inputs:
  - `input_identity::a_pass_is_reused_across_docs_only_commits_and_merges_and_refused_when_an_input_moves`;
  - `execution::backends_companions_and_proof_bytes_are_required_where_the_plan_names_them`;
  - `execution::an_exact_narrowed_pass_from_another_environment_must_satisfy_its_own_contract`;
  - `execution::a_legacy_pass_without_proof_keeps_its_standing_and_a_failing_proof_never_hides_a_failure`;
  - `evaluate::an_unavailable_attachment_keeps_a_failure_visible_and_proves_no_pass`.
- Newer failures, retries, unordered and divergent attempts; inbox failure during a read,
  after ingestion, and in both sources; legacy failure without proof; conflicting proof;
  freshness exhaustion:
  - `execution::retries_order_attempts_only_through_valid_links_or_ancestry`;
  - `inbox::an_inbox_failure_added_during_evaluation_is_read_before_the_pass_is_credited`;
  - `inbox::an_inbox_ref_removed_after_ingestion_is_credited_from_the_durable_copy`;
  - `inbox::an_attempt_in_both_the_inbox_and_the_bucket_is_one_candidate`;
  - `inbox::an_unreadable_inbox_keeps_a_stable_durable_failure_without_its_proof`;
  - `attempt_proofs::merge_dedupes_equal_proof_and_refuses_a_conflicting_one`;
  - `hosted::an_equal_duplicate_hosted_proof_collapses_and_a_conflicting_one_is_rejected`;
  - `inbox::an_inbox_that_changes_every_round_leaves_the_cell_unavailable`;
  - `evaluate::evidence_that_keeps_changing_is_unavailable_after_the_last_round`.
- Lint/check reuse needs verified command completion; all-reused runs keep dependent
  compilation, archive-path scans and the Schematic guard; empty guard selection; guard once
  with an archive build; old and new readers; staged rollout:
  - `qualification::scheduling_needs_a_qualifying_native_proof_and_release_keeps_exact_head_dependent_checks`;
  - `inbox::a_version_9_check_that_compiles_dependents_is_never_reused`;
  - `GuardOwnerTests.*` (5 + 1);
  - `ReportingFreshOutputGuardTests.{test_each_selected_producer_runs_the_guard_once,test_an_empty_or_unrelated_selection_runs_no_guard}`;
  - `ci_workflow_contracts::the_fresh_output_guard_keys_off_the_owner_flag_not_the_pruned_builds`;
  - `plan_generations::*`, `activation::*`;
  - the rehearsal above and the guard-only diff above.
- PRs show deferred evidence without scheduling it; missing, failing, conflicting and
  unavailable deferred evidence; a source change with no work in one environment; no effect
  on merge outcomes; approved gaps stay distinct:
  - `test_an_ordinary_pull_request_reports_every_environment_but_dispatches_two`;
  - `test_an_accepted_deferred_result_creates_and_removes_no_work`;
  - ci-rollup `advisory::*` (116, including "No cells required" for an environment with no
    requirements, and v8 byte identity);
  - `ci_workflow_contracts::the_advisory_report_reads_the_advisory_and_pr_heads_without_any_write`
    (`ci-reporting` stays outside `ci-gate`'s needs);
  - `release::an_accepted_capability_gap_does_not_count_for_release`;
  - the rendered report above.
- Portability on macOS, Linux, native Windows and WSL2: the Phase 5 table (all four green,
  same fixture suite including both lifecycle tests).

**Departures from the snapshot, and incomplete evidence.**
- Plan generation 9, not 8 (Phase 1 decision).
- The original Phase 3 implementation omitted hook command proof; the review-1 repair now records
  hook lint/check command observations and companion outcomes. The Phase 2 gap "inbox command collections
  are not verifier candidates" was closed in Phase 3 (`qualification/inbox.rs::command_candidates`,
  `inbox::an_inbox_command_observation_qualifies_through_the_shared_resolver_before_and_after_ingestion`).
- A bare standalone `just ci-local` on a clean committed branch now delegates to the hook
  and its private checkout. Explicit smoke and hand-fed plans remain smoke.
- Hosted producers now honor `evidence_writes`; refused runs also carry a marker that
  prevents status-artifact ingestion from restoring evidence writes.
- The `just ci-local --plan` preview under r2 now honors activation and withholds verification
  when credit is refused.
- Incomplete production evidence:
  - no hosted run has exercised a guard-only owner leg, the activation step or the advisory
    upload;
  - the Phase 5 rig legs were not published as reusable evidence, because each ran an
    uncommitted tree;
  - production is `paused` with no pin, so every step of the rollout above remains an operator
    or merge action.
- The six phase checkpoints:
  - Phases 1–5 are recorded in their sections' gates;
  - phase 6 is this section;
  - protocol generations: cell_record 1/2, attempt_proof 1, inbox_submission 1/2, hosted
    envelope 1/2, resolved plan 7/8/9, advisory 1;
  - observation identities are unchanged: collection 3, and proofs keyed by original ID
    (`capture::attempt_proof_writes_key_each_proof_by_its_original_id_and_bind_the_original_context`,
    `promotion_moves_an_attempt_proof_to_main_byte_for_byte`);
  - the merge gate is unchanged: `ci-gate` reads no plan, and `ci-reporting` is not in its
    needs;
  - no deployment activity is implied by fixture success.

### Gates (run by the orchestrator after every subagent finished; load average 5–15 on 10 cores)

- Scope check: `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3
  scripts/ci/affected_scope.py` reported `packages: [evidence-client, evidence-client-cli,
  test-toolkit, darkmatter]`, `change_class: package`, so the gates ran.
- `just test` in `evidence-client/`: 699 passed, 1 skipped, none at or above 5 s.
- `just lint` in `evidence-client/`: clean.
- `just test test-toolkit` (root): 599 passed, 4 skipped, none slow. It reads `CLAUDE.md` and
  `docs/cicd` through `ci_workflow_contracts`.
- darkmatter has about 12k tests, so only the binary that reads `docs/cicd` and `docs/topics` was
  run: `cargo nextest run -p darkmatter -E 'test(/^shipped_schema_corpus::/)'`, 11 passed.
- `python3 -m unittest test_schema.SchemaChangelogVersionTests`: 3 passed (`schema-versions.md`).
- Rehearsal tests: the 33 targeted nextest cases and the two seed cases above, all passed.
- `just slow-tests fresh`: exit 0. `git diff --check`: clean.
- Cross-OS: no leg was run. This phase changed only documentation and three comment-only Rust
  edits, so there is no new OS risk. The Phase 5 four-environment table still describes the code.
- The feature stays active and ready for review. No deployment step was taken.

### Review 2 record correction — 2026-11-21

The final departure inventory still described the original implementation after
the review-1 repairs had changed it: hook commands were recorded, a clean bare
`ci-local` delegated to the isolated hook, hosted writes honored activation, and
the plan preview withheld refused credit. Those statements are corrected above.
Verified by reading `scripts/ci-push/evidence.rs::local_activities`,
`just/ci-local.just`, the workflow write guards and refusal marker, and running
the evidence-client suite (732 passed) and hook tests (385 passed). The saved-push
paragraph also omitted the now-retryable positive remote rejection; the real
temporary-remote rejection/replay tests in `inbox.rs` passed in that suite.
Historical phase test counts and operator-state observations remain historical,
not claims about a new live deployment.
