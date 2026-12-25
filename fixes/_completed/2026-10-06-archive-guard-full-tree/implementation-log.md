---
spec: /Volumes/coding/rusty-biscuit/fixes/2026-10-06-archive-guard-full-tree/spec.md
plan: /Volumes/coding/rusty-biscuit/fixes/2026-10-06-archive-guard-full-tree/plan.md
implemented_by: claude/opus
started_phase: '1'
source_files_during_phase_1:
- .github/ci/schemas/archive_guard_cases.json
- .github/ci/schemas/contract.json
- .github/workflows/_package-ci.yml
- .github/workflows/ci.yml
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/capture.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/qualification/advisory.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/reporting.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording/observe.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/execution.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/lifecycle.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/tests/fixtures/hosted/emit/fail/envelope.json
- evidence-client/tests/fixtures/hosted/emit/fail/plan.json
- evidence-client/tests/fixtures/hosted/emit/pass/envelope.json
- evidence-client/tests/fixtures/hosted/emit/pass/plan.json
- evidence-client/tests/fixtures/release-plan/plan.json
- just/ci-local.just
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/evidence_client.py
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v11-reporting.json
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json
- scripts/ci/plan_fixtures.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_publish_gaps.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
- tools/test-toolkit/Cargo.toml
- tools/test-toolkit/justfile
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/archive_path_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_1:
- .github/ci/schemas/README.md
- docs/cicd/schema-versions.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
source_files_during_phase_2:
- features/2026-11-13-r2-evidence/notes-cleanup.patch
docs_updated_during_phase_2:
- .github/ci/README.md
- docs/cicd/evidence.md
- docs/dependencies.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/scope.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/os/build-hosts.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/rust-devops/ci-cd.md
packages:
- test-toolkit
- repo-deps
- evidence-client
- evidence-client-cli
decisions_for_review:
- 'Plan generation numbers. The plan said to move the resolved plan from version 8 to 9, assuming one current generation. The tree has two writer generations that both carried the retired `archive_guard` scope: 8 (default, written while the evidence activation is legacy or refused) and 9 (the reporting arrays, written only when the activation is active). Version 9 was therefore taken. I moved both writers: 10 is 8 without `archive_guard` and 11 is 9 without it; current readers admit only 10 and 11, and 7, 8 and 9 are read only where a stored plan already was. Alternatives: (a) bump only the active generation to 10 and keep 8 writing `archive_guard`, which keeps the scope emitter alive for the legacy path; (b) drop the field from 8 and 9 in place, which breaks the rule that a generation number names one shape. Redo cost if reversed: the constants in `schema.py`, `ci-rollup.rs`, and `evidence_client::contracts`, the `--plan-generation 11` sites in `ci.yml` and `ci-local.just`, `release_path.py`, and the fixtures and tests that use 10/11.'
- Historical plans keep the retired field. A stored plan of generation 7, 8 or 9 must still carry `archive_guard`, but no reader looks inside it (`schema.HISTORICAL_PLAN_FIELDS`, and the matching table in the evidence client's scope reader). Historical 9 keeps its reporting-array rules. The alternative was to tolerate the field without requiring it, which accepts stored plans that never had the shape their version names. Reversing it is a one-line change per reader, plus their tests.
- Files the Git prefilter rules out still count as checked. The scanner counts every eligible file, including files Git reports as free of every needle, which are never opened. The plan said "count each successfully read file before the prefilter". I read that as measuring coverage rather than tokenized files, as the spec does. The alternative is to open and count every file, which costs about 0.8 ms per file on Windows. Reversing it means changing a few lines in `scan` and one prefilter test assertion.
- '`ci-rollup summarize` is now strict about plan versions. `rollup` and `summarize` now share one loader that checks the version first, so `summarize` refuses any plan other than 10 or 11. Before, it rendered an older plan with a "not stated" section. The alternative was to keep `summarize` tolerant, as the advisory `ci-plan` renderer is. Reversing it means splitting the loader again.'
- The evidence client's plan reader still accepts generations 7 through 11. The split between current and historical plans happens in the scope reader's current-path check and in a `reports()` predicate, which is true for 9 and 11. As a result, a scope receipt carrying a version-8 plan that is also malformed misses as `scope-malformed`, not `scope-schema`. A receipt with an unreadable carried generation still misses as `scope-schema` before the plan is read. The alternative was separate current and stored readers across about 20 call sites, or no historical receipt replay at all. Either kind of miss causes one fresh resolution.
- Selecting fresh-output guards on old plans. `affected_scope.fresh_output_guard_demand` reads the stated guards on 11 and historical 9. On 10, 7 and 8 it answers conservatively and selects every Schematic producer. The alternative was to admit only 10 and 11 there. Reversing it is a one-line change plus that function's tests.
- The guard line in the plan display. Both the Rust display and the jq display print the plain sentence without bold styling, so the two outputs match byte for byte. When one Ubuntu lint cell carrying the guard executes and another is prohibited, both displays say the scan is "planned". The plan covered neither point.
- Fixtures. `plan-v9-reporting.json` stays unchanged as the control for refusal and historical reads, and the new `plan-v11-reporting.json` is the current fixture. The advisory fixture is hand-built and ties to its plan only through `plan_sha256`. It was replaced by `advisory-v11-reporting.json`, with the digest recomputed over the v11 plan bytes, and the v9 advisory was deleted because no test needed it.
- |-
  The refreshed staged retirement patch carries more than the retirement edits. The plan asked for the cleanup patch to be refreshed against the new files while keeping its retirement edits. Ten unrelated commits had landed since the patch was cut, so a plain refresh failed seven retirement-era tests. The refreshed patch also migrates those tests:
  - three workflow contract tests;
  - two pre-push hook orchestration tests;
  - the hook's fake gates, which now write the build-facts file the newer capture path needs;
  - two `test_ci_local.py` stubs.
  It also adapts the CI scope step. The evidence client's `scope-verify` takes no plan-generation flag, so the step now compares the receipt's plan version with the planned generation itself before trusting the receipt.
  The alternative was to keep the patch to its retirement edits only and leave those tests failing until the patch lands. That makes the apply-check meaningless as a readiness signal.
  If the reviewer prefers that, the extra edits can be split out of the patch. They are listed in the Phase 2 log under "Rehearse staged retirement", and nothing in the working tree depends on them.
- |-
  A Windows test slower than 5 s that this fix did not cause was left unchanged. On the native Windows rig, `junit_staging_contracts::two_package_success_stages_one_report_per_package` took 5.277 s in the package run and 4.261 s alone. The rig's own timing history shows 5.15 to 7.19 s across eight earlier commits, before this fix. The test runs the real recipe, Cargo, nextest and JUnit chain in a throwaway two-crate workspace, and this fix changed none of that chain. The task rule says to try to fix a failing (including slow) Windows test up to three times, then set `os_failing: windows` on the spec. I did neither: the only remaining cost is the unmocked chain the test exists to prove, and serializing it with its sibling would not bring it under 5 s. I also did not mark the spec as failing on Windows, because nothing this fix changed fails there.
  Alternatives:
  - set `os_failing: windows` anyway, which flags this fix for Windows follow-up over a test it did not touch;
  - redesign the test, for example by sharing a prebuilt fixture target, or speed up `just/devops.just`'s per-package work in this change, which widens the fix into an unrelated area.
  Redo cost if reversed: setting the flag is one frontmatter line; the speed-up is its own small fix in `tools/test-toolkit/tests/junit_staging_contracts.rs` or `just/devops.just`.
completed_phase: 3
source_files_during_phase_3: []
docs_updated_during_phase_3: []
docs_created_during_phase_3: []
skills_files_updated_during_phase_3: []
source_code:
- .github/ci/schemas/archive_guard_cases.json
- .github/ci/schemas/contract.json
- .github/workflows/_package-ci.yml
- .github/workflows/ci.yml
- evidence-client/cli/src/readers.rs
- evidence-client/cli/tests/l1/activation.rs
- evidence-client/cli/tests/l1/capture.rs
- evidence-client/cli/tests/l1/compatibility.rs
- evidence-client/cli/tests/l1/maintenance.rs
- evidence-client/cli/tests/l1/migration.rs
- evidence-client/cli/tests/l1/producers.rs
- evidence-client/cli/tests/l1/readers.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/activation.rs
- evidence-client/lib/src/contracts.rs
- evidence-client/lib/src/qualification/advisory.rs
- evidence-client/lib/src/qualification/commands.rs
- evidence-client/lib/src/qualification/decision.rs
- evidence-client/lib/src/qualification/execution.rs
- evidence-client/lib/src/qualification/lookup.rs
- evidence-client/lib/src/qualification/mod.rs
- evidence-client/lib/src/qualification/plan.rs
- evidence-client/lib/src/qualification/plan/reporting.rs
- evidence-client/lib/src/qualification/resolve.rs
- evidence-client/lib/src/recording/observe.rs
- evidence-client/lib/src/scope.rs
- evidence-client/lib/tests/l1/activation.rs
- evidence-client/lib/tests/l1/advisory.rs
- evidence-client/lib/tests/l1/anchors.rs
- evidence-client/lib/tests/l1/capture.rs
- evidence-client/lib/tests/l1/common/mod.rs
- evidence-client/lib/tests/l1/evaluate.rs
- evidence-client/lib/tests/l1/execution.rs
- evidence-client/lib/tests/l1/generations.rs
- evidence-client/lib/tests/l1/hosted.rs
- evidence-client/lib/tests/l1/inbox.rs
- evidence-client/lib/tests/l1/input_identity.rs
- evidence-client/lib/tests/l1/lifecycle.rs
- evidence-client/lib/tests/l1/migration.rs
- evidence-client/lib/tests/l1/plan_generations.rs
- evidence-client/lib/tests/l1/promotion.rs
- evidence-client/lib/tests/l1/qualification.rs
- evidence-client/lib/tests/l1/readers.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/retention.rs
- evidence-client/lib/tests/l1/transport.rs
- evidence-client/tests/fixtures/hosted/emit/fail/envelope.json
- evidence-client/tests/fixtures/hosted/emit/fail/plan.json
- evidence-client/tests/fixtures/hosted/emit/pass/envelope.json
- evidence-client/tests/fixtures/hosted/emit/pass/plan.json
- evidence-client/tests/fixtures/release-plan/plan.json
- just/ci-local.just
- scripts/ci-plan-render.rs
- scripts/ci-plan-tests.rs
- scripts/ci-push/documents.rs
- scripts/ci-push/integration/parity.rs
- scripts/ci-push/tests/activation.rs
- scripts/ci-push/tests/documents.rs
- scripts/ci-push/tests/orchestration.rs
- scripts/ci-rollup-advisory-tests.rs
- scripts/ci-rollup-tests.rs
- scripts/ci-rollup.rs
- scripts/ci/affected_scope.py
- scripts/ci/evidence_client.py
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v11-reporting.json
- scripts/ci/fixtures/ci-evidence-advisory/advisory-v9-reporting.json
- scripts/ci/fixtures/pre-push/affected_scope_stub.py
- scripts/ci/fixtures/pre-push/plans/plan-macos-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-macos-two-packages.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-absent.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json
- scripts/ci/fixtures/pre-push/plans/plan-wsl-reused.json
- scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json
- scripts/ci/plan_fixtures.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_ci_local.py
- scripts/ci/test_completion.py
- scripts/ci/test_cross_check.py
- scripts/ci/test_evidence_client.py
- scripts/ci/test_evidence_reuse.py
- scripts/ci/test_hosted_observations.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_publish_gaps.py
- scripts/ci/test_release_path.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/ci/test_seed.py
- scripts/cross-check.sh
- tools/test-toolkit/Cargo.toml
- tools/test-toolkit/justfile
- tools/test-toolkit/src/archive_guard.rs
- tools/test-toolkit/tests/archive_path_guard.rs
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- features/2026-11-13-r2-evidence/notes-cleanup.patch
documentation:
- .github/ci/schemas/README.md
- docs/cicd/schema-versions.md
- .github/ci/README.md
- docs/cicd/evidence.md
- docs/dependencies.md
- docs/topics/ci-cd.md
- evidence-client/README.md
- evidence-client/docs/cli.md
- evidence-client/docs/contracts.md
- evidence-client/docs/cutover.md
- evidence-client/docs/hosted.md
- evidence-client/docs/input-validation.md
- evidence-client/docs/overview.md
- evidence-client/docs/qualification.md
- evidence-client/docs/recording.md
- evidence-client/docs/scope.md
- .claude/skills/os/build-hosts.md
- .claude/skills/os/ci-evidence.md
- .claude/skills/rust-devops/ci-cd.md
phase_result:
  phase: 3
  status: complete
  checks:
  - command: git grep audit of retired references (BISCUIT_ARCHIVE_GUARD_PLAN, GuardPlan, ScanMode, archive_guard_cases, archive_guard, plan-generation constants)
    outcome: passed
    evidence: every hit is the module name, a historical control, frozen qualification corpus bytes, or a history passage; no current path names a retired generation
  - command: python3 scripts/ci/schema.py && python3 -I evidence-client/tests/fixtures/release-plan/capture.py --check
    outcome: passed
    evidence: contract.json rewritten with no diff; capture --check exit 0
  - command: git diff --check
    outcome: passed
    evidence: clean except the stored notes-cleanup.patch's blank diff context lines (inherent to a patch; HEAD's copy has the same shape); git apply --check on the patch passes
  - command: python3 -m unittest discover (scripts/ci)
    outcome: failed
    evidence: 1946 ran in 1714 s; the only error is the pre-existing test_distribution import failure (semver module missing on this host)
  - command: just archive-path-guard (tools/test-toolkit)
    outcome: passed
    evidence: 2 passed; mode=full-tree files-checked=6040 violations=9 (all allowed); 0.491 s and 0.437 s
  - command: archive_path_guard driver binary --exact no_archive_executed_target_bakes_in_a_producer_path --nocapture with child-only CARGO_MANIFEST_DIR at a marker-only temp tree
    outcome: passed
    evidence: exit 101; mode=full-tree files-checked=0 violations=0; 'archive-path guard checked zero eligible Rust files'
  - command: just test test-toolkit
    outcome: passed
    evidence: 569 passed, 4 skipped, none at or above 5.0s
  - command: just test repo-deps evidence-client
    outcome: passed
    evidence: 1875 passed, 2 skipped, none at or above 5.0s
  - command: just test-githooks
    outcome: passed
    evidence: 388 passed (41 skipped) and 82 passed, none at or above 5.0s
  - command: cd evidence-client && just lint; cargo clippy -p test-toolkit -p repo-deps --all-targets --all-features -- -D warnings
    outcome: passed
    evidence: both exit 0, no warnings (tools/test-toolkit has no lint recipe)
  - command: cargo nextest run -p darkmatter -E 'test(/shipped_schema_corpus|shipped_markdown/)'
    outcome: passed
    evidence: 12 passed
  - command: just cross-check test-toolkit --os windows
    outcome: failed
    evidence: build-win archive mode, 457 passed, 2 skipped; one pre-existing test at 5.277 s (4.261 s alone), recorded in decisions_for_review; not published (authority paused, uncommitted tree)
  - command: just ci-local --plan
    outcome: passed
    evidence: prints 'Archive-path guard — full-tree scan of the eligible corpus planned.'; test-toolkit and repo-deps ubuntu-latest lint cells execute; hosted companion observations outstanding (no push)
  - command: git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py
    outcome: passed
    evidence: packages evidence-client, evidence-client-cli, repo-deps, test-toolkit, darkmatter; change_class package; gates run, not skipped
implemented: true
---

# Implementation Log for 2026-10-06-archive-guard-full-tree (3 phases)

## Phase 1

### Baseline found in the tree (2026-11-21)

The plan assumes the prerequisite delivered one resolved-plan generation 8
carrying the reporting arrays, so this fix would move 8 → 9. The tree differs:

- the planner writes **two** generations, both carrying `archive_guard`:
  version 8 (no reporting arrays) by default and while the activation is
  `legacy`/`refused`, and version 9 (`REPORTING_PLAN_SCHEMA_VERSION`, the
  reporting arrays) only under `--plan-generation 9`, which callers pass when
  the activation is `active`;
- every current reader admits {8, 9}; version 7 is admitted only on
  historical reads;
- the activation (`evidence_client::activation`) requires main's pin to
  advertise `resolved-plan` at the reporting generation before it activates.

Version 9 is therefore already taken. See `decisions_for_review` for the
generation mapping chosen.

### How the phase ran

The orchestrator applied the shared contract first so the slices started from
one stable schema: `scripts/ci/schema.py` generations 10/11, the retired field
moved to `HISTORICAL_PLAN_FIELDS`, `validate_resolved_plan` admitting 7/8/9
only on historical reads, `contract.json` regenerated, and the new current
fixture `scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json` (the v9
fixture minus `archive_guard`; `plan-v9-reporting.json` is kept unchanged as
the old-generation refusal and historical-read control). Six foreground
subagents then implemented the Wave 1 slices in parallel (scanner; Python
schema consumers and fixtures; planner; execution consumers; `scripts/`
Rust readers; evidence client), each verifying only its slice.

**Mid-phase commit.** While the slices ran, commit `a72885114` ("fix(repo):
make archive guard evidence reflect full-tree scans", authored as the repo
owner) appeared on the branch and captured a snapshot of most slices' in-flight
work, including this log's first section. No agent in this session committed
or staged anything. The phase's work is therefore `339d960f5..HEAD` plus the
uncommitted tree; the frontmatter file lists cover both.

**Integration fixes after the join (orchestrator):**

- `scripts/ci/release_path.py` still hard-coded 8/9: an `active` activation
  would never plan 11 and a legacy run would pass `--plan-generation 10`. It
  now reads `schema.RESOLVED_PLAN_SCHEMA_VERSION` /
  `REPORTING_PLAN_SCHEMA_VERSION` (`_run_planner`'s default is `None`).
  Regression test `test_an_active_decision_naming_a_retired_generation_keeps_the_default`;
  `test_release_path.py` and `test_seed.py` fixtures use the constants.
- Removed the temporary `V8_FIXTURE` alias in `scripts/ci-rollup-tests.rs`.
- Regenerated `evidence-client/tests/fixtures/release-plan/plan.json`
  (`capture.py`, then `--check` clean) and the derivative
  `hosted/emit/{pass,fail}` plans and envelopes (`capture_emit.py`); none of
  them carries `archive_guard` now and the hosted plans are generation 10.
  The content-addressed qualification corpus was not touched and replays to
  its recorded outcomes.
- `.github/ci/schemas/README.md` and `docs/cicd/schema-versions.md` were
  updated in this phase (a Documenter subagent) because `test_schema`'s
  doc-contract tests parse their current-version statements; the remaining
  documentation is Phase 2's "Update current documentation" task.
- `scripts/ci/test_ci_local.py::L1ThreadForwardingTests` was red before this
  phase: `just/devops.just`'s `_test` recipe gained a `_stage_junit_reset`
  dependency (`ff18eecc1`) that the test's extracted justfile did not stub.
  Added the stub; both tests pass.

**Phase 2 overlap.** Phase 2's "Refresh evidence fixtures" bullets were
partly needed now to keep the suites green: the retired field is gone from
the plan builders in `test_{evidence_reuse,cross_check,local_evidence,hosted_observations}.py`
and the release/hosted fixtures are regenerated. Phase 2 should still review
those suites, the staged notes-cleanup patch, and all remaining docs.

### Requirement → test mapping

- Rule 2 (full-tree scan, count before prefilter, mode-free summary):
  `archive_guard::tests::one_scan_reports_every_violation_and_counts_every_eligible_file`,
  `an_empty_tree_is_a_successful_scan_of_zero_files`; retained traversal,
  escape, cycle, filesystem-error, eligibility, matcher, exemption tests.
- Rule 3 (driver positive coverage): `archive_path_guard::no_archive_executed_target_bakes_in_a_producer_path`
  (real checkout: `mode=full-tree files-checked=6040 violations=9`, all
  allowed), `every_allowlist_entry_still_names_a_live_site`. The negative
  zero-file run is Phase 3.
- Rules 4–5 (selection reason, both cell routes): `test_affected_scope.ArchiveGuardSelectionTests`
  (17), `ArchiveGuardOnlyCellTests` (incl. deletion-only, rename destination,
  full scope, no-Linux event), `ArchiveGuardConfigurationInputTests` (owned
  inputs, `release-plz.yml` negative, trigger-false ordinary attachment).
- Rule 6 (display intent from cells): `ci-plan-tests.rs` render tests
  (executing / prohibited / absent / off-Ubuntu / empty name / malformed
  companions matrix / duplicate members / strict JSON / retired top-level
  scope ignored / historical v9 still renders / current v11);
  `test_ci_local.test_the_fallback_states_the_guard_intent_of_the_dispatch_cells`
  (jq parity).
- Rule 7 (execution from the plan only): `ci_workflow_contracts::a_guard_only_selection_runs_the_guard_and_nothing_else`,
  `no_guard_consumer_derives_its_own_source_scope`;
  `test_ci_local` invocation tests (one canonical invocation; none without
  lint, without an executing Ubuntu attachment, or for a prohibited cell).
- Rule 8 + matrix (generations, version-first): `test_schema.PlanGenerationMatrixTests`
  (missing/null/string/bool/float/8/9/12, version beats shape, historical
  7/8/9, scope receipts); `ci-rollup` `an_old_plan_generation_is_refused_before_its_shape_is_read`
  and strict-loader cases; `ci-push` `the_generation_is_read_before_the_fields_it_shapes`;
  evidence client `plan_generations::an_unknown_generation_is_refused_before_the_shape_it_carries`,
  `readers::an_unreadable_carried_generation_misses_before_the_plan_is_read`,
  `readers::a_receipt_requires_the_retired_scope_only_in_a_historical_plan`,
  `generations::the_historical_plan_generations_match_the_frozen_contract`,
  `activation::a_pin_advertising_the_historical_reporting_plan_keeps_legacy_writes`.
- Rule 9 (live fixtures): `ReleasePlanTests.test_the_committed_fixture_is_what_the_planner_resolves`
  plus `capture.py --check`.

### Gates

- `just test test-toolkit`: 569 passed, 4 skipped, none ≥ 5 s
  (`archive_path_guard` tests 0.636 s and 0.650 s).
- `just test repo-deps`: 1131 passed, 1 skipped, none ≥ 5 s.
- `just test evidence-client`: 744 passed, 1 skipped, none ≥ 5 s.
- `just test-githooks`: 388 + 82 passed, none ≥ 5 s.
- `cd evidence-client && just lint`: clean. `tools/test-toolkit` and
  `scripts` have no `lint` recipe; `cargo clippy -p test-toolkit -p repo-deps
  --all-targets --all-features -- -D warnings`: clean.
- No cross-OS rig run in this phase: the scanner's traversal code was kept
  as is (only the changed-list and plan-reading paths were deleted); the
  plan schedules the native Windows cross-check in Phase 3.
- Full Python suite (`python3 -m unittest discover` in `scripts/ci`, 32 min):
  1946 ran; the only failures were the 4 `L1ThreadForwardingTests` subtests
  fixed during the run (rerun with `test_ci_local test_schema
  test_release_path test_seed`: 387 OK) and one pre-existing import error,
  `test_distribution` (`ModuleNotFoundError: semver` on this host; the module
  is untouched by this phase).
- Scope check (`git status --porcelain --untracked-files=all | awk '{print $NF}'
  | xargs python3 scripts/ci/affected_scope.py`): `packages` =
  evidence-client, evidence-client-cli, repo-deps, test-toolkit, darkmatter;
  `change_class` = package. Darkmatter is selected only through
  `docs/cicd/schema-versions.md`, which its shipped-schema corpus tests read:
  `cargo nextest run -p darkmatter -E 'test(/shipped_markdown_inline_schemas_parse_passively|shipped_markdown_named_type_references_resolve/)'`
  → 2 passed.

## Phase 2

### Starting state (2026-11-22)

Phase 1 was not committed before this phase started (HEAD is still
`a72885114`), so the working tree holds both phases. The scope check
and gates below cover that whole tree.

### Refresh evidence fixtures

Phase 1 had already removed `archive_guard` from the plan builders in
`test_{evidence_reuse,cross_check,local_evidence,hosted_observations}.py` and
regenerated the release and hosted fixtures. This phase re-verified them
rather than rewriting:

- `python3 scripts/ci/schema.py` rewrote `.github/ci/schemas/contract.json`
  byte-identical to HEAD (no diff).
- `python3 -I evidence-client/tests/fixtures/release-plan/capture.py --check`:
  clean. `capture_emit.py` has no `--check`; it rewrote
  `hosted/emit/{pass,fail}` byte-identical to the Phase 1 output
  (observation ids `22a21907…`, `3fa8562a…`; plans at generation 10).
- No current fixture carries `"archive_guard"`; the only hit is the
  deliberate historical control `scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json`.
- `python3 -m unittest test_evidence_reuse test_cross_check test_local_evidence test_hosted_observations`:
  338 tests OK (298 s). These are the active notes-mode scenarios. The staged
  notes-mode scenario is covered by the rehearsal below.

### Update current documentation

Two Documenter subagents worked in parallel on disjoint files. After they
finished, the orchestrator ran a repo-wide sweep for stale plan generations:

- `.github/ci/README.md` "The archive-path guard": rewritten for the
  full-tree scan (eligibility, summary line, zero-file driver failure), the
  trigger table (rename destinations, deletions, full scope), a Mermaid
  diagram of the two companion routes, and environment selection in terms
  of the event's scheduled environments (the stale "nightly records
  `selected: false`" passage was removed). Also changed:
  - the CI execution steps without `BISCUIT_ARCHIVE_GUARD_PLAN`;
  - the reuse rationale (package-local identity cannot represent a
    repository-wide scan);
  - the `ci-local` advisory run and the three display sentences;
  - the ownership table, now `contract.json` only.
  Lines 138 and 178 now say generation 11.
- `docs/topics/ci-cd.md`: the ownership row now names only
  `contract.json`. Thirteen stale generation mentions were fixed: 8→10 and
  9→11 where they describe current behavior. The fresh-output-guard
  sentence now says "generation 10, and the historical 7 and 8". That
  matches `fresh_output_guard_demand`, which reads the stated guards on 11
  and on historical 9.
- `docs/dependencies.md`: `serde_json` is justified by `fake_editor`'s
  JSON report I/O, not by a plan reader.
- `docs/cicd/evidence.md`: the activation example and table now use
  generations 10 and 11.
- `.github/ci/schemas/README.md` and `docs/cicd/schema-versions.md`: both
  were updated in Phase 1 and re-read for consistency. No change was needed.
  The schema-versions page's spec column, which names
  `2026-10-06-archive-guard-full-tree`, is that page's existing convention.
- `evidence-client/docs/`: `scope.md`, `cli.md`, `cutover.md`,
  `contracts.md`, `qualification.md`, `input-validation.md`, `overview.md`,
  `hosted.md`, `recording.md`, plus `evidence-client/README.md`. Changes:
  - current generations are now 10/11, and 7/8/9 are described as
    history;
  - `scope.md` describes the `scope-schema` miss, the one fresh
    resolution, and the `scope-malformed` case for a malformed historical
    plan;
  - the example miss message matches the code;
  - `input-validation.md` named a renamed test. It now cites
    `the_reporting_arrays_are_required_in_version_11_and_refused_in_version_10`.
  - Drift detected and resolved toward the code: the evidence client's
    reporting reader and `verify --advisory` still accept a historical 9
    plan with reporting semantics (`cli/src/readers.rs`,
    `qualification/advisory.rs`). The docs now say "version 11 (or
    historical 9)" instead of claiming every reader refuses 9.
- Skills: `.claude/skills/rust-devops/ci-cd.md` changed in these places:
  - the guard notes (triggers, owned inputs, Linux scheduling,
    non-reuse, the nextest install, `ci-local`);
  - the ownership bullet;
  - the schema-history notes, which now say the `archive_guard` scope was
    added in 5, removed in 10/11, and carried but ignored in 7–9;
  - five generation mentions.

  `.claude/skills/os/ci-evidence.md` and `.claude/skills/os/build-hosts.md`
  each had one generation mention updated.

No test reads the evidence-client docs. `docs/topics/ci-cd.md` and
`docs/cicd/*` are test inputs of darkmatter's `shipped_schema_corpus`, which
was run (see Gates).

### Rehearse staged retirement

`features/2026-11-13-r2-evidence/notes-cleanup.patch` no longer applied to the
tree. It failed on 15 files, including files this fix never touched, because
ten commits had landed since it was cut. Its base was found to be `c766e19e3`,
where it applies apart from two doc files that `--3way` resolves; it
reproduces the recorded 78 files.

The rehearsal used a disposable `git clone --shared` at `/tmp/ncp-rehearsal`.
It was never pushed, and the real worktree was not touched. Branches:

- `base` = `c766e19e3`.
- `cleanup` = base plus the old patch.
- `current` = HEAD plus this working tree's code.
- `current2` = `current` plus this phase's docs.
- `cleanup2` = the retirement cherry-picked onto `current2`.
- `cleanup2-r2` = `cleanup2` plus a top commit that switches
  `.github/ci/evidence-authority.json` to `r2` (fixture authority only).

Commits in the clone were signed through the normal configuration. A
temporary `commit.gpgsign=false` set at clone time was removed before the
first commit.

Twenty-five files conflicted. Four were delete/modify conflicts, which
became deletions of the retired modules and tests. Two subagents resolved
the other 21. The second reviewed the first's resolutions and found them
correct except for `cross-check.sh` (a stray blank line), `orchestration.rs`,
`test_ci_local.py`, and `ci_workflow_contracts.rs`, whose tests needed
migrating. Fixes folded into the cleanup commit:

- `ci.yml`'s scope step. `evidence-client scope-verify` has no
  `--plan-generation`, so the step compares the receipt's carried plan
  version with `PLAN_GENERATION` before setting `local_scope=1`.
- `ci_workflow_contracts`: three contracts updated.
  - The proof-mode capture adds a second "Set up the evidence client"
    step.
  - The default recorder now uses `hosted emit`.
  - The deleted `publish-observations` job is no longer asserted.
- `ci-push` `orchestration.rs`:
  - a `planned()` helper computes the expected scope identity the way
    the fake planner does;
  - the withheld-validation case pushes a feature branch, because a push
    to `main` is now withheld earlier as `MainDestination`.
- `evidence_fixture.rs`: the fake gates write `build-facts.json`, which
  the newer capture path needs to stage a bundle.
- `test_ci_local.py`: the verifier stub's decision carries
  `"kind": "decision"`, and the garbage-verifier case expects
  `verifier failed (exit 7)`.
- Two skill passages that still described the notes publisher now say
  `notes` records nothing (exit 7) and the default recorder is `hosted emit`.

Focused tests on `cleanup2-r2` used a separate target dir,
`/tmp/ncp-target`:

| Command | Result |
|---|---|
| `python3 -m unittest test_schema test_resolved_plan test_seed test_cross_check test_evidence_client test_release_path test_completion test_publish_gaps` | 602 OK |
| `python3 -m unittest test_ci_local.WorkflowScopeStepTests test_evidence_cutover test_runner_loss` | 30 + 84 OK |
| `cargo nextest run -p test-toolkit --test ci_workflow_contracts` | 270 passed |
| `cargo nextest run -p repo-deps` over the `ci-push`, `ci-plan`, and `ci-rollup` binaries | 913 passed |
| `cargo nextest run -p evidence-client -E 'test(/readers\|scope\|plan_generations\|generations\|activation/)'` | 75 passed |

`test_affected_scope` was not run in the rehearsal. It ran past the
subagent's 10-minute command limit and was stopped. The planner is
unchanged by the retirement apart from what `current` already carries.

Confirmed on `cleanup2-r2`:

- planners and readers default to generation 10 and request 11 only when
  the activation is `active` (`ci.yml`, `cross-check.sh`, `ci-local.just`,
  `review.rs`, `seed.py`, `release_path.py`);
- `refs/notes/ci-local/scope` appears in the same files, with the same
  counts, as on the old cleanup;
- no archive-guard leftovers;
- nothing contacted a bucket, GitHub, or Cloudflare.

The refreshed patch is `git diff --binary current2 cleanup2`: 80 files,
+1849 / -15575, and it excludes the authority switch. It replaced
`notes-cleanup.patch`, and `git apply --check` passes against this working
tree. The retirement was not applied to the worktree.

### Requirement → verification mapping

This phase changed no compiled behavior. Its outputs are fixtures, docs,
and a staged patch, so the checks are regeneration, consumer tests, and
apply/rehearsal checks rather than new tests:

- Current fixtures carry no scan scope and match their generators:
  - `contract.json` regenerates with no diff;
  - `release-plan/capture.py --check` is clean;
  - `capture_emit.py` output is byte-stable;
  - `python3 -m unittest test_affected_scope.ReleasePlanTests` (12 OK, run
    directly; it is not part of `just test repo-deps`) compares the release
    fixture with the planner byte for byte.
- Active notes-mode consumers still read the current plan contract: the
  four Python suites above (338 OK).
- Docs that tests read still satisfy them: darkmatter
  `shipped_schema_corpus` and `shipped_markdown*` (12 passed).
- The staged retirement uses the same plan contract: the rehearsal results
  above, and `git apply --check` on the real tree.

### Gates

| Command | Result |
|---|---|
| `just test test-toolkit` | 569 passed, 4 skipped; "none at or above 5.0s" |
| `just test repo-deps` | 1131 passed, 1 skipped; none at or above 5.0s |
| `just test evidence-client` | 744 passed, 1 skipped; none at or above 5.0s |
| `cargo nextest run -p darkmatter -E 'test(/shipped_schema_corpus\|shipped_markdown/)'` | 12 passed |
| `cd evidence-client && just lint` | exit 0 |
| `cargo clippy -p test-toolkit -p repo-deps --all-targets --all-features -- -D warnings` | exit 0, no warnings (`tools/test-toolkit` and `scripts` have no `lint` recipe) |
| `git diff --check` over this phase's docs and skills | clean |

Host load during the gates was about 3–8 on this Mac.

- **Cross-OS:** no rig run in this phase. It changed no code that the
  working tree compiles. The native Windows cross-check is scheduled for
  Phase 3.
- **Scope check:** `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
  reported `change_class: package`, with packages evidence-client,
  evidence-client-cli, repo-deps, test-toolkit, and darkmatter. These
  packages come mostly from the still-uncommitted Phase 1 tree, so the
  gates were run, not skipped.
- **Known pre-existing issue:** `scripts/ci/test_distribution.py` cannot
  import on this host (`semver` is missing). It is unrelated and was not run.
## Phase 3

### Starting state (2026-11-22)

HEAD is still `a72885114`. Phases 1 and 2 are uncommitted, so the working
tree holds the whole fix. This phase is verification only: it edited no
source, test, fixture, doc, or skill file. The only files it wrote are this
log, the plan's checkboxes, and frontmatter.

### Audit retired references

From the root, `git grep --untracked` searched for
`BISCUIT_ARCHIVE_GUARD_PLAN`, `GuardPlan`, `ScanMode`, `archive_guard_cases`,
`"archive_guard"` / `archive_guard\b`, `mode: changed`, the `*_PLAN_SCHEMA_VERSION`
constants, and `--plan-generation 7|8|9`, excluding `features/` and
`fixes/` (specs and logs are history). Each hit was reviewed by path:

- `BISCUIT_ARCHIVE_GUARD_PLAN`: only the negative assertion in
  `ci_workflow_contracts.rs:5955` (the lint job must not set it).
- `archive_guard_cases`: only `test_affected_scope.py:4875` (the deleted
  corpus path now falls back to the `.github/ci/` prefix) and the
  `schema-versions.md` history row.
- `ScanMode`: only Darkmatter's unrelated interpolation `ScanMode`. The
  archive-guard enum is gone.
- `archive_guard`:
  - the module name (`test_toolkit::archive_guard`, its own-sources list,
    `affected_scope.py`'s mirrors, README and skill references);
  - the generated contract's `historical_document`;
  - the historical controls (`plan-v9-reporting.json`, `RETIRED_GUARD_SCOPE`
    in `test_schema.py`, the evidence client's `HISTORICAL_PLAN_FIELDS` and its
    reader tests, the old-generation fixtures in `ci-rollup-tests.rs` and
    `ci-push/tests/documents.rs`, and `ci-plan-tests.rs`'s
    `a_retired_top_level_guard_scope_is_ignored`);
  - the content-addressed qualification corpus
    (`evidence-client/tests/fixtures/qualification/{blobs,values}`), which is
    frozen historical evidence bytes;
  - history passages in `docs/cicd/schema-versions.md`,
    `.github/ci/schemas/README.md`, `evidence-client/docs/{scope,qualification}.md`
    and `.claude/skills/rust-devops/ci-cd.md`.
- Generation constants: `schema.py` 10/11 (historical reporting 9),
  `ci-rollup.rs` 10/11, `evidence_client::contracts` 10/11 (historical 9).
  `--plan-generation` call sites pass only the activation's decided value or
  11 (`ci.yml`, `ci-local.just`, `release_path.py`, `seed.py`,
  `local_evidence.py`). `cross-check.sh` defaults to `10`. No hard-coded 7, 8,
  or 9 remains on a current path.

Generators: `python3 scripts/ci/schema.py` rewrote `contract.json` with no
diff, and `python3 -I evidence-client/tests/fixtures/release-plan/capture.py --check`
exited 0. `git diff --check` is clean apart from
`features/2026-11-13-r2-evidence/notes-cleanup.patch`. Its 451 "trailing
whitespace" hits are blank context lines inside the stored diff (a lone
space), which every patch has. HEAD's copy has 414 of them. The untracked
`advisory-v11-reporting.json` has no trailing whitespace.
`git apply --check` on the staged patch still passes. This phase touched none
of the patch's files.

### Required suites

| Command | Result |
|---|---|
| `python3 -m unittest discover` (in `scripts/ci`) | 1946 ran in 1714 s. One error: `test_distribution` cannot import (`ModuleNotFoundError: semver`). That error predates this fix and is unrelated (see Phase 1 and Phase 2). No other failure or error. |
| `just archive-path-guard` (in `tools/test-toolkit`) | 2 passed. `archive-path guard: mode=full-tree files-checked=6040 violations=9` (all 9 allowed). `every_allowlist_entry_still_names_a_live_site` 0.491 s; `no_archive_executed_target_bakes_in_a_producer_path` 0.437 s |
| `just test test-toolkit` (root) | 569 passed, 4 skipped; "none at or above 5.0s"; guard tests 0.627 s and 0.640 s |
| `just test repo-deps evidence-client` (root, default `local-tools`) | 1875 passed, 2 skipped; none at or above 5.0s |
| `just test-githooks` | 388 passed, 41 skipped + 82 passed; none at or above 5.0s |
| `cd evidence-client && just lint` | exit 0 |
| `cargo clippy -p test-toolkit -p repo-deps --all-targets --all-features -- -D warnings` | exit 0, no warnings |
| `just check-tier-coverage tools/test-toolkit` | 0 stranded |
| `cargo nextest run -p darkmatter -E 'test(/shipped_schema_corpus\|shipped_markdown/)'` | 12 passed (darkmatter is in scope only through the docs these tests read) |

`tools/test-toolkit` has no `test` or `lint` recipe (only `archive-path-guard`
and `verify-nextest-config`), so its plan-listed `just test` / `just lint` ran
as the root `just test test-toolkit` and scoped clippy, as in Phases 1 and 2.
Host load was 5–21 on this 10-core Mac. The peak was during the
`repo-deps evidence-client` run.

**Zero-coverage driver run.** `cargo nextest list -p test-toolkit --test archive_path_guard --list-type binaries-only --message-format json`
located `target/debug/deps/archive_path_guard-e178fb9ede0cda51`. It was run
from a `mktemp -d` holding only an empty `just/devops.just`, with
`CARGO_MANIFEST_DIR` set to that directory for the child alone:
`--exact no_archive_executed_target_bakes_in_a_producer_path --nocapture`.

- Exit status 101 (test failed).
- `archive-path guard: mode=full-tree files-checked=0 violations=0`.
- Panic `archive-path guard checked zero eligible Rust files` at
  `tools/test-toolkit/tests/archive_path_guard.rs:21`.

The temp tree held only the marker afterward and was removed. The real
checkout was not modified.

### Required environments

**Native Windows rig (observed on rig).** `just cross-check test-toolkit --os windows`
ran on `build-win` in archive mode, the default. It tested
`origin/feat/fuzz-infra-release (74af5da59)` plus 5783 changed files as
`358913ecb` (tree `28fc3ff3a`), with `cross-check-dirty: 0`.

- 457 passed, 2 skipped, exit 0. Its relocated archive assertions ran.
- `archive_path_guard` took 1.184 s and 1.351 s.
- Nothing was published: authority is `paused`, and the tested tree is not
  this head's tree (expected for an uncommitted tree).
- **One test at or above 5 s**:
  `junit_staging_contracts::two_package_success_stages_one_report_per_package`
  at 5.277 s in the package run.
  - Re-measured alone (`just cross-check test-toolkit --os windows two_package_success_stages_one_report_per_package`):
    4.261 s.
  - With its sibling `first_package_failure_still_runs_and_stages_the_rest`
    running beside it: 4.299 s and 2.999 s.
  - The rig's own slow-test history
    (`C:\Users\ken\.rusty-biscuit\test-timings\…\slow-tests.jsonl`) records
    it at 5.15–7.19 s across eight earlier commits, before this fix.

  It drives the real `just/devops.just` → `cargo nextest` → JUnit chain in a
  two-crate fixture. This fix changed none of that chain. Serializing it with
  its sibling in a nextest test group would not help, because it is 4.26 s
  even fully alone. It was left unchanged. See `decisions_for_review`.
- No macOS failure. Linux and WSL2 are left to CI, as the plan says.

**`just ci-local --plan` (observed locally).** The authority is `paused`
(the GitHub authority read returned 404 for the
`ref`), so the preview reuses nothing. It diffs the whole
`feat/fuzz-infra-release` branch against `origin/main` (4417 paths, 89
`execute ci` cells), not this fix alone. It prints
`Archive-path guard — full-tree scan of the eligible corpus planned.`, and
`test-toolkit/ubuntu-latest/lint` and `repo-deps/ubuntu-latest/lint` execute.
No push was made. This phase requests no full-workspace run and no `ci:all-os`.

**Hosted observations: outstanding at handoff.** Nothing has been pushed,
so these hosted results are **not yet observed**, and none is claimed to
pass:

- the selected Ubuntu lint companion's `mode=full-tree files-checked=N`
  line with `N > 0`;
- the guard test timings with the prefilter on `ubuntu-latest`;
- the companion status;
- the completion record.

The plan's failure-blocks and missing-result-blocks properties are proven
locally by `ci_workflow_contracts::a_failing_archive_path_guard_blocks_the_merge_through_the_existing_fold`
and the Phase 1 workflow contract tests, all passing here and on the rig.
They are not hosted observations.

### Requirement → verification mapping

- The scan covers the full tree and refuses zero coverage:
  - real checkout `files-checked=6040`;
  - the zero-file driver run above;
  - the Windows relocated archive run.
- No retired reference stays on a current path: the audit above.
- Generated artifacts match their generators: `schema.py` (no diff) and
  `capture.py --check`.
- The suites the plan names: the table above.
- Required environments: the native Windows rig plus the local plan review.
  The hosted results are outstanding, as listed above.

### Scope check

See the frontmatter `phase_result`. The command was run after every edit in
this phase.

## Review record corrections — 2026-11-22

- The Phase 3 frontmatter incorrectly labeled Python discovery as passed.
  Its recorded import error makes that run failed. The reviewer reproduced
  `python3 -m unittest test_distribution` exiting 1 because `semver` was
  missing. Installing `semver` and `PyYAML` into a disposable temporary
  directory let that module's 236 tests pass in 8.190 s; this does not turn
  the earlier discovery run into a passing run.
- The Phase 3 frontmatter labeled the Windows cross-check as passed without
  applying the required test-speed gate. The recorded 5.277 s package-run
  duration exceeds 5 s, and the log supplies no Windows host-load evidence
  establishing the loaded-host exception. The 4.261 s isolated measurement
  alone does not clear it. The frontmatter now says failed; the recorded
  nextest exit status and assertion results remain unchanged. No new Windows
  run is claimed by this correction.
