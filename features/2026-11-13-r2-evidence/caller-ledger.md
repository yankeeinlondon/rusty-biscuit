---
kind: notes
created: 2026-11-15
---

# Caller ledger: CI evidence producers and readers (Phase 1 freeze)

This ledger is the frozen inventory of every concrete production caller that Phase 5 (Waves 8 and 9) and Phase 8 (Wave 14) must migrate or delete. It records what each caller does with evidence today, how its callers observe it (exit codes and machine-read stdout/stderr), which tests own it, which responsibilities must survive the migration, and which `evidence-client` command or library call replaces it.

Scope rules used to build it:

- A caller is any production file that reads or writes `refs/notes/ci-local/*`, calls `local_evidence.py`, `observation_notes.py`, `hosted_observations.py`, `reuse_validation.py`, `evidence_index.py`, or `seed.py`, calls `tools/evidence-store/`, or is named by the plan as a Phase 5 owner (release and distribution authorization included).
- Line references are `path:line` against the working tree on 2026-11-15 (branch `feat/fuzz-infra-release`).
- "Replacement" uses only the fixed CLI surface from the plan's Phase 5 paragraph, or "retained in Python" / "retained in Rust (ci-push)" where the plan keeps the responsibility outside the client.
- Test files, fixtures, docs, and `features/`/`fixes/` specs are listed as owners, not as callers.

## Entries

### 1. `.githooks/pre-push` and `.githooks/pre-push-dispatcher`

- **What runs:** `pre-push-dispatcher` (installed by `justfile:_ensure-git-hooks`, `justfile:2065-2069`) resolves the active worktree's hook and `exec`s it (`.githooks/pre-push-dispatcher:16`). `pre-push` `cd`s to the checkout top and `exec cargo run --quiet -p repo-deps --no-default-features --features local-tools --bin ci-push -- "$@"` (`.githooks/pre-push:23`).
- **Evidence role:** launcher only. No direct evidence I/O; every record/publish/verify/scope call happens inside `ci-push`.
- **Exit behavior:** `1` if the checkout cannot be resolved (`.githooks/pre-push:20`) or the dispatched hook is missing/not executable (`.githooks/pre-push-dispatcher:8,13`); otherwise the `ci-push` exit status (entry 2).
- **Owning tests:** `scripts/ci-push/integration/dispatcher.rs::the_dispatcher_runs_each_linked_worktrees_own_hook`; `scripts/ci-push/integration/launcher.rs` (`the_real_ci_push_reviews_an_auto_push_without_gates`, `the_real_ci_push_runs_the_gates_of_a_strict_push`, `windows_git_bash_strict_push_reaches_the_real_ci_push_through_the_launcher`). Recipes: `just test-githooks` (`justfile:218`) → `test-pre-push-dispatcher`, `test-pre-push-hook`.
- **Must survive:** worktree-aware Cargo freshness (no cached binary; `cargo run` rebuilds exactly when sources change, comment at `.githooks/pre-push:12-15`); per-worktree dispatch; argument/stdin pass-through without shell rewriting.
- **Replacement:** unchanged launcher. `ci-push` links the `evidence-client` library in-process (plan Wave 8), so the hook gains no new process.

### 2. `scripts/ci-push.rs` (binary entry)

- **What runs:** `main` installs cancellation handlers, builds a `PushRequest` from argv/stdin/`RUSTY_BISCUIT_PRE_PUSH`/`RUSTY_BISCUIT_PRE_PUSH_AREAS`, and calls `repo_deps::ci_push::run` (`scripts/ci-push.rs:44-61`).
- **Evidence role:** none directly; owns exit precedence.
- **Exit behavior (as Git observes it):**
  - `0` allowed (including every advisory scope/validation publication failure; these never change the exit code).
  - `1` invalid mode, invalid selection, malformed stdin, constraint refusal (`scripts/ci-push/mod.rs:278-281`), or an unhandled error (`scripts/ci-push.rs:55`).
  - `2` review failure: base/tree/plan/evidence could not be established (`scripts/ci-push/mod.rs:274`).
  - gate status clamped to `1..=127` in `strict` (`scripts/ci-push/mod.rs:778-786`); `warn` lets an ordinary gate failure through with exit 0.
  - interruption: `128 + signal` (`130`, `143`, `129`; `scripts/ci-push/process.rs:97-108`), and an interruption outranks any computed status (`scripts/ci-push.rs:59`).
- **Owning tests:** `scripts/ci-push/tests/run.rs`, `scripts/ci-push/tests/process.rs`, `scripts/ci-push/tests/orchestration.rs::an_interrupted_run_blocks_even_in_warn_and_withholds_validation`.
- **Must survive:** "an interruption outranks whatever the run concluded"; advisory (non-blocking) publication; the 0/1/2/gate/128+n mapping.
- **Replacement:** unchanged entry; library calls replace the Python helpers below.

### 3. `scripts/ci-push/review.rs`

- **What runs:** `review_push` (`:96`) → `review_context` (`:487`) per context:
  1. planner: `affected_scope.py --event … --plan-out plan.json --base … --head … (--all | --arguments-file …)` from the materialized committed tree (`:525-553`);
  2. **verify:** `local_evidence.py verify --cells --plan plan.json --base … --head … --rejections rejected.json` with cwd = the developer checkout (`:560-580`); stdout (JSON array of accepted cells) is written to `accepted.json`;
  3. overlay: `affected_scope.py --apply-to plan.json --accepted-cells … --evidence-rejections … --resolved-plan --plan-out review.json` (`:582-601`);
  4. render via `PushSession::render_plan` (`ci-plan-render`, entry 13) and `check_constraints` (`:666-718`) against `<home>/.rusty-biscuit/ci-constraints/<repository>/` or `BISCUIT_CI_CONSTRAINTS_DIR`;
  5. **scope-record:** `record_scope` (`:721-780`) runs `local_evidence.py scope-record --plan … --scope … --base … --head …` for HEAD's first context only and keeps stdout as `scope-receipt.json`.
- **Evidence role:** verify (read all `refs/notes/ci-local/<environment>` refs that exist locally), scope-record, local-constraint enforcement.
- **Exit behavior:** a planner, verify, or apply failure blocks with `BlockReason::Review` → exit `2`; a constraint refusal or an unreadable reviewed plan → exit `1`; scope-record failure is advisory (prints "Scope evidence RECORDING failed…", exit unchanged) except an interrupted scope-record, which blocks as `Interrupted` (`:753-755`). An all-zero base records no scope receipt (`:731-736`).
- **Owning tests:** `scripts/ci-push/tests/orchestration.rs` (`scope_is_published_after_every_review_and_before_auto_decides` `:1123`, `a_refused_scope_recording_still_feeds_the_reviewed_plan_to_the_gates` `:1154`, `a_later_context_failure_publishes_nothing_and_runs_no_gate` `:921`, `a_renamed_refspec_binds_a_record_under_either_branch_name` `:1076`); `scripts/ci-push/tests/parity.rs` (`scope_only_runs_no_gate_but_still_resolves_scope`, `an_unreadable_plan_blocks`); `scripts/ci-push/tests/constraints.rs`; `scripts/ci-push/integration/push.rs::a_strict_push_to_main_reviews_publishes_scope_and_hands_the_gates_the_reviewed_plan`; `scripts/ci-push/integration/parity.rs` with `evidence_fixture.rs`.
- **Must survive:** local constraints/bans decided on the evidence-applied plan (never in the planner); first-context-only scope receipt; worktree-aware review (planner runs from the committed tree, verification against the developer clone); review-failure blocking semantics.
- **Replacement:** verify → in-process library `verify` (plan: "Call the library in-process from `ci-push`"); scope-record → in-process library `scope-record` producing the same bytes; `affected_scope.py` planning and `--apply-to` → **retained in Python**; constraint check → **retained in Rust (`ci-push/constraints.rs`)**.

### 4. `scripts/ci-push/evidence.rs`

- **What runs:**
  - `publish_scope` (`:83-111`) attaches `scope-receipt.json` to HEAD on `SCOPE_NOTES_REF = "refs/notes/ci-local/scope"` (`:22`) through `PushSession::publish_scope_note` and pushes it.
  - `publish_validation` (`:114-259`): `withhold_reason` (`:262-300`) checks, in order, interrupted, outgoing head missing, selection override, initial dirty, head changed, final dirty, incomplete, no reviewed comparison, no local plan, empty manifest; unsupported OS is checked next (`:129-131`). Reports are copied to `${BISCUIT_CI_EVIDENCE_DIR:-~/.rusty-biscuit/ci-evidence}/<head>/<environment>/` **before** any receipt names them (`:134-155`). Then:
    - **record:** `local_evidence.py record-cells --plan … --stage <staging>/reports --base … --head … --environment … --report-dir … --prior-receipt <empty file>` (`:162-179`); stdout is the version-2 receipt;
    - **publish:** `observation_notes.py publish-receipt --receipt … --plan … --head … --environment … --remote <remote>` (`:206-219`).
- **Evidence role:** record, publish, scope publication, durable local report retention.
- **Exit behavior (all advisory; never change the hook's exit):** `Validation::Published`; `RecordedLocally` when `publish-receipt` exits `4` (`:237`); `PublishFailed` on any other publish failure; `RecordFailed` on any `record-cells` failure; `Withheld(reason)`; retention failure returns `false` so the staging directory is kept and its path printed (`scripts/ci-push/mod.rs:559-565`). Scope: `Published`, `Failed` (advisory text), or `NotRecorded`.
- **Owning tests:** `scripts/ci-push/tests/orchestration.rs` (`a_clean_head_feeds_its_reviewed_plan_to_the_gates_and_publishes_validation` `:1200`, `a_run_that_is_not_the_outgoing_trees_withholds_validation` `:1313`, `a_host_without_a_ci_environment_withholds_validation` `:1324`, `reports_that_cannot_be_retained_publish_no_receipt_and_stay_readable` `:1356`, the `recorded_locally`/`publish_failed`/`record_refused` cases `:1376-1378`, `a_strict_failure_publishes_its_complete_evidence_then_blocks` `:1264`, `warn_lets_an_ordinary_failure_through_and_still_publishes_it` `:1281`); `scripts/ci-push/tests/parity.rs`; `scripts/ci-push/integration/parity.rs` (`a_recipe_interruption_withholds_earlier_reports` `:336`, `assert_scope_receipt_base`, `assert_no_validation_note`); `scripts/ci-push/integration/evidence_fixture.rs:1256`.
- **Must survive:** retain-before-publish boundary (plan rule 11 names `publish_validation` as its evidence); withhold ordering and reasons; dirty/filtered/interrupted refusal; durable report directory layout read by `evidence_index.py`; advisory publication with "retained locally" distinct from "failed"; scope notes ref `refs/notes/ci-local/scope` (plan rule 12).
- **Replacement:** `record-cells` and `publish-receipt` as in-process library calls with verified PR/branch destination selection; the `4` "recorded locally" state maps to the client's retained-local result; scope publication → **retained** (`refs/notes/ci-local/scope`, Git transport).

### 5. `scripts/ci-push/host.rs` (with `scripts/ci-push/git.rs::attach_note`)

- **What runs:** `HostServices::python` runs helpers through the selected interpreter (`:198-205`); `render_plan` calls `crate::ci_plan_render::render_document` (`:207-210`); `publish_scope_note` calls `git.rs::attach_note` (`scripts/ci-push/git.rs:894`, refreshes `+refs/notes/ci-local/scope:…` from the remote, writes via git2) then `push_ref` (`:212-215`); `run_gates` runs `just pre-push <selection>` with the gate environment (`:217-243`); `environment` maps the host OS through `evidence.rs::ci_environment` (`:245-249`; `scripts/ci-push/evidence.rs:72-81`: `macos-latest`, `windows-latest`, `wsl2-ubuntu` when the Linux kernel names Microsoft, else `ubuntu-latest`).
- **Evidence role:** scope-note transport, rig/host environment attribution, Python process boundary.
- **Exit behavior:** errors surface as `String`/`ProcessError` to evidence.rs/review.rs (entries 3–4).
- **Owning tests:** `scripts/ci-push/tests/git.rs::a_scope_note_matches_git_notes_add_and_is_pushed`; `scripts/ci-push/tests/python.rs`; `scripts/ci-push/integration/python.rs`; the fake `PushServices` in `scripts/ci-push/tests/orchestration.rs` (`publish_scope_note` stub).
- **Must survive:** scope note bytes identical to `git notes add -F` output; WSL2 attribution by kernel string; interpreter selection for any remaining Python (planner, `--apply-to`).
- **Replacement:** `python` calls for verify/record/publish are replaced by library calls; `publish_scope_note` **retained**; `environment` **retained** (feeds `record-cells` attribution).

### 6. `just/ci-local.just`

- **What runs:**
  - `ci-local` (`:124`): with `--plan`, runs `local_evidence.py verify --cells --plan <plan_view> --base <merge_base> --head HEAD --rejections …` then `affected_scope.py --apply-to … --accepted-cells … --evidence-rejections … --resolved-plan --plan-out …` (`:333-344`); stderr of verify is discarded and a nonzero verify silently skips the overlay. With `--plan-in` (the hook's path), the fed plan is projected with `--apply-to` only (`:272`). Prohibited cells print and `exit 1` (`:442-450`). Stages reports to `BISCUIT_CI_REPORTS_OUT` / `BISCUIT_JUNIT_STAGE_DIR` and writes the `interrupted` marker (`:485-513`) that `withhold_reason` reads.
  - Self-test list (`:590-600`) runs `test_evidence_index.py` among others, locally only.
  - `ci-evidence` (`:816-817`): `python3 scripts/ci/evidence_index.py {{ args }}`.
- **Evidence role:** read/verify for plan preview; inspect (local store); report staging and interruption marker for the hook.
- **Exit behavior:** `ci-local --plan` exits `1` when a prohibited cell has no qualifying evidence, else `0`; verify failure is not surfaced. `ci-evidence` exits with `evidence_index.py` (always `0` unless argparse `2`).
- **Owning tests:** `scripts/ci/test_ci_local.py` (108 tests; e.g. `test_gates_use_local_evidence_profile_and_an_unwrapped_reserved_target`, `test_a_package_the_plan_does_not_carry_runs_nothing`); `scripts/ci/test_evidence_index.py`; `scripts/ci-push/integration/parity.rs` (recipe interruption).
- **Must survive:** local constraint refusal (`exit 1` on prohibited cells); preview of reused cells before pushing; `interrupted` marker contract; local inspection of unpublished runs.
- **Replacement:** `verify` (via the CLI, as plan Wave 8 says "other launchers use the exact CLI surface"); `ci-evidence` → `inspect` with local retained/pending/unavailable-commit data; `--apply-to` and constraint projection **retained in Python**; self-test list updated in Phase 8.

### 7. Root `justfile` recipes

- **What runs:** `pre-push` → `just ci-local --l2 {{ selectors }}` (`justfile:161-162`); `cross-check` → `./scripts/cross-check.sh` (`:173-174`); `ci-seed` → `python3 scripts/ci/seed.py {{ args }}` (`:197-198`); `evidence-store` → `tools/evidence-store/justfile` (`:205-206`, local only); `test-githooks` (`:218`).
- **Evidence role:** launchers. `release-ready` **does not exist** in any justfile today.
- **Exit behavior:** pass-through of the launched command.
- **Owning tests:** via entries 6, 8, 9; `tools/test-toolkit/tests/ci_workflow_contracts.rs` asserts recipe/workflow wiring in several places.
- **Must survive:** recipe names used by docs and by `ci-push::run_gates` (`just pre-push`).
- **Replacement:** `ci-seed` and `cross-check` unchanged launchers whose scripts call the CLI; new `release-ready` recipe → `release ready` (read-only, plan Phase 5 paragraph); `evidence-store` removed in Phase 9.

### 8. `scripts/cross-check.sh`

- **What runs:** for each selected rig leg in archive mode (`is_rig`: `wsl`, `windows`; `:157-159`):
  - **retry-predecessor** before the leg starts: `observation_notes.py retry-predecessor --head HEAD --environment <env> --package <pkg>` (`:960-961`), stderr discarded, empty on failure;
  - **publish (rig):** `publish_rig_observation` (`:621-686`) runs `observation_notes.py publish-receipt --kind rig --plan … --package … --environment … --reports-dir <fetched> --evidence-dir ${BISCUIT_CI_EVIDENCE_DIR:-~/.rusty-biscuit/ci-evidence} --run-id … --head … --base <merge-base origin/main> --tested-tree … --exit-code … --duration … --host-label … --remote origin [--run-filters] [--remote-dirty] [--build-key] [--build-digest] [--retry-of]` (`:677-686`) right after each leg ends and before the next leg starts (`:986-988`).
- **Evidence role:** rig record + publish; retry predecessor; durable per-run proof directory `<evidence dir>/<head>/<environment>/<package>-L1-<run id>/` (comment `:95-98`).
- **Exit behavior:** script exits `0` only when every selected leg passed, otherwise `1` (`print_summary`, `:911-915`); `2` for usage/setup errors (`:170-231`, `:321-333`); `130`/`143` on INT/TERM (`:942-943`). A host's `75` (rig clone lock held after a 30-minute wait, `:43`, `:405`, `:826`) is reported `BUSY`; ssh `255` is `UNREACHABLE`; neither publishes (`:975-988`). The publisher's `0` (published), `3` (declined/nothing recorded), `4` (recorded locally, not pushed) are accepted silently because the publisher printed which (`:688-690`); any other publisher status prints "the publisher failed (exit N)".
- **Owning tests:** `scripts/ci/test_cross_check.py` (55 tests; `test_a_wsl_leg_publishes_a_wsl2_observation_and_nothing_else` `:1084`, `test_an_unreachable_origin_keeps_the_observation_local` `:1216`, `test_a_busy_rig_is_reported_as_busy_not_as_a_test_failure` `:1228`, `test_a_legs_predecessor_is_fixed_before_the_leg_runs` `:1359`, `test_a_leg_with_nothing_to_retry_names_no_predecessor`); `tools/test-toolkit/tests/ci_workflow_contracts.rs::cross_check_unix_builds_neutralize_host_compiler_wrappers`; `just cross-check-test`.
- **Must survive:** predecessor fixed before the leg runs; publication per leg so earlier proof survives a later failure or interruption; interrupted legs record nothing; dirty-remote/filtered/native-mode/no-manifest refusal; rig environment attribution by leg; busy/unreachable distinct from failure; durable proof directory.
- **Replacement:** `retry-predecessor` and `publish-receipt` (rig kind) via the CLI; exit mapping `0`/`3`/`4` preserved as the "producer adapters' existing refused/rejected/retained-local exits" (plan rule 25); rigs write main observations only at a verified ancestor of `origin/main` (rule 13).

### 9. `scripts/ci/seed.py`

- **What runs:** `main` (`:373-418`): `pin_revision` (`:92-124`; checkout must be the pinned commit, clean, and an ancestor of `origin/main`; preview only warns); `fetch_notes` (`:127-143`; non-forced `git fetch origin refs/notes/ci-local/{windows-latest,wsl2-ubuntu}` that never overwrites local notes); `resolve_plan` (`:146`; `affected_scope.py --all --event schedule`); `verified_cells` (`:221-223`) → `local_evidence.verify_cells(plan, ZERO_REVISION, commit)`; per owing package `run_cross_check` (`:238-249`) → `scripts/cross-check.sh <pkg> --os windows|wsl`; `pass_lock` (`:307-318`, `mkdir` lock under `<evidence dir>/seed/<seed id>/lock`); state at `<evidence dir>/seed/<seed id>/state.json` (`write_state` `:260`, `read_state` `:280`).
- **Evidence role:** verify (in-process import of `local_evidence`), per-environment note fetch, orchestration of rig publication.
- **Exit behavior:** `0` every requested cell proved or a governed accepted gap; `1` any cell unproved (`:415`); `2` a `SeedError` precondition (dirty, unpinned, not on `origin/main`, no planned cell); `75` (`EXIT_LOCKED`) another seed holds the pass lock (`:418`); `--plan` preview exits `0`. Leg classification: `75` busy, `255` unreachable, `0` proved or "published nothing", other failed (`classify`, `:226-235`). No explicit `KeyboardInterrupt` handling; resume relies on per-leg publication by `cross-check.sh` and re-verification.
- **Owning tests:** `scripts/ci/test_seed.py` (23 tests; `test_already_proved_cells_are_reused_and_never_run` `:106`, `test_proof_published_before_an_interruption_survives_it_and_resume_runs_the_rest` `:133`, `test_the_seed_exits_nonzero_while_a_higher_tier_stays_unproved` `:226`, `test_a_second_pass_on_the_same_seed_is_refused` `:322`).
- **Must survive:** pinned clean `main` ancestor check (rule 13 names `seed.py::pin_revision`); resumable seed lock and state file as progress report only; L1-only gate set (`SEED_GATES`); busy/unreachable reporting; exit codes above.
- **Replacement:** `verified_cells` → `verify` via the CLI (through the thin launcher); `fetch_notes` **removed** (plan: "remove per-environment note fetches"); pinning, lock, state, and orchestration **retained in Python**.

### 10. `scripts/ci/evidence_client.py`

- **Status: does not exist.** Plan Wave 8 creates it as the thin launcher: launch the fresh/pinned binary, validate protocol and exit, project results. It has no tests yet.

### 11. `scripts/ci/affected_scope.py`

- **What runs (evidence-related only):**
  - `inherited_blockers` (`:4083-4111`) does a local `import local_evidence` and calls `local_evidence.blocking_evidence(...)` with `contextlib.chdir(root)` so notes are read from that repository; used through `apply_policy_delta` (`:4698`). The plan calls this `blocking_inherited_cells`; that name does not exist in the code.
  - `main` (`:6050`): with `--anchors`, `coverage_anchor_groups(...)`; with `--artifact-repo`, local `import hosted_observations` and `hosted_observations.gh_probe(args.artifact_repo)` (`:6070-6080`) passed as `report_probe`.
  - `--apply-to` / `--accepted-cells` / `--evidence-rejections` (`:5841-5850`) overlays a verifier's accepted set onto a carried plan without selection; `check_evidence` (`:3147`) substitutes a passing per-cell L1 for a check cell (rule 27); `--constraints` / `read_prohibitions` (`:5885`, `:6017`) projects local bans.
  - `SUITE_REGISTRY` (`:255-280`) registers the Python companion suites to `repo-deps`.
- **Evidence role:** reuse check for anchor-inherited cells (read notes), hosted report probe, overlay/projection.
- **Exit behavior:** argparse errors `2` (including forbidden flag combinations at `:5976-5990`); exceptions `1`; stdout is the legacy scope document; `--plan-out` writes the canonical plan.
- **Owning tests:** `scripts/ci/test_affected_scope.py` (496 tests; `test_without_a_later_failure_everything_stays_inherited` `:10620`, `test_a_later_rig_failure_at_the_anchor_reopens_only_that_cell` `:10636`, `test_the_cli_plans_by_event_and_refuses_it_with_apply_to` `:3203`); `scripts/ci/test_resolved_plan.py`; `scripts/ci/test_evidence_reuse.py` (`test_an_artifact_reference_needs_a_probe_that_finds_it` `:2005`); `scripts/ci/test_constraints.py`.
- **Must survive:** `--apply-to` performs no selection and reads nothing from the checkout; constraint projection; L1-to-check substitution; outages add work, never remove it.
- **Replacement:** `inherited_blockers`' `local_evidence` import and `main`'s `gh_probe` → the client via `evidence_client.py` (`verify`, with anchors from `anchors read`), Rust owns report availability and qualification; `--apply-to` and constraint projection **retained in Python**; `SUITE_REGISTRY` updated in Phase 8.

### 12. `scripts/ci-rollup.rs` (locator rendering)

- **What runs:** `Evidence` (`:330-345`) documents `ref` as `refs/notes/ci-local/<environment>`; `PlanEvidence`/`EvidenceLink`/`ReceiptHost` (`:1610-1667`) accept both the whole-environment string and the per-cell `{ref, commit, host{os,kernel,report_dir}}` shapes; `PlanEvidence::link` (`:1692-1735`) builds the rendered locator, preferring `host.report_dir`; `plan_expected_cells` fills a missing ref with `format!("refs/notes/ci-local/{}", cell.environment)` (`:1873-1875`) and renders `not recorded (v1 receipt)` for count-less acceptances; `check_reused_proof` (`:1740-1760`) refuses a reused cell whose origin is not off-run.
- **Evidence role:** reads plan evidence projections; renders locators in the coverage audit.
- **Exit behavior:** `bail!` on an inconsistent reused cell (nonzero exit in the audit job).
- **Owning tests:** `scripts/ci-rollup-tests.rs` (`a_version_one_whole_environment_acceptance_still_reads_as_reused` `:7707`, `state_skip_when_evidence_exists_but_nothing_executed` `:397`, `evidence_for_an_unscheduled_cell_is_reported_not_dropped` `:736`).
- **Must survive:** off-run origin check; v1 "not recorded" rendering; report location shown to a reviewer.
- **Replacement:** not a CLI caller; renders the client's decision-JSON locator (R2 key/attachment) instead of a notes ref. Owned by plan Wave 8 "Wire planner inspection".

### 13. `scripts/ci-plan-render.rs` (discovered; not named in the plan)

- **What runs:** `detail` (`:201-224`) renders a reused cell's `evidence.evidence.ref` or `evidence.ref` (falling back to `published evidence`) plus measurements. Called by `ci-push` (`host.rs:207-210`, `crate::ci_plan_render::render_document`) and by the `ci-plan` binary that `just ci-local --plan` uses (`just/ci-local.just:396-401`).
- **Evidence role:** renders locators in the developer-facing plan view.
- **Exit behavior:** rendering errors are reported as "(the resolved plan could not be rendered: …)" in the hook (`review.rs`), not as a block.
- **Owning tests:** `scripts/ci-plan-tests.rs` (fixtures with `"ref":"refs/notes/ci-local/wsl2-ubuntu"` at `:21` and `macos-latest` at `:46`; assertion at `:133`).
- **Replacement:** same as entry 12 (render the client's locator); fixtures need updating with the accepted-evidence fixtures.

### 14. `scripts/ci/local_evidence.py` (module being ported, then deleted in Phase 8)

- **CLI (`parse_args` `:1800`, `main` `:1904`):**
  - `record-cells` → stdout v2 receipt (production caller: entry 4).
  - `scope-record` → stdout scope receipt via `record_scope` (`:1131`) (caller: entry 3).
  - `scope-verify --base --head --plan-out --scope-out [--reason-out] [--event]` → writes plan + legacy scope; **exit `3` on a miss** with `scope-verify: <reason>` on stderr and the coded reason in `--reason-out` (`:1930-1942`) (caller: entry 22).
  - `verify --cells --plan --base --head [--rejections FILE] [--artifact-repo OWNER/REPO]` → stdout compact JSON array of accepted cells; rejections JSON to the file; `--artifact-repo` imports `hosted_observations.gh_probe` (`:1964-1979`) (callers: entries 3, 6, 22).
  - `record` (v1), `cross-check`, and `verify --scope` (v1 `verified_environment`) have **no production caller** found; `cross-check` exits `3` on refusal (`:1960-1962`); `record_cross_check` is reached in-process from `observation_notes.py` (`:668`).
  - Exit codes otherwise: argparse `2`; `SystemExit("verify --cells requires --plan")` and uncaught exceptions `1`.
- **Library entry points used by callers:** `verify_cells` (`:449`; seed.py, observation_notes/hosted tests), `blocking_evidence` (`:524`; affected_scope), `load_plan` (`:311`), `_planned_features`, `record_cross_check`, `receipt_cell`, `staged_records`, `prefetch_revisions`, `revision`, `just_gate_inputs`, `gate_global_inputs`, `cross_check_rejection`, constants `NOTES_PREFIX` (`:54`), `SCOPE_NOTES_REF` (`:59`), `RECORDABLE_GATES = ("L1","L2","browser")` (`:66`), `ZERO_REVISION` (`:320`), `CROSS_CHECK_HOSTS`, `BACKEND_PROVEN_GATES`, `BACKEND_PROOFS_FILE`; legacy reader `_read_legacy` (`:711`); `verify_scope` (`:1159`).
- **Owning tests:** `scripts/ci/test_local_evidence.py` (31; `test_a_receipt_binds_the_exact_base_head_and_tree` `:279`, `test_a_missing_note_is_scope_missing` `:313`, `test_every_miss_code_is_in_the_shared_vocabulary` `:381`); `scripts/ci/test_evidence_reuse.py` (180); fixtures `scripts/ci/plan_fixtures.py`, `scripts/ci/fixtures/pre-push/affected_scope_stub.py`. Mirror: `tools/test-toolkit/src/evidence.rs:40` ("Mirrored by `scripts/ci/local_evidence.py`").
- **Must survive (rule 12):** `scope-record`/`scope-verify` bytes and `refs/notes/ci-local/scope`; v1 legacy reading (pass-only, whole-environment) for `import-notes`; scope miss exit `3`; the shared miss/rejection vocabulary (`schema.SCOPE_REJECTIONS`).
- **Replacement:** `record-cells`, `scope-record`, `scope-verify`, `verify`; legacy reading → `import-notes`; deleted after Phase 8.

### 15. `scripts/ci/observation_notes.py` (module being ported)

- **CLI (`main` `:771-868`):**
  - `publish-receipt --kind hook --receipt --plan --head --environment [--remote] [--no-push] [--json]`: `0` published; **`3`** nothing recorded (`PublicationError`/`ValueError`/`OSError`/`KeyError`, message `publish-receipt: no observation recorded - …`); **`4`** recorded locally but not pushed (`publish-receipt: local only - …`); `--json` prints `{local, published, attempts, error}`; `--retry-of` with hook kind is an argparse error `2`.
  - `publish-receipt --kind rig …`: `publish_rig_cell` (`:721-761`) returns `0` published, `3` declined/nothing recorded (removes the proof directory when publication fails before recording), `4` recorded locally only; stdout/stderr lines start with `cross-check:`.
  - `retry-predecessor --head --environment --package [--gate L1]`: prints the predecessor observation ID or an empty line, exit `0`.
- **Library entry points used by callers:** `publish` (`:417`; used by `hosted_observations.py`), `PublicationError`, `with_identity`, `retry_predecessor` (`:285`), `receipt_observations` (`:117`), `hook_features` (`:179`), `record_rig_cell` (`:543`); `MAX_ATTEMPTS = 5` (`:65`).
- **Write protocol today:** local notes ref first, then fetch remote into a scratch ref, union, rebase local notes, non-force push, retry with jitter up to 5 times (module docstring `:1-30`).
- **Owning tests:** no dedicated `test_observation_notes.py`; covered by `scripts/ci/test_hosted_observations.py`, `scripts/ci/test_evidence_reuse.py` (`test_an_existing_version_two_note_is_carried_not_overwritten` `:2746`, `test_a_same_head_retry_replaces_its_cell_and_preserves_prior_cells`), `scripts/ci/test_cross_check.py`, `scripts/ci/test_affected_scope.py`; ci-push cases at `scripts/ci-push/tests/orchestration.rs:1376-1377`.
- **Must survive:** local-first durability (becomes the pending-upload bundle, rule 11); union rather than overwrite; `0`/`3`/`4` exit mapping; predecessor fixed before a leg.
- **Replacement:** `publish-receipt`, `retry-predecessor`; deleted in Phase 8.

### 16. `scripts/ci/hosted_observations.py` (module being ported)

- **CLI (`main` `:918-950`):**
  - `emit --plan --cell --stage --completion --gate-outcome --run-id --attempt --workflow [--host-os] [--host-kernel] --out`: `0` written, `1` refused (`EXIT_REFUSED`, reason on stderr, nothing written).
  - `publish [--directory] [--repository] [--run-id] [--recent] [--expect-run-id] [--remote] [--no-push]`: `0` all valid observations on the remote (or recorded locally under `--no-push`, or nothing to publish); `3` (`EXIT_REJECTED`) an observation rejected or not recorded locally, or under `--recent` one run's artifacts not collected; `4` (`EXIT_LOCAL_ONLY`) recorded locally but the remote refused, message `hosted observations are local to this runner; remote reuse unavailable`; `5` (`EXIT_NO_ARTIFACTS`) artifacts could not be listed; **`4` outranks `3`** (docstring `:55-62`, constants `:111-116`).
- **Library entry points used by callers:** `gh_probe` (`:774`; used by `local_evidence.py verify --artifact-repo` and `affected_scope.py --artifact-repo`), `gh_fetch` (`:609`), `junit_artifact`/`completion_artifact`/`observation_artifact` (`:132-142`), `build_observation` (`:265`), `load_envelopes` (`:483`), `_envelope_problem` (`:517`), `collect_run` (`:659`), `RECOVERY_RUNS = 5`, `MEMBER_LIMIT`, `ENVELOPE_LIMIT`, `PAGE_SIZE`, `MAX_PAGES`.
- **Owning tests:** `scripts/ci/test_hosted_observations.py` (44; `test_emit_publish_verify_round_trip_credits_the_pass` `:633`, `test_a_cancelled_run_publishes_only_what_was_uploaded` `:680`, `test_an_invalid_observation_is_rejected_and_the_rest_are_published` `:714`); `tools/test-toolkit/tests/ci_workflow_contracts.rs::the_observation_artifact_prefix_is_the_one_the_publisher_collects` (`:10092`).
- **Must survive (rules 14, 25):** artifact names; envelope validation; member/size/page bounds; `emit` never changes a cell's verdict; publish exit contract and `4`-over-`3` precedence.
- **Replacement:** `emit` → `hosted emit`; `publish --run-id` → `hosted ingest` (protected `evidence-ingest.yml`); `publish --recent` → `hosted ingest` recovery with explicit run-ID pagination; `gh_probe` → Rust-owned report availability inside `verify`; deleted in Phase 8.

### 17. `scripts/ci/reuse_validation.py` (module being ported)

- **CLI (`main` `:612-657`, one positional `mode`):**
  - `check --wait-minutes N`: `check_validation` (`:131`) with `pending_waiter` (`:64-75`, sleeps at most 60 s per poll); writes `reuse=true|false` and `run_id=` to `GITHUB_OUTPUT` and a summary section with the original run link; reads `GITHUB_EVENT_PATH`, `GITHUB_SHA`, `GITHUB_EVENT_NAME`, `GITHUB_REF`, `GITHUB_REPOSITORY`.
  - `record`: `record_receipt` (`:48`) writes `ci-validation.txt` and `receipt=ci-validation-v1-<tree>-<base>-<head>` (`receipt_name` `:35`) to `GITHUB_OUTPUT`.
  - `nightly-anchors`: `resolve_anchors` (`:325`) → compact JSON on stdout, human summary on stderr and in the step summary.
  - `certify --plan --out --gate-result`: `certify` (`:568`) / `certification_document` (`:445`) writes per-environment certification files and prints a JSON list of `{environment, name}` on stdout.
  - Exit codes: no explicit mapping; normal completion `0`, argparse `2`, uncaught exceptions (including a missing environment variable) `1`.
- **Coupling:** `AUDIT_JOB = (^|/ )(?:coverage-audit|Check required results)$` (`:167`) reads job names from `_area-ci.yml` (`_area-ci.yml:13`, `:185-188`).
- **Owning tests:** `scripts/ci/test_reuse_validation.py` (52; `test_matching_merge_reuses_successful_pr_run` `:58`, `test_an_unfinished_pr_run_is_awaited_and_then_reused` `:103`, `test_a_certified_dual_environment_nightly_anchors_both_environments` `:383`, `test_an_unfinished_run_past_the_wait_budget_runs_ci`); contract tests in entry 22.
- **Must survive (rule 12):** whole-run validation artifacts (`ci-validation-v1-*`), the 90-minute bounded reuse wait, completed-successful-run-of-this-repository's-`ci.yml` requirement (`ci_workflow_contracts.rs:6806-6839`), certification document shape (`schema.CERTIFICATION_*`).
- **Replacement:** `check` → `reuse check`; `record` → `reuse record`; `nightly-anchors` → `anchors read`; `certify` → `anchors certify`; deleted in Phase 8.

### 18. `scripts/ci/evidence_index.py` (module being ported)

- **What runs:** `evidence_root` (`:28`; `BISCUIT_CI_EVIDENCE_DIR` or `~/.rusty-biscuit/ci-evidence`), `collect` (`:100`; joins `<head>/<environment>/manifest.jsonl` with Git commit info, tolerating unknown commits and torn manifest lines), `render` (`:150`), `main` (`:182-197`, `--limit`, `--json`, `--repo`).
- **Evidence role:** local inspection of retained, including unpublished, runs.
- **Exit behavior:** always `0` (argparse `2`); `--json` prints `{"root": …, "runs": [...]}`.
- **Owning tests:** `scripts/ci/test_evidence_index.py` (10; `test_a_failed_cell_outranks_a_missing_report` `:89`, `test_an_unknown_commit_and_a_torn_manifest_line_are_still_listed` `:107`). Runs only from the `just ci-local` self-test list (`just/ci-local.just:592`); it is not in `SUITE_REGISTRY` or `scripts/Cargo.toml` companion suites.
- **Must survive (rule 12):** local inspection of unpublished runs and unavailable Git commits.
- **Replacement:** `inspect` (local retained/pending/unavailable-commit data); deleted in Phase 8.

### 19. `scripts/ci/schema.py` (contracts; partially retained)

- **Entry points used by callers:** `canonical` (`:1209`), `loads_strict` (`:2647`), `validate_resolved_plan` (`:1643`), `validate_receipt` (`:2670`), `validate_anchor_input` (`:2120`), `validate_certification` (`:2194`), `ENVIRONMENTS` (`:208`), `COMPLETIONS` (`:275`), `SCOPE_REJECTIONS` (`:321`), `RECEIPT_SCHEMA_VERSION = 2` (`:122`), `COLLECTION_SCHEMA_VERSION = 3` (`:129`), `COLLECTION_SIZE_LIMIT` (`:133`), `CERTIFICATION_SCHEMA_VERSION = 1` (`:142`), `SCOPE_RECEIPT_SCHEMA_VERSION = 1` (`:185`), `LEGACY_RECEIPT_SCHEMA_VERSION = 1` (`:190`), `OBSERVATION_PRODUCER_KINDS = ("hook","rig","hosted","seed")` (`:927`), `OBSERVATION_REPORT_STORES = ("host-dir","artifact")` (`:979`), and the `*_FIELDS` tables.
- **Mirrors:** `.github/ci/schemas/contract.json` (dumped from this module; `test_schema.py` fails on drift) and `schemas/ci-evidence.yaml`.
- **Owning tests:** `scripts/ci/test_schema.py` (203; `test_shipped_contract_matches_this_module`, `test_shipped_contract_is_byte_stable`).
- **Must survive:** plan/scope-receipt contracts (planner still uses them); "Update accepted-evidence fixtures without bumping unrelated formats" (Wave 8).
- **Replacement:** plan and scope-receipt parts **retained in Python**; receipt/collection/observation/certification parts move to Rust contracts; mirrors updated in Phase 8.

### 20. `scripts/ci/release_path.py` (release authorization caller)

- **What runs:** subcommands `select prepare|publish`, `inventory`, `publish`, `release-pr`, `update`, `calculation-report`, `diagnose` (`:1459-1500`). `select_publication` (`:609-658`) accepts only a merged, `release`-labeled, `release-plz-*`-branch PR into `main` authored by the release App bot. It reads **no CI evidence** today; publication is proposal-based.
- **Exit behavior:** `0` success or skip; `1` `ReleasePathError` (annotated `::error`), unexpected bumped packages (`:1431`); `2` a non-40-hex `--merge-sha/--head-sha/--base-sha` (`:1513-1516`) or `diagnose` outside a Git checkout (`:1444`).
- **Owning tests:** `tools/test-toolkit/tests/ci_workflow_contracts.rs` (`release_path_selects_only_trusted_events` `:2577`, `release_path_publishes_only_the_reviewed_final_commit` `:2591`, `release_triggers_are_ci_completion_a_closed_pull_request_and_dispatch` `:2007`, driven by `run_release_path_cases` `:2492`).
- **Must survive (rule 26):** `select_publication` as read-only historical verification (`legacy-proposal`); inventory/publish idempotence; dry-run calculation.
- **Replacement:** publication trigger → `release authorize` / `release reconcile` in the post-merge release job; `select_publication` **retained** as historical verification only.

### 21. `scripts/ci/distribution.py` and `.github/workflows/distribute-binaries.yml`

- **What runs:** imports `release_path.select_publication` (`:74`); `ProposalProof` (`:743`) is a required member of `ReleaseFacts.proposal` (`:752-763`); `gather_facts` calls `forge.proposal(tag_commit)` (`:1042-1066`); `GitHubForge.proposal` re-runs `select_publication` (`:1156-1178`); `publish_release_assets` re-checks the proof before upload (`:2357`, `:2394`); `TARGETS` (`:83`, four Unix targets), `ROSTER` (`:92`), `check_rollout` (`:2069`). Called by `distribute-binaries.yml` (`preflight` `:157`, `build-matrix` `:177`, `stage`/`validate-plan` `:264-267`, `provenance`/`bundle` `:451-453`).
- **Exit behavior (`main` `:2758-2779`):** `0` success; `1` `AssetConflict` (`status: refused`); `2` `DistributionError` (`status: invalid`); `3` `PendingSetup` (`status: pending-setup`); the result is always JSON on stdout (and `--output`); `distribute-binaries.yml:165-170` maps the status.
- **Owning tests:** `scripts/ci/test_distribution.py` (`test_the_merged_app_proposal_ending_at_the_tag_is_the_proof` `:612`, `test_no_proposal_or_another_head_is_no_proof` `:616`, `test_a_proposal_from_another_author_is_refused`); `ci_workflow_contracts.rs::distribution_workflow_calls_only_declared_script_entry_points` (`:10781`); `distribution` companion suite.
- **Must survive (rule 26):** `check_rollout`, current/tagged policy checks, immutable assets, upload-time revalidation for every package except the client's GitHub-assets-only route.
- **Replacement:** `ProposalProof` → tagged `publication_proof` (`r2-authorization`, `legacy-proposal`, `client-bootstrap`); the read-only proof check consumes `release distribution-proof`; per-package target lists.

### 22. `.github/workflows/ci.yml`

- **Jobs and steps that touch evidence:**
  - `validation` (`:86-109`): `reuse_validation.py check --wait-minutes 90`, `continue-on-error: true`, step timeout 95, job timeout 100; output `reuse` defaults to `false` when the step fails (`:97`).
  - `scope` (`:111`): `git fetch origin '+refs/notes/ci-local/*:refs/notes/ci-local/*'`, `continue-on-error` (`:166-168`). Nightly: `reuse_validation.py nightly-anchors > nightly-anchors.json` (`:216`); `hosted_observations.py publish --repository … --recent --no-push` into local notes before planning, with a nonzero exit only warning (`:231-237`); planner `--anchors nightly-anchors.json --artifact-repo` (`:247`). Non-nightly with a base: `local_evidence.py scope-verify … --plan-out --scope-out --reason-out` (`:300-310`), exit `3` → "CI fallback (<reason>)". Except on `workflow_dispatch`: `local_evidence.py verify --cells --plan … --base … --head … --artifact-repo … --rejections …` (`:341-346`); a nonzero exit or non-array output → warning, plan unmodified, nothing reused (`:347-385`); else `affected_scope.py --apply-to … --accepted-cells … --evidence-rejections …` (`:366-370`). The summary lists consulted environments by `git for-each-ref refs/notes/ci-local/` (`:468`). PR only: `reuse_validation.py record` (`:540`) and artifact upload of `ci-validation.txt` (7-day retention).
  - `certify-nightly` (`:1262-1313`): schedule only, after `ci-gate` success; `reuse_validation.py certify --plan … --out certifications --gate-result …`; uploads the certification (90-day retention).
  - `publish-observations` (`:1347-1400`): schedule only, `contents: write`; `hosted_observations.py publish --repository … --run-id $GITHUB_RUN_ID`, then `--recent` under `always()`. Comment at `:1342-1345` marks as unverified whether rulesets let `GITHUB_TOKEN` push `refs/notes/*`.
  - `ci-gate` (`:1187`): policy-free fold; reads no evidence.
- **Owning tests:** `tools/test-toolkit/tests/ci_workflow_contracts.rs` (`post_merge_reuse_preserves_the_gate_and_normal_ci_fallback` `:4167`, `every_top_level_job_is_either_folded_by_ci_gate_or_the_advisory_report` `:4146`, `scope_job_emits_an_actionable_summary` `:790`, `the_nightly_plans_from_per_environment_anchors_and_never_a_single_base` `:9708`, `the_nightly_certification_is_schedule_only_gated_on_the_final_gate_and_read_only` `:9765`, `the_observation_publisher_is_a_trusted_schedule_only_job_outside_the_gate` `:9976`, `earlier_nightlies_unpublished_observations_are_recovered_without_a_new_credential` `:10025`); `scripts/ci/test_evidence_reuse.py`; `scripts/ci/test_reuse_validation.py`.
- **Must survive:** evidence processing adds work and never removes it; scope-receipt fast path (exit `3` miss → recompute); `ci:all-os`, `--proven-event pull_request`, and the `workflow_dispatch`/`schedule` scope rules; whole-run validation artifact; 90-minute wait; `ci-gate` unchanged and policy-free.
- **Replacement:** `check`/`record` → `reuse check`/`reuse record`; `nightly-anchors`/`certify` → `anchors read`/`anchors certify`; `scope-verify` → `scope-verify` (scope note fetch retained for `refs/notes/ci-local/scope` only); `verify --cells` → `verify` via `evidence_client.py`; the per-environment note fetch and `for-each-ref` summary removed; `publish-observations` and in-scope recovery → `hosted ingest` in `evidence-ingest.yml` plus `promote` in the post-merge queue; nightly becomes recovery plus `release reconcile`.

### 23. `.github/workflows/_area-ci.yml`

- **What runs:** `coverage-audit` (`name: Check required results`, `:184-200`) downloads `{junit-*,status-*,build-status-*,completion-*}` (`:254`) and runs `ci-rollup` (entry 12). The header (`:13`) and `:185` record that `reuse_validation.py::AUDIT_JOB` finds this job by name.
- **Evidence role:** consumer of plan evidence through `ci-rollup`; name coupling for legacy anchor certification.
- **Owning tests:** `ci_workflow_contracts.rs::every_skippable_job_has_a_static_human_readable_identity`; `scripts/ci/test_runner_loss.py` (job-label derivation).
- **Must survive:** audit status/completion requirements and test-count presentation unchanged (Wave 9).
- **Replacement:** integration point for post-merge execution (Wave 9 "Connect postmerge execution"); no direct CLI call today.

### 24. `.github/workflows/_package-ci.yml`

- **What runs:** `check` (`:158`), `test` (`:395`), and `lint` (`:1142`) each write `status.json` and upload `status_artifact` (`:348-356`, `:1050-1058`, `:1505-1513`) and run `completion.py`, uploading `completion_artifact` (`:367-378`, `:1073-1090`, `:1523-1535`). Only `test` records an observation: `hosted_observations.py emit --plan … --cell … --stage target/nextest/ci-reports --completion … --gate-outcome … --run-id … --attempt … --workflow … --out …` (`:1111-1130`), `if: !cancelled() && github.event_name == 'schedule'`, `continue-on-error: true`; upload `observation-<package>-<gate>-<environment>` with 90-day retention (`:1131-1138`). `wsl2` (`:1549`) calls `_wsl-ci.yml`.
- **Exit behavior:** `emit` `1` (refused) never fails the cell (`continue-on-error`).
- **Owning tests:** `ci_workflow_contracts.rs::every_hosted_producer_records_and_uploads_its_cell_on_the_nightly_only` (`:9878`), `the_observation_recorder_changes_nothing_a_pull_request_can_reach` (`:9941`); `scripts/ci/test_completion.py`.
- **Must survive (rules 14, 27):** emission never changes a verdict; no write secrets in PR jobs; existing artifact names; lint/check status and completion artifacts as proof.
- **Replacement:** `hosted emit` on success and complete failure for every event (not schedule-only), plus rule 27 command observations for lint/check status/completion.

### 25. `.github/workflows/_wsl-ci.yml`

- **What runs:** `wsl` job (`:87`) writes `status.json` (`:875`); `hosted_observations.py emit … --stage wsl-junit --completion wsl-completion/completion.json --host-os Linux --host-kernel "WSL2 Ubuntu guest on a hosted $RUNNER_OS runner"` on the Windows host (`:927-947`), schedule only, `continue-on-error`; upload `observation-<package>-<gate>-wsl2-ubuntu` (`:948-955`).
- **Owning tests:** same contract tests as entry 24; `scripts/ci/test_hosted_observations.py::test_the_wsl2_guest_cell_is_recorded_under_its_own_environment`.
- **Must survive:** guest attribution as `wsl2-ubuntu` while the emitter runs on the Windows host; WSL archive producer selection.
- **Replacement:** `hosted emit` (as entry 24).

### 26. `.github/workflows/release-plz.yml`

- **What runs:** `release-plz-pr` (`:53`; `release_path.py select prepare` `:91`, `release-pr` `:131`) after a successful `ci` push run on `main`; `release-plz-release` (`:148`; `select publish` `:185`, `inventory` `:197`, `publish` `:245`) on a closed release PR; `release-dry-run` (`:275`; `diagnose`, `update`, `calculation-report`) on `workflow_dispatch`. No CI evidence is read.
- **Owning tests:** `ci_workflow_contracts.rs` (`release_automation_follows_successful_ci` `:1459`, `release_jobs_queue_on_fixed_groups_without_canceling` `:1876`, `the_release_dry_run_holds_no_credential` `:1981`).
- **Must survive:** the read-only dry run.
- **Replacement:** remove `release-plz-pr` and the merged-release-PR publication job; publication moves to the single release job that calls `release authorize`/`release reconcile` (Wave 9).

### 27. `.github/workflows/evidence-store-demo.yml` and `tools/evidence-store/`

- **What runs:** `workflow_dispatch` only (`:20-28`); downloads `observation-*`/`completion-*` artifacts of a nightly run, runs `tools/evidence-store/cli/hosted-collection.ts` (`:141`) and `cli/ingest.ts ingest` (`:175`) with an OIDC token for audience `rusty-biscuit-evidence-store` (`:150`). Root `just evidence-store` forwards to `tools/evidence-store/justfile` (local only). `tools/evidence-store/cli/capture-parity.ts:44-46` imports `observation_notes`, `hosted_observations`, and `local_evidence`.
- **Evidence role:** experimental Worker/D1 ingest; no production reader or writer depends on it.
- **Owning tests:** `tools/evidence-store/tests/` (vitest; e.g. `tests/node/contracts-parity.test.ts`, `tests/node/dispatch-demo.test.ts`).
- **Replacement:** none; removed in Phase 9 (plan `:277`). Its `capture-parity.ts` imports constrain the Phase 8 deletion order of the Python modules.

### 28. Planned files that do not exist yet

- `.github/workflows/evidence-ingest.yml` (Wave 9, `workflow_run` on Continuous integration completion) — absent.
- The post-merge queue entry/reusable workflow and the protected recovery/PR-close maintenance workflow (Wave 9) — absent; no `post-merge`/`merge-triggered` workflow exists under `.github/workflows/`.
- `scripts/ci/evidence_client.py` — absent (entry 10).
- `just release-ready` — absent (entry 7).

## Summary

| Path | Role today | Replacement | Owning tests |
| --- | --- | --- | --- |
| `.githooks/pre-push`, `pre-push-dispatcher` | launcher (`cargo run --bin ci-push`) | unchanged; library in-process | `integration/dispatcher.rs`, `integration/launcher.rs`, `just test-githooks` |
| `scripts/ci-push.rs` | exit precedence | unchanged | `ci-push/tests/run.rs`, `tests/process.rs` |
| `scripts/ci-push/review.rs` | verify, scope-record, constraints | library `verify`, `scope-record`; `--apply-to` Python; constraints Rust | `tests/orchestration.rs`, `tests/parity.rs`, `tests/constraints.rs`, `integration/push.rs` |
| `scripts/ci-push/evidence.rs` | record, publish, scope publish, retention | library `record-cells`, `publish-receipt`; scope ref retained | `tests/orchestration.rs:1200-1378`, `integration/parity.rs` |
| `scripts/ci-push/host.rs` (+ `git.rs`) | scope note transport, env attribution | retained | `tests/git.rs`, `tests/python.rs` |
| `just/ci-local.just` | plan preview verify, `ci-evidence`, staging | CLI `verify`, `inspect`; `--apply-to` Python | `test_ci_local.py`, `test_evidence_index.py` |
| root `justfile` | `pre-push`, `cross-check`, `ci-seed`, `evidence-store` | launchers; new `release-ready` → `release ready`; `evidence-store` removed | via callees |
| `scripts/cross-check.sh` | rig publish, retry predecessor | CLI `publish-receipt`, `retry-predecessor` (0/3/4 kept) | `test_cross_check.py` |
| `scripts/ci/seed.py` | verify, note fetch, rig orchestration | CLI `verify`; fetch removed; pin/lock/state Python | `test_seed.py` |
| `scripts/ci/evidence_client.py` | absent | new thin launcher | none yet |
| `scripts/ci/affected_scope.py` | inherited-cell reuse check, `gh_probe`, overlay, bans | client `verify`/`anchors read` via shim; `--apply-to`, constraints Python | `test_affected_scope.py`, `test_resolved_plan.py`, `test_evidence_reuse.py`, `test_constraints.py` |
| `scripts/ci-rollup.rs` | audit locator rendering | render client locator | `ci-rollup-tests.rs` |
| `scripts/ci-plan-render.rs` | plan-view locator rendering | render client locator | `ci-plan-tests.rs` |
| `scripts/ci/local_evidence.py` | ported module | `record-cells`, `scope-record`, `scope-verify`, `verify`, `import-notes`; deleted | `test_local_evidence.py`, `test_evidence_reuse.py` |
| `scripts/ci/observation_notes.py` | ported module | `publish-receipt`, `retry-predecessor`; deleted | `test_hosted_observations.py`, `test_evidence_reuse.py`, `test_cross_check.py` |
| `scripts/ci/hosted_observations.py` | ported module | `hosted emit`, `hosted ingest`; deleted | `test_hosted_observations.py` |
| `scripts/ci/reuse_validation.py` | ported module | `reuse check`, `reuse record`, `anchors read`, `anchors certify`; deleted | `test_reuse_validation.py` |
| `scripts/ci/evidence_index.py` | ported module | `inspect`; deleted | `test_evidence_index.py` (local-only) |
| `scripts/ci/schema.py` (+ mirrors) | contracts | plan/scope parts retained; evidence parts to Rust | `test_schema.py` |
| `scripts/ci/release_path.py` | proposal-based publication | `release authorize`/`release reconcile`; `select_publication` kept as historical | `ci_workflow_contracts.rs` release cases |
| `scripts/ci/distribution.py` | `ProposalProof` provenance | tagged `publication_proof` + `release distribution-proof` | `test_distribution.py` |
| `.github/workflows/ci.yml` | reuse, scope, verify, anchors, certify, publish | `reuse *`, `scope-verify`, `verify`, `anchors *`, `hosted ingest`, `promote`, `release reconcile` | `ci_workflow_contracts.rs`, `test_evidence_reuse.py`, `test_reuse_validation.py` |
| `.github/workflows/_area-ci.yml` | audit (rollup), `AUDIT_JOB` coupling | post-merge integration | `ci_workflow_contracts.rs`, `test_runner_loss.py` |
| `.github/workflows/_package-ci.yml` | schedule-only `emit`; status/completion | `hosted emit` incl. command observations | `ci_workflow_contracts.rs:9878,9941`, `test_completion.py` |
| `.github/workflows/_wsl-ci.yml` | schedule-only `emit` for guest | `hosted emit` | same as above |
| `.github/workflows/release-plz.yml` | proposal and publish jobs | remove both; keep dry run | `ci_workflow_contracts.rs` release cases |
| `evidence-store-demo.yml`, `tools/evidence-store/` | experimental, dispatch only | removed (Phase 9) | `tools/evidence-store/tests/` |

## Open observations

1. `scripts/ci/evidence_client.py`, `.github/workflows/evidence-ingest.yml`, any post-merge queue/recovery workflow, and a `just release-ready` recipe do not exist yet.
2. The plan's `blocking_inherited_cells` does not exist; the function is `affected_scope.py::inherited_blockers` (`:4083`), which calls `local_evidence.blocking_evidence`. `main`'s `gh_probe` import is at `:6078-6080`.
3. `just ci-seed` is defined in the root `justfile` (`:197`), not in `just/ci-local.just` as the Wave 8 ownership line implies.
4. `scripts/ci-plan-render.rs:201-224` also renders evidence `ref` locators (in the hook's and `just ci-local --plan`'s plan view, with fixtures in `scripts/ci-plan-tests.rs`). The plan names only `scripts/ci-rollup.rs`.
5. `scripts/ci/test_evidence_index.py` is in neither `SUITE_REGISTRY` nor `scripts/Cargo.toml` `companion-suites`. It runs only from the `just ci-local` self-test list (`just/ci-local.just:592`), so CI never runs the `ci-evidence`/`inspect` tests that Phase 8 points at it.
6. `observation_notes.py` has no dedicated test suite. Its coverage is spread across `test_hosted_observations.py`, `test_evidence_reuse.py`, `test_cross_check.py`, and `test_affected_scope.py`.
7. Undocumented or implicit exit codes: `reuse_validation.py` has no exit contract (exceptions give `1`, and the `validation` job degrades to `reuse=false` through `continue-on-error`). `local_evidence.py verify --cells` without `--plan` exits `1` through `SystemExit(str)`. `ci-local --plan` swallows verify failures (stderr goes to `/dev/null`). `seed.py` has no `KeyboardInterrupt` handling. `seed.py`'s own `EXIT_LOCKED = 75` has the same value as `cross-check.sh`'s rig-busy `75`.
8. `local_evidence.py` subcommands `record` (v1), `cross-check`, and `verify --scope` (v1) have no production caller. Only tests use them, and `record_cross_check` is reached in-process from `observation_notes.py`. They matter only as legacy readers for `import-notes`.
9. The `scope` job runs `hosted_observations.py publish --recent --no-push` before planning (`ci.yml:231`), so nightly recovery is coupled to planning. Its "validation environments" summary depends on `git for-each-ref refs/notes/ci-local/` (`ci.yml:468`), which loses its input once per-environment fetches are removed.
10. `ci.yml:1342-1345` records that it is unverified whether `GITHUB_TOKEN` may push `refs/notes/*`, so today's hosted note publication may never reach the remote.
11. In `ci-push`, any `record-cells` failure is collapsed into `RecordFailed`, and only `publish-receipt` status `4` is distinguished. No validation-publication outcome changes the hook's exit code. An interrupted `scope-record` is the one evidence step that blocks.
12. `release_path.py` and `distribution.py` read no CI evidence today. Release publication rests only on proposal identity.
13. `tools/evidence-store/cli/capture-parity.ts:44-46` imports `observation_notes`, `hosted_observations`, and `local_evidence`. This is a non-production consumer that must be retired, or switched to frozen outputs, before Phase 8 deletes those modules.
14. `tools/test-toolkit/src/evidence.rs:40` declares itself mirrored by `local_evidence.py` (backend proofs). This is a cross-language mirror the port must keep in step.
15. `reuse_validation.py::AUDIT_JOB` (`:167`) finds audits by job display name in `_area-ci.yml`. That hidden coupling must hold through the post-merge workflow changes.
16. `kind: notes` is not in the `schemas/kind.yaml` enum (`schema`, `schema-trigger`, `yaml-schema`, `sequence`, `task`, `index`, `canonical-documentation`), and neither is `plan.md`'s `kind: plan`. `notes` follows the precedent of `schematic/features/_completed/2026-10-18-schematic-fidelity-polish/contracts.md`.
