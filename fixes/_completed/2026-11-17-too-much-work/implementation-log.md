---
spec: /Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/spec.md
plan: /Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/plan.md
implemented_by: claude/opus
started_phase: '1'
source_files_during_phase_1:
- .github/ci/schemas/contract.json
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/maintenance.rs
- ci-planner/lib/src/maintenance/sweep.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/tests/l1/context.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/maintenance.rs
- ci-planner/lib/tests/l1/policy.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/builds.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/maintenance.rs
- evidence-client/lib/src/plan_contract/reporting.rs
- evidence-client/lib/src/plan_contract/validate.rs
- evidence-client/lib/tests/l1/plan_contract.rs
- scripts/Cargo.toml
- scripts/ci/schema.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/sweep-tests.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/kache_recipe_contracts.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1:
- fixes/2026-11-17-too-much-work/baseline-selection.json
- fixes/2026-11-17-too-much-work/change-inventory.json
- fixes/2026-11-17-too-much-work/implementation-log.md
skills_files_updated_during_phase_1: []
packages:
- ci-planner
- ci-planner-cli
- evidence-client
- evidence-client-cli
- repo-deps
- test-toolkit
decisions_for_review:
- 'The plan format''s version number was not raised. The plan expected new plan shapes (checks-only cells, attached check records, the separate Cargo gap) to arrive with a version bump. They are admitted under the current versions 10 and 11 instead, as optional fields whose absence means what older plans already meant. The bump belongs with the Phase 2 task that joins producer contracts, because that is where readers start to depend on the new shapes. Alternative: bump now, which would force every stored-plan reader and fixture to move in Phase 1 with no reader yet using the new fields. To redo: if a bump is wanted here, raise the written version and add the new fields to that version''s field list.'
- 'Historical Phase 1 behavior: an unclaimed registration was reported by the registry audit rather than refused during planning. Review correction (2026-11-27): that is no longer the implementation. Applicable registrations must have a valid owner claim before a runnable plan is emitted; historical snapshots without the registration retain conservative ownership. Verified through the ownership audit in selection/scope.rs and the passing maintenance/policy/wiring scope tests in review-3.md.'
- 'A placeholder fixture runner, scripts/sweep-tests.sh, was created in Phase 1 even though the plan delivers the fixture script in Phase 2. The plan-time file check requires every bound file to exist, so without it the repository''s own plans would be refused. Every registered case exits with failure ("registered but has no fixture yet"), so nothing can pass without proof. Alternative: exempt the runner from the file check until Phase 2, which weakens the deletion guarantee. To redo: nothing; Phase 2 replaces the body.'
- 'The whole-binary reader of the root justfile in the repo-deps build tool tests was kept. Those tests run real `just` commands against a copy of the full justfile, so they cannot be narrowed to a few tests. As a result the saved pull request still builds one repo-deps archive on Ubuntu: builds drop from 4 to 3, not to the lower number the plan implied. Alternative: rewrite those tests to read a fixture justfile, which is a separate test-design change. To redo: narrow those tests, then re-run the replay.'
- 'One more justfile reader was made visible to the reader index: the test that checks the retired Python planner''s helpers are gone. The plan''s list did not name it, but it had the same hidden read. Alternative: leave it hidden, which keeps a justfile change from running it. To redo: nothing.'
- 'The Python plan validator (scripts/ci/schema.py) was brought fully level with the Rust rules in this phase. The plan put that mirror in Phase 2. It could not wait, because a repo-deps check suite validates live plans with the Python code and would fail on every new plan. The Python ownership test now accepts a registration compiled into the planner when the planner attaches it to the declaring package''s own cells. Alternative: keep Python behind and mark those suites failing, which turns CI red between phases. To redo: Phase 2''s "Validate companion results" task should treat this mirror as done and only add result validation.'
- 'The rule for the separate Cargo gap was loosened from "only on a running checks-only L1 cell" to "only on a checks-only L1 cell". Reusing earlier evidence keeps the WSL2 cell with its gap but stops it running, and the stricter rule rejected those valid plans. The gap describes the Cargo half whatever happens to the checks. To redo: if reuse should drop the gap, change the reuse step instead and restore the stricter rule.'
- 'A test reader merged into a checks-only cell makes that cell non-reusable, and checks-only records keep the planner''s ordinary reuse decision. The plan''s evidence-binding rule (Rule 9) is a Phase 2 task, so no new reuse semantics were invented here. To redo: Phase 2 binds reuse to the attachment''s inputs and cases.'
- 'A package stops counting as "already running its tests" for document readers only when it has L1 cells and all of them are checks-only. The first version required a Cargo L1 cell to exist, which changed behavior for packages whose cells are added later. Alternative: none that kept existing behavior. To redo: nothing.'
- 'The documentation pages describing plan fields and selection (including the schema version history, which still says checks-only cells are lint-only) were not updated. The plan gives every one of them to the Phase 3 "Document ownership rules" task, so they will lag the code until then. Alternative: update them now, which overlaps that task''s ownership. To redo: Phase 3 must cover the checks-only L1 cell, the attached check record, the separate Cargo gap, and the native reporting mode.'
- 'Hosted execution was not changed. The workflow projection, owner preflight, and outcome code still treat a checks-only L1 like an ordinary L1 when they count producer environments. That is the Phase 2 "Route hosted execution" task. To redo: that task must give checks-only cells a run path with no archive.'
- 'Before the parallel work started, one result layout was fixed for every producer and reader: each cell''s check results live under companions/<gate>/<package>/ in the cell''s report directory, as an expected listing (companions-expected.json) and a result file (companions.json), and each check is identified by a hash of its record exactly as the plan carries it. The plan named the two file names but not the directory or the identity. Alternative: a flat companions.json per stage, which collides when a local run stages several packages. To redo: change the path helpers in schema.py and evidence-client''s qualification/maintenance.rs together, plus the workflow upload paths.'
- 'Both current plan versions were raised, 10 to 12 and 11 to 13, rather than a single +1, because the planner writes two current generations (plain and reporting) and both can carry the new shapes. Older versions stay readable but now refuse every new shape, and the planner refuses (rather than silently upgrades) a request for an old version when the change needs a new shape. Activation now requires main''s pinned evidence client to advertise version 13. Alternative: one new number for the reporting route only, which would leave the default route unable to carry the checks-only cells. To redo: drop 12, make 13 the only new generation, and re-pin the fixtures.'
- 'Checks-only test cells, and a narrowed document-reader cell that shares its identity with the checks, are now marked reusable. This reverses the Phase 1 choice that such a merged cell is never reused. Reuse is safe now because the evidence verifier binds that proof to its own environment, the checks'' input files, and (for the merged cell) the exact tree and test filter. A cell carrying any older-style companion suite is still never reused, and lint cells are still never reused for scheduling. Alternative: keep them non-reusable, which reruns the Bash cases on every push even when nothing they read changed. To redo: restore the two reusable assignments in ci-planner selection/cells.rs and the test that pins them.'
- 'Historical Phase 2 behavior: hosted Bash-only rows omitted attempt proofs, which review-1.md correctly identified as incompatible with active-mode reuse. Review correction (2026-11-27): the repaired hosted producer now emits a toolchain-free attempt proof for a Bash-only cell, and the reporting reader accepts its companion-only contract. Cargo-bearing proofs retain their Rust/build requirements. Verified by the passing public hosted, capture, plan-generation, and qualification tests in review-3.md; the former claim that these readers currently reject the contract is obsolete.'
- 'The local runner treats the checks as real gates: they run in every plan-driven run (including dirty previews, where the result is feedback only), and a failed case or a missing result file fails the run, with none of the leniency older companion suites get for a missing local tool. The Bash cases need nothing beyond Bash and the repository. Alternative: run them only when staging proof for a push. To redo: gate the attachment branch in just/ci-local.just on proof staging.'
- 'The unconditional loop that ran eleven CI self-test files on every local plan-driven run was removed. Registered suites now run only when a planned cell names them. Two files had no other route (test_consolidation.py and test_evidence_index.py), so a new recipe, just test-ci-local-only, runs them. Alternative: fold them into the CI companion registry, which the earlier rulings deliberately avoided for these local-only tools. To redo: register them as companions or reinstate a smaller loop.'
- 'The sweep script''s behavior changed where its fixtures exposed defects: a failed free-space query now falls back to the tighter cap instead of killing the script; the free-space floor is read as base 10 with leading zeros, capped at 8796093022207 GiB, and its error message now states that range; free-space values that are not plain digits within Bash''s 64-bit range (for example +5 or 1e12) count as unavailable. The fixtures match the script''s log lines, so rewording them breaks the fixtures. Alternative: accept signed or exponent forms from df. To redo: widen canonical_decimal in scripts/sweep.sh and the space_malformed case.'
- 'The workflow decides that a lint row needs nextest when it carries the archive-path guard, recognized by the suite''s name, because the plan record does not say which suites need nextest. Alternative: add a requires-nextest flag to the suite registry and the plan record. To redo: add that field and read it in cell_contract.py.'
- 'When a hosted Bash-only row''s result file goes missing, the rollup grid can still show that cell as PASS, because its status was written as a success before completion was refused. The cell''s job fails, so the merge gate still blocks. Alternative: write the status only after completion succeeds, which changes the order of the existing status and completion steps for every row. To redo: reorder those steps in _package-ci.yml and _wsl-ci.yml.'
- 'Corrected in Phase 3: an earlier note here said the Python result validator was stricter than the Rust receipt reader. That is not so. Both require each case''s outcome ("pass" or "fail") and a non-negative duration, and the Rust reader also checks the suite outcome agrees with the cases (evidence-client qualification/maintenance.rs read_case_results). No decision remains here; the item is kept so the reviewer sees the correction.'
- 'Coverage certification moved from version 1 to version 2 (version 1 still accepted for history), and its stored artifacts are renamed ci-coverage-v2-*. The checks'' coverage digest hashes the content of every input file the checks read, not only their paths, so an edit to any of them reopens that coverage. Alternative: hash only paths and the check record, which would let an edited script inherit old coverage. To redo: change the maintenance digest in ci-planner selection/anchors.rs and evidence-client plan_contract/coverage.rs.'
- 'Some documentation pages were updated in this phase even though the plan gives documentation to Phase 3: the schema version tables and activation examples had to move with the version bump because existing drift tests compare them with the code. Other pages that say "version-11 plan" in general rules were left for Phase 3. Alternative: none that keeps the drift tests green. To redo: nothing.'
- 'Fixtures captured from the retired Python planner and emitter (hosted-emit and release-plan captures) keep their old version numbers and bytes; the five pre-push control plans were bumped by hand to version 12, since no generator exists and only the version differs. Alternative: regenerate all of them from the Rust planner, which would destroy the historical comparison they exist for. To redo: regenerate those fixtures and update their expectations.'
- 'The replay was kept reproducible as a small script in the fix directory (replay.py) with its output (replay-selection.json), rather than as commands in the log alone. It runs each scenario through both the local planning route and the hosted lookup-free route and compares them. Alternative: record only the commands and summary tables in the log, which is lighter but harder to re-run after the planner changes. To redo: delete the two files; the log tables stand on their own.'
- 'A documentation writer also corrected a sentence just outside the maintenance topic in docs/cicd/test-inputs.md: it named a nightly run, which no longer exists, as the backstop for narrowed tests on Windows and WSL2. It now names the post-merge run and says a narrowed test reaches those environments only when its package''s source next changes. Alternative: leave the old sentence for a separate docs fix. To redo: revert that paragraph.'
completed_phase: 3
source_files_during_phase_2:
- .github/ci/schemas/contract.json
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci.yml
- ci-planner/cli/src/main.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/projection/outcome.rs
- ci-planner/lib/src/projection/owners.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/tests/l1/adapter.rs
- ci-planner/lib/tests/l1/admission.rs
- ci-planner/lib/tests/l1/coverage_components.rs
- ci-planner/lib/tests/l1/decisions.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/maintenance.rs
- ci-planner/lib/tests/l1/projection.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/anchor_envelope.rs
- evidence-client/lib/src/contracts/original.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/anchors.rs
- evidence-client/lib/src/plan_contract/coverage.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/maintenance.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/maintenance.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/coverage_components.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/maintenance_evidence.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/promotion.rs
- just/ci-local.just
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/cell_contract.py
- scripts/ci/companion_suites.py
- scripts/ci/completion.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/hosted_observations.py
- scripts/ci/schema.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_companion_suites.py
- scripts/ci/test_completion.py
- scripts/ci/test_consolidation.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/workflow_reading.py
- scripts/cross-check.sh
- scripts/sweep-tests.sh
- scripts/sweep.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_2:
- .github/ci/schemas/README.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- fixes/2026-11-17-too-much-work/implementation-log.md
- fixes/2026-11-17-too-much-work/plan.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/os/build-hosts.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_3:
- evidence-client/lib/src/anchors/certify.rs
- fixes/2026-11-17-too-much-work/replay.py
docs_updated_during_phase_3:
- .github/ci/README.md
- .github/ci/schemas/README.md
- ci-planner/docs/overview.md
- ci-planner/docs/plan-reuse.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/cicd/test-inputs.md
- docs/kache-strategy.md
- docs/topics/ci-cd.md
- evidence-client/docs/anchors.md
- evidence-client/docs/contracts.md
- evidence-client/docs/hosted.md
- evidence-client/docs/overview.md
- evidence-client/docs/recording.md
- fixes/2026-11-17-too-much-work/implementation-log.md
- fixes/2026-11-17-too-much-work/plan.md
docs_created_during_phase_3:
- fixes/2026-11-17-too-much-work/replay-selection.json
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/ci-cd.md
source_code:
- .github/ci/schemas/contract.json
- .github/workflows/_package-ci.yml
- .github/workflows/_wsl-ci.yml
- .github/workflows/ci.yml
- ci-planner/cli/src/main.rs
- ci-planner/cli/tests/l1/wiring.rs
- ci-planner/lib/src/lib.rs
- ci-planner/lib/src/maintenance.rs
- ci-planner/lib/src/maintenance/sweep.rs
- ci-planner/lib/src/policy.rs
- ci-planner/lib/src/policy/package.rs
- ci-planner/lib/src/policy/suites.rs
- ci-planner/lib/src/projection.rs
- ci-planner/lib/src/projection/outcome.rs
- ci-planner/lib/src/projection/owners.rs
- ci-planner/lib/src/selection/anchors.rs
- ci-planner/lib/src/selection/builds.rs
- ci-planner/lib/src/selection/cells.rs
- ci-planner/lib/src/selection/scope.rs
- ci-planner/lib/src/tables.rs
- ci-planner/lib/tests/l1/adapter.rs
- ci-planner/lib/tests/l1/admission.rs
- ci-planner/lib/tests/l1/context.rs
- ci-planner/lib/tests/l1/coverage_components.rs
- ci-planner/lib/tests/l1/decisions.rs
- ci-planner/lib/tests/l1/main.rs
- ci-planner/lib/tests/l1/maintenance.rs
- ci-planner/lib/tests/l1/policy.rs
- ci-planner/lib/tests/l1/projection.rs
- ci-planner/lib/tests/l1/reference.rs
- ci-planner/lib/tests/l1/selection.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/lib/src/anchors.rs
- evidence-client/lib/src/anchors/certify.rs
- evidence-client/lib/src/anchors/coverage.rs
- evidence-client/lib/src/anchors/evaluate.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/contracts/anchor_envelope.rs
- evidence-client/lib/src/contracts/original.rs
- evidence-client/lib/src/hosted.rs
- evidence-client/lib/src/plan_contract.rs
- evidence-client/lib/src/plan_contract/anchors.rs
- evidence-client/lib/src/plan_contract/builds.rs
- evidence-client/lib/src/plan_contract/cells.rs
- evidence-client/lib/src/plan_contract/coverage.rs
- evidence-client/lib/src/plan_contract/fields.rs
- evidence-client/lib/src/plan_contract/maintenance.rs
- evidence-client/lib/src/plan_contract/reporting.rs
- evidence-client/lib/src/plan_contract/validate.rs
- evidence-client/lib/src/promotion.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/maintenance.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording/staged.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/coverage_components.rs
- evidence-client/lib/tests/l1/differential.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/maintenance_evidence.rs
- evidence-client/lib/tests/l1/plan_contract.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/plan_transport.rs
- evidence-client/lib/tests/l1/promotion.rs
- fixes/2026-11-17-too-much-work/replay.py
- just/ci-local.just
- scripts/Cargo.toml
- scripts/ci-push/documents.rs
- scripts/ci-push/evidence.rs
- scripts/ci-push/integration/evidence_fixture.rs
- scripts/ci-push/mod.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/cell_contract.py
- scripts/ci/companion_suites.py
- scripts/ci/completion.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/hosted_observations.py
- scripts/ci/schema.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_companion_suites.py
- scripts/ci/test_completion.py
- scripts/ci/test_consolidation.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_reuse_validation.py
- scripts/ci/test_schema.py
- scripts/ci/workflow_reading.py
- scripts/cross-check.sh
- scripts/sweep-tests.sh
- scripts/sweep.sh
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/kache_recipe_contracts.rs
documentation:
- .claude/skills/os/build-hosts.md
- .claude/skills/os/wsl.md
- .claude/skills/rust-devops/ci-cd.md
- .github/ci/README.md
- .github/ci/schemas/README.md
- ci-planner/docs/overview.md
- ci-planner/docs/plan-reuse.md
- docs/cicd/evidence.md
- docs/cicd/schema-versions.md
- docs/cicd/test-inputs.md
- docs/kache-strategy.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/anchors.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/overview.md
- evidence-client/docs/promotion.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- fixes/2026-11-17-too-much-work/baseline-selection.json
- fixes/2026-11-17-too-much-work/change-inventory.json
- fixes/2026-11-17-too-much-work/implementation-log.md
- fixes/2026-11-17-too-much-work/plan.md
- fixes/2026-11-17-too-much-work/replay-selection.json
phase_result:
  phase: 3
  status: complete
  checks:
  - command: just test (ci-planner/)
    outcome: passed
    evidence: 797 passed, none at or above 5 s
  - command: just lint (ci-planner/)
    outcome: passed
    evidence: clean
  - command: just test (evidence-client/)
    outcome: passed
    evidence: 1342 passed, 2 skipped, none at or above 5 s
  - command: just lint (evidence-client/)
    outcome: passed
    evidence: clean
  - command: just check-tier-coverage ci-planner / evidence-client
    outcome: passed
    evidence: 0 stranded each
  - command: just test repo-deps
    outcome: passed
    evidence: 1174 passed, 1 skipped, none at or above 5 s
  - command: BISCUIT_TEST_NARROW='<ci_workflow_contracts | kache_recipe_contracts | archive_path_guard>' just _test test-toolkit
    outcome: passed
    evidence: 338 passed, none at or above 5 s
  - command: BISCUIT_TEST_NARROW='<2 shipped_schema_corpus tests>' just _test darkmatter
    outcome: passed
    evidence: 2 passed
  - command: just test-githooks
    outcome: passed
    evidence: 1 + 396 + 84 passed
  - command: python3 -m unittest discover -s scripts/ci
    outcome: failed
    evidence: 1823 run; test_distribution failed to import semver on this host (pre-existing, untouched); this is an unsuccessful run
  - command: companion runner sweep L1 on macOS, build-linux, build-wsl (+ completion.py)
    outcome: passed
    evidence: 14/14 cases and complete on each; macOS /usr/bin/time -p real 7.43 s
  - command: just cross-check ci-planner --os windows
    outcome: passed
    evidence: 771 passed on build-win
  - command: git diff --check (excluding features/)
    outcome: passed
    evidence: clean
implemented: true
---

# Implementation Log for 2026-11-17-too-much-work (3 phases)

## Phase 1

### Baseline (Wave 1, captured before any planner edit)

- Saved inventory: `fixes/2026-11-17-too-much-work/change-inventory.json`
  (base `3f3910c3`, head `2373e587`, merge `39ec96b8`, event
  `pull_request`, four modified paths, empty deleted and renamed-from
  lists). `git diff --name-status` over base..head and merge^1..merge both
  report exactly the four `M` paths.
- Machine-readable baseline: `fixes/2026-11-17-too-much-work/baseline-selection.json`.
- Planner: `ci-planner 0.1.0`, built unmodified from source revision
  `23da7df1186fabca1b6acd7db7566f4b504af810` (binary SHA-256
  `ba553315…a23eaf`, kept at `/tmp/too-much-work-baseline/ci-planner-pristine`
  for this session). Environment table `.github/ci/environments.json`
  SHA-256 `de36412a…5e7c0d`. Plan generation 10.
- Request: `ci-planner select --repo . --event pull_request --resolved-plan
  --base <base> --head <head> --plan-out <file> -- <paths>`. `select`
  applies no evidence (no `--accepted-cells`) and performs no shared lookup
  (that is `resolve`), so this is the pristine selection.
- Scheduled environments: `ubuntu-latest`, `macos-latest` (Windows and WSL2
  deferred to post-merge for a pull request).

PR projection (all four paths): 5 executing cells, 4 archive builds.

| Cell | Work |
| --- | --- |
| repo-deps / ubuntu-latest / lint | Clippy over lib, bin, test; no companions |
| repo-deps / ubuntu-latest / L1 | full L1 plus 28 companions (`artifact-publisher`, `distribution`, 26 `test_*.py` suites) |
| repo-deps / macos-latest / L1 | full L1, no companions |
| darkmatter / ubuntu-latest / L1 | narrowed: `shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively`, `shipped_schema_corpus::shipped_markdown_named_type_references_resolve` |
| test-toolkit / ubuntu-latest / L1 | narrowed: 10 units (4 exact `ci_workflow_contracts` tests, exact `kache_recipe_contracts::justfile_carries_no_stale_kache_policy_text`, five whole binaries `kache_{ensure,host,init,recipe,status}_contracts`) |

Builds: darkmatter@ubuntu, repo-deps@ubuntu, repo-deps@macos,
test-toolkit@ubuntu, each consumed only by its own L1 cell.

The plan's planning-checkout run counted 21 companions on the Ubuntu
repo-deps L1; the landed Rust planner counts 28 because more Python suites
were registered to `repo-deps` during the prerequisite. The cell and build
counts match.

`justfile`-only projection: 2 executing cells, 2 builds. test-toolkit
Ubuntu L1 with the same 10-unit filter, and **repo-deps Ubuntu L1 narrowed
to the whole `repo-deps::bin/ci-build` binary**. The plan did not list the
second reader: `scripts/ci-build-archive-tests.rs` passes
`repo_root().join("justfile")` to real `just --justfile` recipe runs from the
shared helpers `recipe_path` and `tier_filter_for`, so the scanner widens it
to the binary. In the full PR projection it was hidden inside the ordinary
full repo-deps L1. Once `scripts/sweep.sh` stops selecting repo-deps
broadly, this reader keeps a narrowed repo-deps Ubuntu L1 (and its Ubuntu
archive) for the PR inventory; see decisions.

### Reader edges (Wave 1)

- `tools/test-toolkit/tests/kache_recipe_contracts.rs`: `recipe` now takes
  the borrowed justfile text; each of its six callers reads
  `repo_root().join("justfile")` itself. The seventh test
  (`justfile_carries_no_stale_kache_policy_text`) is unchanged. Assertions
  are unchanged.
- `tools/test-toolkit/tests/ci_workflow_contracts.rs`:
  `init_owns_the_kache_host_setup_through_the_ensure_step` reads the root
  text with `fs::read_to_string(repo_root().join("justfile"))` and passes it
  to `justfile_corpus(&str)` (the corpus still reads each `import`ed file
  dynamically). `kache_has_a_single_version_floor`,
  `packages_declaring_native_deps_are_provisioned_from_the_closure`,
  `just_commit_is_deterministic_under_ci`, and
  `distribution_suites_run_through_the_registered_companion_recipe` read the
  root justfile the same way, keeping the CRLF normalization the old `read`
  helper applied. Not in the plan's list but the same defect:
  `the_python_planner_and_its_helpers_are_retired` also reads the root
  justfile through `read("justfile")`, invisible to the index; it now spells
  the root join too.
- Verified with the unmodified planner's test-input selector
  (`ci-planner select … -- justfile`). The test-toolkit filter went from 10
  units to 22: `kache_recipe_contracts` is now its 7 exact tests instead of a
  whole binary, and 6 `ci_workflow_contracts` tests that read the justfile
  but were never selected by a justfile change are now exact predicates. The
  four whole-binary units (`kache_{ensure,host,init,status}_contracts`)
  remain, because `KacheHostFixture` copies the complete root justfile for
  real recipe runs. `repo-deps::bin/ci-build` remains whole-binary for the
  same reason (real `just --justfile` runs from shared helpers).
- `cargo nextest run -p test-toolkit -E '<the 13 edited tests>'`: 13 passed.
- Existing scanner cases already exercise a transclusion
  (`transclusion_reaches_through_documents`,
  `a_test_reading_a_transcluding_document_reads_its_fragments`), a shipped
  embed (`an_include_in_shipped_code_is_product_source`,
  `an_embed_in_a_target_ci_does_not_build_is_still_product`), declared
  source inputs (`declared_source_inputs_*`, `source_input_units`), internal
  prompt exclusion, and deleted/renamed reader lookups; they run in the
  ci-planner gate below.

### Register sweep checks (Wave 1, after the reader edges)

**What landed.**

- Typed registration: `ci-planner/lib/src/maintenance.rs` (the
  `MaintenanceSuite`/`MaintenanceGate` types, trigger and suppression
  helpers, attachment records, registry and snapshot checks) and
  `ci-planner/lib/src/maintenance/sweep.rs` (the `sweep` entry: owner
  `repo-deps`, scripts `scripts/sweep.sh` and `scripts/sweep-tests.sh`, a
  lint gate `bash -n scripts/sweep.sh` on Ubuntu, an L1 gate
  `bash scripts/sweep-tests.sh` on Ubuntu, macOS, and WSL2 with the 14
  exact Phase 2 case IDs, and the supporting inputs its evidence binds).
  `tables::suite_registry()` merges each registration as a
  `kind: "maintenance"` entry after the JSON table; `SUITE_KINDS` gains
  `maintenance`.
- Metadata claim: `scripts/Cargo.toml` adds `"sweep"` to repo-deps'
  `companion-suites`. A registration is in force only while its owner
  claims it; an unclaimed one is a registry defect reported by
  `validate_suite_registry` (the audit), and a claim by another package is
  the existing ownership error.
- Resolved-plan contract (Rust `evidence-client` and the Python mirror in
  `scripts/ci/schema.py`): `companions_only` is now allowed on lint and L1;
  a companion-only L1 has no profile, filter, build, backends, or target
  kinds; a `maintenance` attachment has exactly `cases` and `inputs`,
  canonical sorted inputs, sorted lowercase case IDs (none on lint, at
  least one on L1), and a nonblank recipe; `cargo_gap` (new optional field
  on cells and reporting coverage, regenerated into
  `.github/ci/schemas/contract.json`) is a governed, unexpired gap allowed
  only on a companion-only L1 and never beside `gap`. A companion-only row
  reports in `native` mode.
- Selection union (`selection/scope.rs`, `cells.rs`, `builds.rs`,
  `anchors.rs`): a registered script is removed from directory ownership; a
  triggered registration whose owner has no other selected work produces a
  maintenance-only record whose cells are companion-only lint and L1 cells
  with no build. A narrowed reader of the same identity merges into the
  companion-only cell instead of creating a duplicate. A guard owner that is
  also a maintenance owner folds the archive guard into its lint cell. A
  changed dependency upgrades the owner's companion-only lint cell to Clippy
  over the owner. Under a governed toolchain gap (WSL2 on full runs) the
  owner's L1 there becomes a companion-only cell carrying `cargo_gap`, so the
  Bash cases still run. Every active registration's inputs are checked
  against the snapshot once per plan; a deleted or renamed script whose
  registration survives refuses the plan by path.
- `scripts/sweep-tests.sh`: a dispatch skeleton naming every registered case;
  each case exits 1 ("registered but has no fixture yet") until Phase 2
  writes the fixtures, so nothing passes vacuously.
- Embedded identity: the new sources sit under the hashed
  `ci-planner/lib/src/**` and `evidence-client/lib/src/plan_contract/**`
  trees, so `IMPLEMENTATION_SHA256` changed on its own; the context digest
  test now lists the three new files.

**Requirement → test mapping** (`ci-planner/lib/tests/l1/maintenance.rs`
unless noted).

| Control | Test |
| --- | --- |
| Registration shape, exact case IDs, merged registry | `the_shipped_registrations_are_sound_and_feed_the_suite_registry` |
| Invalid registrations (temporary candidate copies) | `a_defective_registration_is_named_before_any_plan_runs` |
| Exact trigger paths | `exact_paths_trigger_a_registration_and_nothing_else_does` |
| Per-environment attachments, no Windows/macOS lint | `an_attachment_carries_its_cases_and_bound_inputs_on_registered_environments_only` |
| Metadata claim, unclaimed/misclaimed | `the_repository_claims_the_sweep_registration_exactly_once`, `an_unclaimed_or_misclaimed_registration_is_a_registry_defect`, `an_unclaimed_registration_selects_nothing_and_leaves_broad_ownership`, `policy::suites_the_shipped_registry_validates_against_its_own_owners` |
| Script-only (no Clippy, archives, dependents, unrelated companions) | `a_sweep_only_pull_request_selects_its_focused_checks_and_no_owner_rust_work` |
| Fixture-only and registry-only | `the_fixture_runner_and_the_registration_record_select_the_same_checks` |
| Event scheduling (PR vs push, WSL2, no Windows) | `the_event_schedule_decides_where_the_bash_cases_run_and_windows_never_gets_one` |
| Deletion / rename refusal and old-name selection | `a_removed_or_renamed_script_with_a_surviving_registration_is_refused_by_path`, `a_deleted_script_alone_selects_its_checks_while_the_registration_still_binds_a_file` |
| Rust-only and mixed source, unique cells | `owner_rust_source_keeps_its_gates_and_runs_the_checks_beside_them` |
| CI-only, unregistered scripts, independent PowerShell | `unregistered_scripts_ci_inputs_and_the_powershell_sweep_keep_broad_ownership` |
| Mixed document input (narrowed reader merge) | `a_changed_document_read_by_the_owner_shares_the_ubuntu_cell_with_the_checks` |
| Full scope, WSL2 `cargo_gap`, reporting mode | `a_full_run_attaches_the_checks_and_wsl2_runs_them_beside_its_governed_cargo_gap` |
| Owner release readiness | `a_release_readiness_plan_for_the_owner_includes_the_checks` |
| Archive guard beside the checks, incl. deletion | `the_archive_guard_keeps_its_cell_beside_the_checks` |
| Dependent owner compiled in its lint cell | `an_owner_that_depends_on_changed_source_compiles_in_its_own_lint_cell` |
| Snapshot binding in this repository | `every_input_the_sweep_registration_binds_is_a_file_in_this_repository` |
| Plan contract (marker, attachments, `cargo_gap`, reporting mode) | `evidence-client/lib/tests/l1/plan_contract.rs` `maintenance_attachments::*` and the reporting-mode test; Python `test_schema.py`, `test_resolved_plan.py` |
| Embedded identity | `context::the_embedded_digest_is_the_framed_selection_sources` |
| Frozen Python-parity corpus unchanged | `reference::*` (all cases replay byte-for-byte) |

**Replay of the saved inventory** (`ci-planner select … -- <PR #154 paths>`
with the final planner): five executing cells — repo-deps Ubuntu lint
(companion-only, `sweep`), repo-deps Ubuntu L1 (`sweep` plus the narrowed
`repo-deps::bin/ci-build` reader, one build), repo-deps macOS L1
(companion-only, no build), and the unchanged darkmatter and test-toolkit
narrowed cells — with 3 builds (baseline 4) and no Python companion. A
sweep-only push plans four companion-only cells (Ubuntu lint; Ubuntu,
macOS, WSL2 L1) and zero builds.

**Fixes during verification.**

- Making "covered by an L1 gate" depend on a Cargo L1 cell regressed a
  record that has no cells yet; the exclusion now applies only when the
  package's L1 cells exist and are all companion-only.
- `cargo_gap` was first restricted to executing cells; evidence reuse keeps
  the companion-only WSL2 cell with its gap, so the rule is now "companion-only
  L1", in Rust and Python.
- Python `schema.py` had to mirror the new rules in this phase (not Phase 2)
  because `test_resolved_plan.py`, a repo-deps companion, validates live
  plans with it; its ownership test now accepts a compiled registration
  that the planner attaches to the declarer's own cells.
- Two policy tests updated for the `maintenance` kind in the closed
  vocabulary; one Python test updated for companion-only L1.

**Gates.**

- `just test` in `ci-planner/`: 779 passed, none slow.
- `just lint` in `ci-planner/` and `evidence-client/`: clean;
  `cargo clippy -p ci-planner -p evidence-client --all-targets -D warnings`
  clean.
- `just test` in `evidence-client/`: 1299 passed, 2 skipped, none ≥ 5 s.
- Dependents (targeted, both > 200 tests): repo-deps `bin/ci-rollup`,
  `ci-push`, `bin/ci-build`, and plan/contract/companion/reporting/schema
  tests: 739 passed; one `slow_`-tier test
  (`slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout`)
  timed out because the explicit binary filter bypassed L1's slow exclusion —
  it is not an L1 test and builds real archives in untouched code. test-toolkit
  `ci_workflow_contracts`, `kache_recipe_contracts`, `archive_path_guard`
  (L1 filter): 331 passed; `cargo clippy -p test-toolkit --tests -D warnings`
  clean.
- Python companions: `test_schema.py` (234), `test_companion_suites.py` (14),
  `test_resolved_plan.py` (133), `test_completion.py` (81),
  `test_ci_local.py` (141), `test_ci_planner_launcher.py` (9): all OK.
## Phase 2

### Shared maintenance result contract (decided before Wave 2)

Every Phase 2 slice (runner, completion, rollup, local and hosted routing,
evidence recording) reads and writes this one layout. It is recorded here
first so parallel slices agree.

- **Cell stage.** For a cell `{package, environment, gate}`, the companion
  runner's per-cell directory is `<stage>/companions/<gate>/<package>/`,
  where `<stage>` is the cell's JUnit staging root (`BISCUIT_JUNIT_STAGE_DIR`
  hosted, the run's report directory locally). Paths recorded anywhere
  (completion `reports`, receipt `report`) are relative to `<stage>`:
  `companions/<gate>/<package>/companions.json`.
- **`companions-expected.json`** (written by the runner before running
  anything, canonical JSON):
  `{"cell": "<pkg>/<env>/<gate>", "suites": {"<name>": {"identity": "<hex>",
  "recipe": "<plan recipe>", "cases": [..]}}}`. Every attached companion is
  listed; `cases` appears only for a `maintenance` attachment (empty on lint).
  `identity` is `sha256(canonical(record))` of the companion record exactly as
  the plan carries it (Python `schema.identity(schema.canonical(record))`,
  Rust `identity(&canonical(..))` as in `qualification/plan.rs::read_companion`).
- **`companions.json`** (written atomically after the run): the existing map
  keyed by suite name. An ordinary companion keeps its legacy entry shape. A
  maintenance entry adds `cell`, `identity`, and:
  - L1: `counts` `{total, passed, failed, skipped, errored}` and `cases`
    `{"<case>": {"outcome": "pass"|"fail", "duration_s": n}}`, one process
    per planned case (`<recipe> <case>`); suite `outcome` is `success` only
    when every planned case passed.
  - lint: no `counts`/`cases`; `reason` is
    `"a syntax check reports no test count"`.
- **Validation (completion, rollup, receipt).** A maintenance result passes
  only when `cell` and `identity` match the plan, `cases` keys equal the
  planned cases exactly, every case is `pass`, and counts equal
  `{total: n, passed: n, failed: 0, skipped: 0, errored: 0}`. Missing file,
  missing suite, extra or missing case, `skip`, a failed case, or
  inconsistent counts refuse the cell. A companion-only L1 needs no nextest
  manifest; a mixed cell needs both the nextest listing and the case result.
  The completion record lists the staged `companions.json` path in `reports`.

### Exercise sweep policy (Wave 2)

- `scripts/sweep-tests.sh` implements all 14 registered cases (IDs unchanged
  from `maintenance/sweep.rs`). Each case runs the real `scripts/sweep.sh`
  under `env -i` with fixture-owned HOME, XDG dirs, CARGO_HOME,
  CARGO_TARGET_DIR, TMPDIR, cwd and `SWEEP_ORPHAN_DIRS`, in a temp root whose
  path contains a space. `cargo`, `df`, `du`, `tmutil` are argv-logging Bash
  stubs (one shared program, symlinked, because each freshly created
  executable cost ~0.1 s on first run on macOS); `awk cat dirname find grep
  head rm sort` are links to the real tools. An external Cargo-tagged
  sentinel and an unrelated file must survive every case.
- Results: macOS `/bin/bash` 3.2.57 14/14 (slowest `configuration_overrides`
  1.45 s), Homebrew bash 5.3.20 14/14, `build-linux` bash 5.2.37 / GNU
  findutils 4.10.0 14/14. `bash -n` clean for both scripts.
- Against HEAD's `sweep.sh`, 5 cases fail (`space_query_failed`,
  `configuration_invalid_floor`, `configuration_overrides`,
  `space_above_floor`, `space_malformed`); the other 9 were shown
  load-bearing by mutation of temp copies (`>`→`>=` budget, kache kind
  ignored, floor comparison, pass order swapped, orphan dirs ignored,
  CARGO_TARGET_DIR unprotected, time override ignored, budget summed per
  root, tmutil dropped, `deps/` deleted).

**Observable behavior changes in `scripts/sweep.sh`:**

1. A failing `df` no longer terminates the script under `set -euo pipefail`;
   its output is discarded even when numeric, and the 120 GB pressure cap
   runs with "free space unavailable".
2. `SWEEP_MIN_FREE_GIB` is read base-10 with leading zeros allowed (`010` is
   10; `08`/`09` used to crash, `010` used to be octal 8).
3. Floors above 8796093022207 GiB exit 2 before any work (previously they
   overflowed in KiB and the sweep proceeded). The message is now
   "SWEEP_MIN_FREE_GIB must be an integer from 0 to 8796093022207, got: …".
4. Free-space values outside Bash's signed 64-bit range take the unavailable
   branch instead of wrapping; zero-padded values are read base-10.
5. Omitted/empty floor still means 100 GiB; cap, age and incremental
   overrides unchanged.

**Left as found (not demonstrated by a registered case):**
`SWEEP_INCREMENTAL_MAX_GIB` still enters arithmetic directly (octal on a
leading zero); a failing `du` inside the census/incremental pipelines would
end the script under `pipefail`; the bare `cd` used to resolve protected
paths prints when `CDPATH` is exported (the fixture runs with `CDPATH=`).
Phase 3 docs must state the floor range and the failed-`df` fallback in
`docs/kache-strategy.md`.

### Validate companion results (Wave 2)

- `companion_suites.py`: new `--stage STAGE` (needs `--plan`/`--package`)
  writes `STAGE/companions/<gate>/<package>/companions-expected.json` before
  running and `companions.json` atomically after; `--out` still receives the
  same map. With `--plan`, records come only from the plan (registry read only
  for `node`), and `--suites` may be omitted to run every record on the cell.
  Maintenance L1 runs `<recipe> <case>` once per planned case; maintenance
  lint runs once with the syntax no-count reason. A malformed plan attachment
  exits 2 and runs nothing. Ordinary companions unchanged.
- `completion.py`: a companion-only L1 completes with no nextest listing; a
  mixed cell needs both the listing and the case results; maintenance results
  are read from the stage (in place or under `junit-<pkg>-<gate>-<env>/`),
  ordinary ones from `--companions`; `reports` cites
  `companions/<gate>/<package>/companions.json`. Completion-record schema
  unchanged (`nextest_version` was already optional).
- `schema.py`: shared `maintenance_result_problems` /
  `maintenance_listing_problems` (one validator for the whole input matrix),
  `companions_expected`, `companion_identity`, stage-path helpers.
- `ci-rollup.rs`: a companion-only L1 is judged from its own producer status
  (like a companion-only lint), its completion must cite and upload the staged
  case report, a mixed cell needs both reports, and the companion column shows
  case counts.
- Deviation: `companions-expected.json` lists the records the invocation runs
  (ci-local runs `archive-path-guard` separately), so completion compares only
  the listing's maintenance entries with the plan.
- Verification: `test_companion_suites.py` 20 OK, `test_completion.py` 90 OK,
  `test_schema.py` 246 OK, `test_resolved_plan.py` 133 OK; `cargo nextest run
  -p repo-deps --no-default-features --bin ci-rollup` 434 passed; clippy
  `-p repo-deps --all-targets -D warnings` clean. A real `select -- scripts/sweep.sh`
  plan's lint cell ran through `--stage` and `completion.py` end to end.

### Qualify companion proof — Rule 9 evidence binding (Wave 3)

- New `evidence-client/lib/src/qualification/maintenance.rs`:
  `maintenance_gate_identity(git, plan, planned, head)` = SHA-256 of canonical
  `{domain: "maintenance-gate-input/v1", environment, gate, mode
  ("companions-only"|"mixed"), test_filter?, attachments: sorted [{name,
  identity (read_companion's record hash), inputs (gate_input_identity over
  exactly maintenance.inputs)}], ordinary? (mixed only: the Cargo gate input
  identity, or tree-<tree> without a declared closure)}`, stored in the
  existing `gate_input_identity` field and lookup namespace; a strict
  `companions.json` reader and stage path helpers.
- Recorder (`recording/staged.rs`): a companion-only L1 has no
  `manifest.jsonl` record; it is discovered from executing companion-only plan
  cells of the receipt environment with staged files. Receipt cell: `report`
  `companions/L1/<pkg>/companions.json`, counts from cases, failing cases in
  `failed_tests` as `<suite>::<case>`; missing results → `fail`/`partial`;
  malformed results → located error and no receipt. Mixed cells aggregate the
  nextest report and case results once, keep `test_filter`, and name
  `companions.json` as `report`. Ordinary receipts keep nextest report names.
- Hosted (`hosted.rs`, `contracts/original.rs`): a case-only proof (no
  `nextest_version`, no `target`, has `expected_listing_digest`) is admitted;
  mixed requires both nextest proof and the case report; historical shapes and
  messages unchanged (frozen `v-proof-empty-object` corpus).
- Qualification (`qualification/{plan,mod,lookup,resolve,commands,execution}.rs`):
  same-environment lookup only for maintenance cells; recorded identity
  verified even on exact tree; reverse direction refused (a receipt whose
  `report` is `companions.json` never satisfies a plain L1, including after
  the registration is removed); mixed narrowed cells need exact tree + filter;
  legacy non-reusable companion keeps the cell non-reusable; maintenance lint
  reusable only for release readiness through `resolve_command_proofs`; no
  companion-only result supplies compile coverage.
- Docs: `evidence-client/docs/{qualification,hosted,cli}.md` gained the
  maintenance-cell rules and reason codes.
- Tests: `evidence-client/lib/tests/l1/maintenance_evidence.rs` (23 tests:
  identity binding, lookups, same-env reuse, changed script/fixture/runner/
  registration miss, exact-tree old invocation, wrong host, provisional run,
  missing results, historical receipt control, reverse direction, mixed
  narrowed, no compile coverage, lint release reuse, recorder ×6, hosted ×2,
  robustness 21 mutations + duplicate keys).
- Verification: two targeted nextest filters over evidence-client, 720 + 421
  passed; clippy `-p evidence-client --all-targets -D warnings` clean;
  `cargo check -p evidence-client-cli -p repo-deps` clean.
- Carried to "Join producer contracts": the planner still emits
  `reusable: false` on maintenance-only L1 cells; Python
  `schema.validate_observation` lacks the case-only proof rule; promotion
  (`promotion.rs::compare`) promotes maintenance evidence only by exact-tree
  key; v2 attempt proofs cite only top-level artifact members, not nested
  `companions/...` paths.

### Qualify companion proof — Rule 10 coverage anchors (Wave 3)

- Shared reader `evidence-client/lib/src/plan_contract/coverage.rs`
  (`digest_map`, `entry_components`, `component_contract`,
  `proven_components`, `read_component_coverage`).
- Digests: ordinary = unchanged legacy `coverage_contract` over the cell with
  maintenance companions removed (checked equal to the pristine whole-cell
  digest from a `git archive HEAD` copy for macOS L1, Ubuntu L1, Ubuntu lint);
  maintenance = `identity(canonical({domain: "coverage-maintenance/v1",
  package, environment, gate, attachments: sorted [{name, recipe, cases,
  environments, inputs: {paths, identity: implementation_digest(LF-normalized
  content)}}]}))`; aggregate `contract` = `identity(canonical(components))`.
- Plan fields (optional, plan generation unchanged): `required_cells[].components`
  on maintenance-bearing keys only (a `cargo_gap` cell carries only
  `maintenance`), and `component_coverage: [{package, gate, selected,
  inherited}]`. Certification schema 1 → 2 with 1 admitted as historical
  (`HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS`); `COVERAGE_POLICY_VERSION` stays
  1; certification artifacts become `ci-coverage-v2-*`. Python mirror in
  `schema.py`; `contract.json` regenerated.
- Planner `apply_policy_delta` replacement (`selection/anchors.rs`, wired in
  `scope.rs`): an old whole-cell digest equal to today's ordinary digest
  proves that component alone; a sweep-only diff keeps the focused cell on a
  covered ordinary component and schedules the full gate as anchor policy debt
  when it is uncovered; blocked inherited components reopen the whole key.
- Certifier (`anchors/{certify,coverage,evaluate}.rs`, `anchors.rs`,
  `contracts/anchor_envelope.rs`): each component must be selected and backed
  by execution/reuse or inherited from the bound prior anchor; a missing
  component refuses full certification; a pure focused run or a narrowed
  filter never proves the ordinary component.
- The policy identity already covers the registry (`ci-planner/lib/src/**`
  is hashed into `IMPLEMENTATION_SHA256`; `gate-input-policy.json` is in
  `POLICY_INPUTS`).
- Tests: `ci-planner/lib/tests/l1/coverage_components.rs` (9) and
  `evidence-client/lib/tests/l1/coverage_components.rs` (11): old anchor, unchanged
  anchor, changed check contract, pure focused run (covered and uncovered
  ordinary), mixed run, WSL2 cargo gap, reopen on blocker, unrelated keys
  keep the legacy shape, component-map input matrix, v1/v2 certification;
  Python `test_component_entries_are_admitted_only_from_version_2`.
- Verification: ci-planner filter 113 passed; evidence-client filters 151 +
  121 passed; clippy clean; `test_schema.py` 247 OK; `test_resolved_plan.py`
  138 OK. The frozen reference corpus replays byte-for-byte.

### Route hosted execution (Wave 3)

- `cell_contract.py` adds outputs `cargo_work`, `maintenance`,
  `requires_nextest` (test tier with Cargo work, or a lint carrying
  `archive-path-guard`); without Cargo work `native_packages` is `[]` and
  `requires_toolchain` is empty.
- ci-planner projection (`projection.rs`, `outcome.rs`, `owners.rs`): new
  `runs_cargo(cell)`; preflight skips cells with no Cargo work;
  `estimate_jobs` counts a companion-only WSL2 cell as one job; the
  generation-10 fresh-output guard fallback ignores companion-only cells. A
  sweep-only push now preflights only `ubuntu-latest` (was macOS, Ubuntu,
  Windows) and estimates 4 jobs (was 5).
- `_package-ci.yml` test job: a Bash-only row runs checkout, just, plan,
  contract, the runner with `--stage target/nextest/ci-reports`, JUnit
  upload, status, completion (no expected manifest), observation; toolchain,
  native libs, nextest, build status/download/verify, sidecars, listing and
  `Run planned tests` are gated off. A mixed row runs both and its status
  fails when either component fails. A `Mark the bootstrap start` step lets a
  Bash-only status report `{bootstrap_seconds, companion_seconds}`. Lint job:
  a maintenance-only lint skips native libs, toolchain, rust-cache and
  Clippy, stages with `--stage`, and uploads the stage as the cell's JUnit
  artifact; the guard's nextest install is gated on `requires_nextest`.
- `_wsl-ci.yml`: archive steps gated on `consumes_archive`, just/nextest/
  native/listing/archive L1 on `cargo_work`; a new `Run companion suites in
  the guest` step runs the runner as the unprivileged `biscuit` user (the
  guest's apt set already provides `python3`), completion runs in the guest,
  and status reports each component. `ci.yml`/`_area-ci.yml` needed no
  change; a contract pins that a run without builds still dispatches WSL rows.
- `.claude/skills/os/wsl.md`: the guest's `python3` also runs the companion
  runner.
- Tests: Python `test_resolved_plan.py` (+5 projection cases), ci-planner
  `projection.rs` (5) and `maintenance.rs` (+2 real-plan cases), test-toolkit
  `ci_workflow_contracts.rs` (+6 contracts; two existing contracts loosened
  for the conditional `BISCUIT_REQUIRE_CARGO` and the lint job's second stage
  upload). Two new contracts were shown to fail when a gate or the status
  fold is removed.
- Verification: `test_resolved_plan.py` 138, `test_completion.py` 90,
  `test_runner_loss.py` 94, `test_companion_suites.py` 20,
  `test_hosted_observations.py` 54 OK; `ci_workflow_contracts` 329 passed;
  ci-planner projection/maintenance filter 168 + 247 passed; clippy clean.
  `actionlint` is not installed: both workflows parse as YAML and all 83
  `run:` scripts pass `bash -n`. A local replay of the hosted Bash-only steps
  against the real sweep-only plan passed 14/14 cases and completion.

### Route local execution (Wave 3)

- `just/ci-local.just`: plan-driven runs route by cell. On macOS a sweep-only
  plan runs only `companion_suites.py --suites '["sweep"]' --gate L1 --stage
  <reports_dir>` then `completion.py`, whose verdict is the gate; Ubuntu lint,
  Ubuntu L1 and WSL2 L1 are listed as outstanding before the gates and in the
  summary. On Ubuntu the companion-only lint runs `bash -n` with no Clippy. A
  failing case or a missing `companions.json` fails the gate and the run
  (no local-tool-gap leniency for maintenance attachments); exits pass
  through `abort_if_interrupted`. A narrowed reader sharing the Ubuntu cell
  with the checks stages into one directory and gets one completion verdict.
- The unconditional CI self-test loop is gone. `test_consolidation.py` and
  `test_evidence_index.py` had no other path, so `just test-ci-local-only`
  runs them (113 tests).
- `scripts/ci-push/evidence.rs`, `mod.rs`: a staged
  `companions/<gate>/<pkg>/companions.json` counts as a report, so a
  sweep-only run is no longer withheld as `EmptyManifest`.
- Docs/skills: `docs/topics/ci-cd.md` (Layer 1 paragraph),
  `.claude/skills/rust-devops/ci-cd.md`.
- Tests: `test_ci_local.py::MaintenanceRoutingTests` (real planner plans for
  `scripts/sweep.sh`, `+justfile`, `+scripts/lib.rs`): macOS sweep route,
  no CI self-test, failing case, missing result, Ubuntu lint, shared cell
  single verdict and refusal, shared cell from macOS, ordinary package keeps
  Cargo gates; `ci_push::tests::orchestration::staged_maintenance_results_alone_reach_the_recorder`.
- Verification: `test_ci_local.py` 150 (149 passed; one scope-step test
  failed once on `planner_policy_sha256 differs` while the anchor slice was
  editing the planner and passed on rerun), `test_companion_suites.py` 20,
  `test_completion.py` 90, `test_consolidation.py` 103 OK; `just
  test-githooks` 1 + 396 + 84 passed; ci-push parity 53 passed; clippy clean.
- Real local run (`just ci-local --plan-in` a sweep-only plan, with
  `BISCUIT_CI_PLANNER=target/debug/ci-planner` because the installed planner
  predates companion-only L1): `maintenance suite sweep: success, 14 case(s),
  0 failed, 7.426s`, `repo-deps/macos-latest/L1 complete`, three outstanding
  cells, exit 0.

### Join producer contracts, part 1 — plan generation bump and schema mirrors (Wave 3 join)

- Generations: the writer pair moves 10/11 → 12/13 (`contracts.rs`
  `RESOLVED_PLAN_SCHEMA_VERSION` 12, `REPORTING_PLAN_SCHEMA_VERSION` 13, new
  `PREDECESSOR_PLAN_SCHEMA_VERSION` 10 and
  `PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION` 11; `schema.py` mirrors them with
  `MAINTENANCE_PLAN_SCHEMA_VERSIONS` and `MAINTENANCE_PLAN_SHAPES`). Readers
  read 10–13. The planner writes 12 by default and 13 under
  `--plan-generation 13` (activation `active`); 10 and 11 stay writable on
  request and are byte-identical to what they always were. A plan that needs a
  maintenance shape is refused by the planner's own validation under 10 or 11
  (`maintenance::a_predecessor_generation_refuses_a_plan_that_needs_a_maintenance_shape`).
- Refusal: every generation before 12 (10, 11, historical 7, 8, 9) refuses a
  companion-only L1 cell or row, `companions[].maintenance`, `cargo_gap`,
  `required_cells[].components`, and `component_coverage` before the field
  set, as `malformed-receipt: resolved plan version N <location> carries
  <member>, which only versions 12 and 13 define`; same texts in
  `test_schema.MaintenanceGenerationTests` and
  `plan_contract::maintenance_generations`. A companion-only lint cell stays
  valid on every generation.
- Activation: `REQUIRED_EXISTING` follows `REPORTING_PLAN_SCHEMA_VERSION`, so
  `active` now needs main's pin to advertise `resolved-plan` 13 and emits plan
  generation 13; `legacy`/`refused` emit 12. No pin is committed today, so the
  live decision (`authority-paused`, legacy, 12) is unchanged in effect.
- The frozen ci-planner reference corpus replays under generation 10 when a
  case names none (`reference.rs::frozen_default_generation`), so its bytes
  are unchanged. The hosted-emit and release-plan fixtures are captures from
  the retired Python emitter and planner, read as predecessor generations, and
  keep their bytes. The five `scripts/ci/fixtures/pre-push/plans/` controls
  carry no maintenance shape; only their `schema_version` moved to 12.
- `contract.json` regenerated (`python3 scripts/ci/schema.py`; the drift check
  is `test_schema.py`). `validate_observation` admits the case-only hosted
  proof (`CASE_ONLY_PROOF_FIELDS`), mirroring `contracts/original.rs`.
- Docs moved with the bump: `.github/ci/schemas/README.md` (table, plan
  generations, scope receipt; certification row to 2),
  `docs/cicd/schema-versions.md` (current versions, generation rows 12 and 13,
  certification 2), activation examples in `docs/cicd/evidence.md`,
  `docs/topics/ci-cd.md`, `evidence-client/{README.md,docs/cli.md,docs/cutover.md,docs/qualification.md}`,
  the `rust-devops` and `os` skills; `ci.yml`'s summary default label is 12.
  The many per-page "version-11 plan" rules elsewhere still say 11 and are
  left to "Document ownership rules"; `qualification.md` states that
  "version 11" includes 13 and "version 10" includes 12.

### Coordinator fixes after Wave 3

- `ci-planner/lib/src/selection/cells.rs`: an L1 cell whose companions are
  all maintenance attachments is now `reusable: true` (companion-only cells on
  every environment, including the WSL2 `cargo_gap` cell), and a narrowed
  reader merged with attachments keeps the reader's reuse decision instead of
  being forced to `false`. Rule 9's verifier now binds that proof to its
  environment, attachment inputs and (for mixed cells) exact tree and filter.
  A cell carrying a legacy companion stays non-reusable; lint cells remain
  non-reusable through `qualification::decide`. This supersedes the Phase 1
  decision that a merged reader+companion cell is non-reusable. Test:
  `maintenance::cells_whose_companions_are_all_bound_attachments_are_reusable_and_lint_never_is`.
- The push-event "zero cells for `scripts/sweep.sh justfile`" anomaly the
  local-routing slice reported does not reproduce with the current planner
  build (5 cells, same shape as the pull request plus WSL2).
- `scripts/ci/test_reuse_validation.py`: two literals now use
  `schema.CERTIFICATION_SCHEMA_VERSION` for the `ci-coverage-v*` artifact
  name after the certification bump (53 OK; it had 4 failures).

### Join producer contracts, part 2 — end-to-end failure propagation and evidence-client gaps (Wave 3 join)

- End to end: `scripts/ci/test_ci_local.py::ProducerJoinTests` (7 tests,
  about 5.6 s) takes the real planner's plan for a `scripts/sweep.sh` push,
  focuses it on its `repo-deps/macos-latest/L1` companion-only cell and row,
  and runs it good, with one failing case, and with one missing case report.
  It runs locally through `just ci-local`, and on the hosted path through
  every step of `_package-ci.yml`'s `test` job. `run:` steps execute as
  written, `if:` is evaluated by a small `${{ }}` evaluator, and only
  checkout, setup-just, download-artifact and upload-artifact are emulated.
  The hosted artifacts then go to the real `ci-rollup rollup`/`verdict`, and
  `ci-gate`'s fold runs with `needs` built from `ci.yml`. Logging and failing
  stand-ins for cargo, rustc, Clippy, nextest, just, package managers and
  archive tools are first on PATH. The hosted log stays empty. The local log
  holds only ci-local's two build-fact probes (`rustc -vV`,
  `cargo nextest --version`), which it captures on every plan-fed run. A
  failing case and a missing report both fail the producer. That skips the
  audit's verdict step and makes the gate exit 1. A missing report is
  `PASS` in the rollup grid, because the status was written before
  completion refused. Its problem is "no completion record", and the
  verdict reports it as `completion-unproven`. `workflow_reading.job_steps`
  also returns `uses:` steps with `if:`/`with:`.
- `promotion.rs::compare`: a maintenance-bearing cell compares by
  `maintenance_gate_identity` (key `(identity-or-tree, cell)`), so a
  rebase-merged sweep result promotes. Test
  `promotion::a_rebase_merge_promotes_a_maintenance_result_by_its_maintenance_identity`
  fails without the fix.
- `hosted.rs::proof_member`: besides top-level members, a v2 attempt proof
  may cite exactly `companions/<gate>/<package>/companions-expected.json` and
  `companions.json` in the cell's `junit-` artifact. No other nested member,
  `..`, `.`, or empty segment is admitted
  (`hosted::a_hosted_proof_cites_no_nested_member_but_the_staged_case_files`).
- `hosted.rs::captured_test_proof`: a companion-only maintenance cell records
  no attempt proof, and gives the reason why, instead of failing `finish` on
  the missing nextest. The attempt-proof contract (target, rust, profile,
  linker, nextest) is unchanged. Its envelope carries the case-only proof,
  collects, and publishes under its exact tree and its maintenance identity
  (`hosted::a_bash_only_cell_earns_its_case_proved_observation_without_an_attempt_proof`).
- `scripts/ci/hosted_observations.py` gains the same companion-only and
  maintenance path (`maintenance_gate_identity`, `maintenance_cell`, case-only
  proof). Its output is byte-identical to `evidence-client hosted emit` for
  three cells: companion-only pass, companion-only fail, and mixed.
  `test_hosted_observations.CompanionOnlyEmitTests` (5 tests) covers it.
- Docs: `evidence-client/docs/promotion.md` (maintenance identity) and
  `evidence-client/docs/hosted.md` (no attempt proof for companion-only
  cells; the two admitted nested members).

### Phase 2 gates (run once by the coordinator, no subagent running)

- Gate-skip check: `scripts/ci/affected_scope.py` no longer exists (the
  prerequisite retired the Python planner), so the skip rule cannot apply;
  every gate below was run.
- `just test` in `ci-planner/`: 797 passed, none at or above 5 s.
- `just test` in `evidence-client/`: first run stopped on
  `plan_transport::marker_and_report::the_compatibility_report_names_this_build_and_round_trips`,
  which still expected readable generations `[10, 11]`; updated to
  `[10, 11, 12, 13]` after the bump. Rerun: 1342 passed, 2 skipped, none at or
  above 5 s.
- `just lint` in `ci-planner/` and `evidence-client/`: clean.
  `just check-tier-coverage` for both: 0 stranded.
- Dependents (targeted, both over 200 tests): repo-deps `--bin ci-rollup`
  434, `--test ci-push` 84, `--lib` 437 passed; test-toolkit
  `ci_workflow_contracts` + `kache_recipe_contracts` + `archive_path_guard`
  338 passed; `just test-githooks` 396 + 84 passed; `cargo clippy -p
  repo-deps -p test-toolkit --all-targets -D warnings` clean.
- Python: every `scripts/ci/test_*.py` module, 2219 tests, all OK except
  `test_distribution.py`, which cannot import `semver` on this host
  (pre-existing environment gap; `distribution.py` is untouched).
  `just test-ci-local-only` OK.
- `bash -n` clean for `scripts/sweep.sh` and `scripts/sweep-tests.sh`.
  `git diff --check` flags trailing whitespace only in the prerequisite's
  generated `features/2026-11-06-rust-ci-planner/deployment/*.patch` files,
  which were already modified before this phase.
- Windows (`just cross-check <pkg> --os windows`, build-win):
  evidence-client 1248 passed, 2 skipped; ci-planner 771 passed. Run because
  the evidence client now joins staged relative paths
  (`companions/<gate>/<package>/…`).
- Linux Bash: all 14 sweep cases on build-linux (see "Exercise sweep policy").
  WSL2 and the hosted routes are left to CI under the effective schedule
  (Phase 3 "Verify required coverage").

**Requirement → test summary for Phase 2** (details in each slice above):
sweep policy → `scripts/sweep-tests.sh` 14 cases; result shape and input
matrix → `test_schema.MaintenanceResultValidationTests`; runner →
`test_companion_suites`; completion → `test_completion.MaintenanceCompletionTests`;
rollup → four `ci-rollup-tests.rs` maintenance tests; hosted projection →
`test_resolved_plan` projection cases, ci-planner `projection.rs`, six
`ci_workflow_contracts` routes; local routing →
`test_ci_local.MaintenanceRoutingTests`; end-to-end good/failing/missing
through local runner, hosted steps, rollup and `ci-gate` →
`test_ci_local.ProducerJoinTests`; Rule 9 →
`evidence-client` `maintenance_evidence.rs` (23), promotion and hosted
additions; Rule 10 → `coverage_components.rs` in ci-planner (9) and
evidence-client (11); reuse flags →
`maintenance::cells_whose_companions_are_all_bound_attachments_are_reusable_and_lint_never_is`;
generations → `test_schema.MaintenanceGenerationTests`,
`plan_contract::maintenance_generations`,
`maintenance::a_predecessor_generation_refuses_a_plan_that_needs_a_maintenance_shape`.
## Phase 3

### Replay named changes (Wave 4)

**How it was produced.** `fixes/2026-11-17-too-much-work/replay.py` (run as
`python3 -I fixes/2026-11-17-too-much-work/replay.py "$PWD/target/debug/ci-planner"`)
replays every scenario against this working tree with the Phase 2 planner
(`target/debug/ci-planner`, `ci-planner 0.1.0` built from the working tree),
before any evidence overlay and with no shared lookup. Each scenario runs
through both planning routes:

- **local**: `ci-planner select --resolved-plan --event E --base B --head H -- paths`
  (what `just ci-local` runs);
- **hosted, lookup-free**: `ci-planner context` → `resolve` with no
  `--candidates` (so `resolution: calculated`, miss `absent`) → `project`
  (what the scope job in `ci.yml` runs when no shared selection exists).

B/H are the saved inventory's base and head. Output:
`fixes/2026-11-17-too-much-work/replay-selection.json` (cells, filter units,
companion case lists, builds, dispatch rows, preflight, job estimate, per
scenario and event). For **every** scenario and event the local and hosted
resolved plans are byte-identical (`plans_identical: true`), and `project`
dispatches exactly the executing cells. Generation is 12 throughout.

**PR #154 inventory** (`.claude/skills/kache/SKILL.md`, `docs/kache-strategy.md`,
`justfile`, `scripts/sweep.sh`), pull request (Ubuntu + macOS; Windows and
WSL2 deferred):

| Cell | Baseline (`23da7df1`, gen 10) | Now (gen 12) |
| --- | --- | --- |
| repo-deps / ubuntu / lint | Clippy over lib, bin, test | checks-only: `bash -n scripts/sweep.sh`; no Clippy, no target kinds |
| repo-deps / ubuntu / L1 | full L1 + 28 Python/JS companions | narrowed reader `(binary_id(repo-deps::bin/ci-build))` + `sweep` (14 cases); no other companion |
| repo-deps / macos / L1 | full L1, own archive | checks-only: `sweep` 14 cases, no build |
| darkmatter / ubuntu / L1 | 2 exact `shipped_schema_corpus` tests | unchanged |
| test-toolkit / ubuntu / L1 | 10 units | 21 units (Phase 1 made 13 hidden justfile reads visible; see below) |
| **Executing cells / builds** | **5 / 4** | **5 / 3** |

Builds: baseline darkmatter@ubuntu, repo-deps@ubuntu, repo-deps@macos,
test-toolkit@ubuntu; now darkmatter@ubuntu, repo-deps@ubuntu (consumed only by
the narrowed `ci-build` reader), test-toolkit@ubuntu. The **repo-deps macOS
archive is removed**, the repo-deps Ubuntu archive now serves a 1-binary
narrowed filter instead of the whole package, owner Clippy is replaced by
`bash -n`, and 28 unrelated companions are gone. Preflight: `ubuntu-latest`
only (baseline also preflighted macOS for the repo-deps build). Job estimate 5.
As a push the same inventory adds one cell, `repo-deps/wsl2-ubuntu/L1`
checks-only (14 cases, no build, no `cargo_gap`): 6 cells, 3 builds, and no
Windows cell.

The plan expected "the two narrowed archives retained, both owner archives
dropped". The darkmatter and test-toolkit narrowed archives are retained;
of the owner's two archives only macOS is dropped, because the root
`justfile` is a whole-binary input of `repo-deps::bin/ci-build` (Phase 1
decision: those tests run real `just --justfile` recipes from shared
helpers). That is reader selection, not sweep ownership: the `sweep_only`
scenario below builds nothing.

**Counterexamples** (cells `{package}/{environment}/{gate}`; "co" =
checks-only; every listed cell executes):

| Scenario (paths) | Pull request | Push (all four environments) |
| --- | --- | --- |
| `sweep_only` (`scripts/sweep.sh`) | 3 cells, 0 builds: repo-deps ubuntu lint co, ubuntu L1 co, macos L1 co | 4 cells, 0 builds: + wsl2 L1 co; no Windows |
| `fixture_only` (`scripts/sweep-tests.sh`) | identical to `sweep_only` | identical to `sweep_only` |
| `justfile_only` | 2 cells, 2 builds: repo-deps ubuntu L1 narrowed (`bin/ci-build`), test-toolkit ubuntu L1 narrowed (21 units) | same (narrowed reader cells are Ubuntu-only) |
| `ordinary_rust` (`scripts/lib.rs`) | 3 cells, 2 builds: repo-deps ubuntu lint (Clippy + `sweep` syntax), ubuntu L1 full + 29 companions (28 + `sweep`), macos L1 full + `sweep` | 5 cells, 3 builds: + windows L1 full (no `sweep`), wsl2 L1 co with `cargo_gap` (`sweep` runs, Cargo half is the governed WSL2 gap) |
| `ci_implementation` (`scripts/ci/schema.py`, `.github/workflows/_package-ci.yml`) | 8 cells, 6 builds: repo-deps lint/L1 (ubuntu, macos) as `ordinary_rust`, test-toolkit ubuntu lint (+ `archive-path-guard`) and L1 (+ 2 audit companions) and macos L1, ci-planner and evidence-client ubuntu narrowed L1 | 11 cells, 8 builds: + repo-deps and test-toolkit windows L1, repo-deps wsl2 co + `cargo_gap`; test-toolkit wsl2 L1 omitted by policy |
| `mixed` (`scripts/sweep.sh`, `scripts/lib.rs`, `justfile`) | 4 cells, 3 builds: repo-deps lint/L1 as `ordinary_rust` (the full L1 subsumes the narrowed `ci-build` reader; one cell per key), test-toolkit ubuntu L1 narrowed 21 units | 6 cells, 4 builds: + repo-deps windows L1, wsl2 L1 co + `cargo_gap` |

What the counterexamples show:

- A sweep-only or fixture-only change selects no repo-deps Clippy, no Rust
  test, no archive, no dependent check and no Python companion, and runs the
  14 Bash cases wherever the event schedules Bash (never native Windows).
- Rust source and CI implementation keep their broad gates (full Clippy, full
  L1, every companion, every build). The `sweep` checks are attached beside
  them on the owner's cells because the registration rides with the owner's
  own selected cells (Phase 1 rule); `_package-ci.yml` is also a bound input
  of the registration.
- The mixed change is the union with exactly one cell per key: the ordinary
  L1 absorbs the narrowed reader and carries the `sweep` attachment, and the
  test-toolkit reader cell is unchanged.

**`justfile` identities: planned → `_expected_manifest` → filtered `_test` →
staged JUnit.** I ran the `justfile_only` pull-request plan through the
normal local runner on this macOS host:
`BISCUIT_CI_PLANNER=$PWD/target/debug/ci-planner BISCUIT_CI_STAGE_PUBLIC_PROOF=1
BISCUIT_CI_REPORTS_OUT=<dir> just ci-local --plan-in <justfile-only plan>`.
ci-local answers a narrowed reader cell on any host. It called
`_expected_manifest L1 <pkg>` (`public-listings/L1/<pkg>.json`) and then
`_test <pkg> --no-fail-fast` with `BISCUIT_TEST_NARROW=<plan filter>`, and
staged `L1/<pkg>.xml`. Exit 0. Both cells passed and were reported as
`test-input … narrowed`. This is a **local runner observation on macOS**
(aarch64-apple-darwin, nextest 0.9.146) of the cells planned for
`ubuntu-latest`. It is not hosted evidence.

| Cell | Plan units | Expected (`_expected_manifest`) | Observed (JUnit testcases) | Set equal |
| --- | --- | --- | --- | --- |
| repo-deps / L1 narrowed | 1 whole-binary unit `repo-deps::bin/ci-build` | 137 (1 `slow_` test excluded by the L1 tier filter) | 137 tests + 3 `@setup-script:*` entries, which are not tests | yes (tests) |
| test-toolkit / L1 narrowed | 21 units | 116 | 116, all passed | yes |

test-toolkit by binary (expected = observed):

| Binary | Predicate | Tests |
| --- | --- | --- |
| `ci_workflow_contracts` | 10 exact `test(=…)` | 10 |
| `kache_recipe_contracts` | 7 exact `test(=…)` | 7 |
| `kache_ensure_contracts` | whole binary | 12 |
| `kache_host_contracts` | whole binary | 35 |
| `kache_init_contracts` | whole binary | 24 |
| `kache_status_contracts` | whole binary | 28 |

The four remaining whole-binary predicates account for 99 of the 116
tests. They stay whole because `KacheHostFixture` copies the complete root
`justfile` for real recipe runs, so every test in those binaries reads it.
The 17 exact predicates select exactly 17 tests.

Historical figure: the spec observed **109** test-toolkit tests executed for
the original PR (10 planned units, run then). That is the spec's observed
count, not a replay. This replay's exact controlled counts are the 116 and
137 above, measured on this tree. The baseline's 10 units, applied to
today's binaries, would select 4 exact `ci_workflow_contracts` tests + the
whole `kache_recipe_contracts` (7) + the same 99 = 110 tests. So one test was
added to those binaries since the original run, and the other +6 are the
`ci_workflow_contracts` tests Phase 1 made visible as `justfile` readers.
They always read the file but were never selected by a `justfile` change.
`kache_recipe_contracts` is now 7 exact predicates instead of a whole binary,
with the same 7 tests. No test runs that the planned filter does not name.

Before and after for the PR's repo-deps Ubuntu L1: baseline ran the whole
package (the spec's 919 repo-deps tests plus 28 companions). It now runs the
137 `bin/ci-build` tests plus the 14 Bash cases.

**Timing sample (Rule 11).** This is one host and one normal focused run. It
is not a benchmark.

- Host: this developer Mac, Apple M1 Max, 10 cores, macOS (Darwin 27.2.0).
  `bash` on PATH is Homebrew GNU bash 5.3.20. Load average about 14 at the
  time: two documentation subagents were running. Cache state: none
  applies. The Bash cases compile nothing, and the fixture tree is built
  fresh in a temp dir per case. The planner binary was already built.
- Cell: the projected `repo-deps/macos-latest/L1` checks-only cell of the
  `scripts/sweep.sh` pull-request plan (`ci-planner select … -- scripts/sweep.sh`).
- `/usr/bin/time -p python3 scripts/ci/companion_suites.py --suites '["sweep"]'
  --environment macos-latest --gate L1 --plan <plan> --package repo-deps
  --stage <dir>`: **real 7.43 s**, user 2.34 s, sys 3.44 s. Result:
  `sweep: success, 14 case(s), 0 failed, 7.385s`. The slowest cases were
  `configuration_overrides` 2.32 s, `space_malformed` 1.37 s, and
  `space_above_floor` 0.58 s.
- The same cell through the whole local route,
  `/usr/bin/time -p just ci-local --plan-in <plan>` (runner + completion +
  summary): **real 7.64 s**, exit 0, `repo-deps/macos-latest/L1 complete`.
  Ubuntu lint and L1 were listed as outstanding.
- For contrast (the spec's observation, not re-measured): strict local
  validation of the original PR took 21m21s and ran 919 repo-deps Rust tests
  and the Python companions. The sweep part of that work now builds nothing.

**Bash fixture route on the other scheduled environments (rig proof).** The
proof comes from the configured rigs, reached over `ssh -o BatchMode=yes`.
A minimal tree (`scripts/`, `ci-planner/lib/src/tables/`, `.github/ci/`,
and the `scripts/sweep.sh` **push** plan, which schedules the WSL2 cell)
went to a scratch dir by `scp`. The script ran the normal companion runner
for the rig's planned cell, then `completion.py --cell repo-deps/<env>/L1`,
and deleted the scratch dir.

| Rig | Environment cell | Bash | Result | Completion |
| --- | --- | --- | --- | --- |
| `build-linux` (Linux 7.0.14-30-pve x86_64) | `repo-deps/ubuntu-latest/L1` | 5.2.37 | 14/14, 1.47 s | complete, reports `companions/L1/repo-deps/companions.json` |
| `build-wsl` (Linux 6.18.33.2-microsoft-standard-WSL2 x86_64) | `repo-deps/wsl2-ubuntu/L1` | 5.3.9 | 14/14, 6.76 s | complete, same report |
| this Mac | `repo-deps/macos-latest/L1` | 5.3.20 | 14/14 (above) | complete |

These are **rig and local runner observations**. Nothing was published as
evidence: no receipt was recorded and no evidence store was written. The
hosted proof for each cell comes from CI under the effective event schedule
when this branch is pushed. A pull request runs the Ubuntu and macOS cells.
WSL2 runs on the post-merge push. No `ci:all-os` label and no full-scope
dispatch were used. Native Windows has no Bash cell in any replayed plan
(every push plan lists `windows-latest` only for Cargo L1 cells, never
`sweep`).

### Handoff inventory: remaining non-Rust runners (for `2026-11-06-python-retirement`)

**Bash fixture route this fix added.** Both are compiled into the planner
registration (`ci-planner/lib/src/maintenance/sweep.rs`), not the JSON table:

- lint: `bash -n scripts/sweep.sh` (ubuntu-latest only);
- L1: `bash scripts/sweep-tests.sh <case>`, run once per case for the 14
  registered case IDs (ubuntu-latest, macos-latest, wsl2-ubuntu; never
  native Windows). It needs only Bash and the repository's own files. Its
  stubs are Bash, and it links the real `awk cat dirname find grep head rm
  sort`.

**Python adapters that drive or validate those checks (touched by this fix).**
The successor must port each one or keep it, and keep them in step with the
Rust readers named:

| Adapter | Role for maintenance checks | Rust counterpart |
| --- | --- | --- |
| `scripts/ci/companion_suites.py` | the one runner for local (`just ci-local`), hosted (`_package-ci.yml`, `_wsl-ci.yml` guest) and rig runs; `--stage` writes `companions-expected.json` / `companions.json` | none (the runner is Python-only) |
| `scripts/ci/completion.py` | completion record for checks-only and mixed cells | `ci-rollup.rs` completion reading; evidence-client `qualification/maintenance.rs` |
| `scripts/ci/schema.py` | Python mirror of the plan contract, the result validator (`maintenance_result_problems`), identities, stage paths; regenerates `.github/ci/schemas/contract.json` | evidence-client `plan_contract/*` |
| `scripts/ci/cell_contract.py` | hosted row outputs `cargo_work`, `maintenance`, `requires_nextest` | ci-planner `projection.rs` |
| `scripts/ci/hosted_observations.py` | byte-identical mirror of `evidence-client hosted emit` for checks-only cells | evidence-client `hosted.rs` |
| `scripts/ci/workflow_reading.py` | test helper reading workflow steps (`uses:` steps with `if:`/`with:`) | none |

**The rest of the non-Rust runners in the companion registry**
(`ci-planner/lib/src/tables/suite_registry.json`, unchanged by this fix):

- 28 Python `unittest` modules, each run by `python3 scripts/ci/suite_runner.py
  <module>` as a `repo-deps` companion. The modules are `test_artifact_binding`,
  `test_artifact_dirs`, `test_build_status`, `test_ci_local`,
  `test_ci_planner_launcher`, `test_companion_suites`, `test_completion`,
  `test_constraints`, `test_cross_check`, `test_diff_scope`,
  `test_evidence_client`, `test_evidence_cutover`, `test_evidence_retirement`,
  `test_evidence_reuse`, `test_hosted_observations`, `test_local_evidence`,
  `test_permission_scope`, `test_post_merge_report`, `test_publish_gaps`,
  `test_release_path`, `test_resolved_plan`, `test_reuse_validation`,
  `test_runner_loss`, `test_schema`, `test_seed`, `test_setup_ci_planner`,
  `test_setup_evidence_client`, and `test_storage_sample`.
- Two local-only Python modules outside the registry, `test_consolidation.py`
  and `test_evidence_index.py`, run by `just test-ci-local-only`.
- `distribution` (`just distribution-test`, Python `distribution.py`; needs
  the `semver` module, which this Mac lacks).
- `artifact-publisher` (`node --test 'scripts/ci/artifacts/*.test.cjs'`).
- `test-audit-typecheck` / `test-audit-vitest` (pnpm, owned by
  test-toolkit).
- `homelab-frontend` (`cd homelab && just test-frontend`).
- `archive-path-guard` (no recipe in the table; run through the runner on
  the Ubuntu lint cell).

Python modules the workflows call directly, most-referenced first:
`distribution`, `release_path`, `evidence_client`, `storage_sample`,
`cell_contract`, `artifact_binding`, `hosted_observations`, `completion`,
`companion_suites`, `runner_loss`, `post_merge_report`, `permission_scope`,
`local_evidence`, `integration_release`, `evidence_cutover`, `build_status`,
`publish_gaps`, `evidence_retirement`, `diff_scope`. `scripts/ci/` holds 36
non-test Python modules and 31 `test_*.py` modules in all.

### Document ownership rules (Wave 4)

Two documentation subagents each owned a disjoint set of pages. Each ran
only the tests that the planner's test-input index names for its pages.

- Selection and flow: `docs/cicd/test-inputs.md` gained a new section,
  "Registered maintenance scripts". It uses the sweep example to cover
  registration plus the `companion-suites` claim, what each field decides,
  the runner contract, what each kind of change selects, deletion and rename
  refusal with the real error, result rules, and a comparison table of
  environment-bound evidence against the narrowed document-reader
  exception. `docs/topics/ci-cd.md` gained the subsection "Maintenance
  checks: from a changed script to proof", with a Mermaid selection-to-proof
  flow and a per-event cell table; its planner-rules table and generation
  wording were also corrected. Also updated: `.github/ci/README.md`
  (registered scripts, the corrected reuse rule, the `maintenance` suite
  kind, generation wording), `.claude/skills/rust-devops/ci-cd.md`
  (a registration rule, generation wording), and `ci-planner/docs/overview.md`
  (readable versions 10–13, a `maintenance` module row).
- Contracts and evidence: `.github/ci/schemas/README.md` (checks-only and
  mixed L1, the attachment, `cargo_gap`, certification v2, coverage
  components); `docs/cicd/schema-versions.md` (the version 7 row no longer
  implies lint-only, plus the v12 attachment and `cargo_gap` rules and the
  v2 certification row); `evidence-client/docs/recording.md` (a new section
  on checks-only and mixed cells); `evidence-client/docs/anchors.md`
  (certification v2 and coverage components); `docs/kache-strategy.md`
  (floor base 10 with leading zeros, the 0..8796093022207 GiB range and its
  exit-2 message, and the 120 GB fallback on a failed or non-numeric `df`);
  and generation wording in `docs/cicd/evidence.md`,
  `evidence-client/docs/{overview,contracts,hosted}.md`, and
  `ci-planner/docs/plan-reuse.md`. `.claude/skills/kache/` still matches
  the script, so it needed no change. Package READMEs were not grown.
- **Drift found and resolved** (in each case the code is taken as correct):
  - Schema README: "`reusable` false whenever a companion runs" and
    "`companions_only` lint only" were wrong.
  - `anchors.md`: it still said certification v1.
  - `evidence.md`: `legacy` = generation 10 was wrong; the code writes 12.
  - `evidence-client/docs/overview.md`: its version lists were wrong.
  - `test-inputs.md`: it named the retired nightly as the backstop; it now
    names the post-merge run.
  - `ci-cd.md`: "every executing test cell names one build" is now limited
    to Cargo cells.
  - `.github/ci/README.md`: the registry is no longer the only declaration
    site.
  - Two stale doc comments in `evidence-client/lib/src/anchors/certify.rs`
    (`anchor_used` said "certification version 1", and
    `certification_name` said `ci-coverage-v1-…`) were corrected as
    comment-only edits.
  - The Phase 2 decision item claiming the Rust result reader is laxer than
    Python was wrong: both require per-case outcome and duration. The item
    was rewritten in place as a correction.
- Subagent-scoped test runs: ci-planner `l1` 733, ci-planner-cli 24,
  darkmatter 2, test-toolkit `ci_workflow_contracts` 327, repo-deps
  `the_schema_readme_states_this_tools_versions` 1, and Python
  `test_resolved_plan` 138, `test_evidence_reuse` 224, and `test_schema`
  254. All passed.

### Verify required coverage (gates, run once with no subagent running)

The gate-skip calculator `scripts/ci/affected_scope.py` no longer exists,
so every gate ran. I took the scope from the planner itself:
`ci-planner select --event pull_request -- <the 16 files this phase changed>`
selects:

- ci-planner and evidence-client (full);
- ci-planner-cli `l1`;
- repo-deps full plus 29 companions (through `.github/ci/**`);
- test-toolkit `ci_workflow_contracts` and its Ubuntu lint with
  `archive-path-guard`;
- two darkmatter corpus tests.

| Check | Result |
| --- | --- |
| `just test` in `ci-planner/` | 797 passed, none ≥ 5 s |
| `just lint` in `ci-planner/` | clean |
| `just test` in `evidence-client/` | 1342 passed, 2 skipped, none ≥ 5 s |
| `just lint` in `evidence-client/` | clean |
| `just check-tier-coverage ci-planner` / `evidence-client` | 0 stranded each |
| `just test repo-deps` (root recipe, whole package) | 1174 passed, 1 skipped, none ≥ 5 s |
| `BISCUIT_TEST_NARROW='binary_id(test-toolkit::ci_workflow_contracts) \| binary_id(test-toolkit::kache_recipe_contracts) \| binary_id(test-toolkit::archive_path_guard)' just _test test-toolkit` | 338 passed, none ≥ 5 s |
| `BISCUIT_TEST_NARROW='<the 2 shipped_schema_corpus tests>' just _test darkmatter` | 2 passed |
| `companion_suites.py --suites '["archive-path-guard"]' … --plan <phase-3 plan> --package test-toolkit` | success, 2.26 s |
| `just test-githooks` | 1 + 396 + 84 passed |
| `python3 -m unittest discover -s scripts/ci` | 1823 run; 1 error: `test_distribution` cannot import `semver` on this host (pre-existing environment gap, `distribution.py` untouched); everything else OK |
| `python3 scripts/ci/schema.py` regeneration | `contract.json` byte-identical (mirror in sync) |
| `bash -n scripts/sweep.sh scripts/sweep-tests.sh` | clean |
| `git diff --check` excluding `features/` | clean (the only whitespace is in the prerequisite's generated `features/2026-11-06-rust-ci-planner/deployment/*.patch` files) |
| Retired planner dependencies | `scripts/ci/affected_scope.py` is absent; remaining mentions say it is retired; `the_python_planner_and_its_helpers_are_retired` passed in the justfile replay and in the test-toolkit run |
| Bash fixture route macOS / Linux rig / WSL2 rig | 14/14 each with completion (see "Bash fixture route" above) |
| Native Windows | no `sweep` cell in any replayed plan; `the_event_schedule_decides_where_the_bash_cases_run_and_windows_never_gets_one` passed in the ci-planner gate; `just cross-check ci-planner --os windows` (build-win, native) 771 passed |

Evidence kinds stay separate. The macOS runs are local runner observations.
The Linux and WSL2 runs are rig observations, and none of them was
published. Hosted artifact evidence for every planned cell comes from CI
under the event schedule when the branch is pushed.

The "Input Robustness Matrix" does not apply to this phase. No reader of a
file format or configuration was added or changed here; the only code edit
is a doc comment. The result-file and plan-attachment matrices are the Phase
1/2 tests named in those sections.

**Bookkeeping note.** While setting this phase's frontmatter, a faulty
regular expression briefly dropped `completed_phase` and the four
`*_during_phase_2` lists from this log. They were restored at once, from
the plan's identical lists and the prior value 2, and checked equal to the
plan's. `message_to_agent` was removed on purpose: this is the final phase.

### Review correction — 2026-11-26

The verification frontmatter labeled the Python discovery run `passed` even though its evidence and the gate table reported an import error. The outcome is corrected to `failed`. I verified the blocker directly with `python3 -m unittest test_distribution` from `scripts/ci`: exit 1, `ModuleNotFoundError: No module named 'semver'`. This corrects the implementation record; it is not a finding about this fix.

The decision-list claim that active-mode reuse could rest on the Bash-only observation alone was also false. I corrected it in place. Direct verification used version-13 sweep-only PR/push and mixed plans from `ci-planner select`, passed to `evidence-client inputs` at the current committed head: exit 2 with located errors for native mode, missing Cargo profile, and the L1 companion-only marker. An ordinary-source plan additionally failed on the unknown coverage field `cargo_gap`. Plain version 12 and version-13 lint-only and mixed-Cargo projections exited 0. Source inspection also confirms that `captured_test_proof` emits no Bash-only attempt proof while reporting-mode `execution_refusal` requires one. The code incompatibility is reported separately as R1-F2; this note corrects the implementation record.

### Review correction — 2026-11-27

The decision list still presented two superseded behaviors as current: planning despite an applicable unclaimed registration, and hosted Bash-only publication without an attempt proof. Both statements are corrected in place above. The ownership audit now refuses invalid applicable claims, and the hosted producer supplies the toolchain-free proof accepted by the reporting reader. Review 3 independently verified the relevant planner and evidence-client public tests. The dated November 26 reproductions remain historical evidence of the earlier defect, not descriptions of the repaired working tree.
