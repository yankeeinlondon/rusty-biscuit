---
spec: 2026-11-17-too-much-work/spec.md
review: 2026-11-17-too-much-work/review-1.md
implementation_1: "2026-11-26T20:13:47-08:00"
implementation_2: "2026-11-27T03:00:23-08:00"
implementation_3: "2026-11-27T05:43:41-08:00"
implementation_4: "2026-11-27T06:48:49-08:00"
---

# Review-Fix Log

## Implementation of Review Findings #1

> **started at:** 2026-11-26T20:13:47-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the review's `implemented` flag was already `false`; it stays `false` until the cycle completes
- the review lists no `human_in_the_loop` items, so no finding is blocked on a ruling
- host load at start: load averages 15.37 / 10.07 / 8.75

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | CDPATH can defeat protection of active build directories | fixed | every child below fixed or clean; 16 of 16 sweep cases pass (Bash 5.3 and macOS `/bin/bash` 3.2.57); shellcheck clean |
| R1-F1.1 | Relative requested root under `CDPATH=.:/tmp` is preserved | fixed | `orphan_cdpath_relative_root` exited 1 before the fix (root and artifact deleted), passes after |
| R1-F1.2 | Relative `CARGO_TARGET_DIR` under `CDPATH` is preserved | fixed | `orphan_cdpath_relative_target` (relative target fixture) failed before, passes after |
| R1-F1.3 | Candidate resolution with relative orphan scan `.` (control) | clean | the `.` scan loop in `orphan_cdpath_relative_target` preserves the target and removes the orphan before and after |
| R1-F1.4 | Absolute paths comparison and deletion (control) | clean | absolute scan loop with `CDPATH` set and `other_passes_preserve_artifacts` without it pass before and after |
| R1-F1.5 | (new) Bare relative orphan scan (`scan`) sends candidate resolution through `CDPATH` | fixed | the `scan` loop deleted an absolute protected target before the fix and preserves it after; `sweep.sh` candidate capture now uses `CDPATH='' cd --` |
| R1-F1.6 | (new) `scripts/linux-cargo-sweep.sh` captures its own and the repository directory with `cd` | fixed | both captures use `CDPATH='' cd --`; `bash -n` and shellcheck clean; subshell check prints a one-line path with `CDPATH=.:/x` |
| R1-F1.7 | (sibling) other path-capturing scripts | clean | `sweep-tests.sh` already uses `CDPATH= cd --`; `scripts/ci/ci-planner.sh` unsets `CDPATH`; `ensure-repo-cli-tests.sh:44` captures stderr only; remaining scripts authorize no deletion |
| R1-F2 | Active evidence readers reject the new maintenance contract | fixed | every child below fixed or clean; the reviewer's shipped-CLI reproduction exits 0 for all six plans on the final tree |
| R1-F2.1 | Reporting reader accepts Ubuntu/macOS native, profile-free, companion-only L1 | fixed | final tree: `pr13 select=0 inputs=0` (3 cells: `repo-deps` ubuntu lint, ubuntu L1, macOS L1); `plan_generations` test |
| R1-F2.2 | Reporting reader accepts WSL2 native Bash maintenance requirement | fixed | final tree: `push13 select=0 inputs=0`; ci-planner reader test reads WSL2 as native |
| R1-F2.3 | Reporting reader accepts mixed reader/maintenance plan | fixed | final tree: `mixed13 select=0 inputs=0`; mixed Cargo row keeps `NativeOrArchive` and its profile |
| R1-F2.4 | Reporting reader accepts `cargo_gap` | fixed | final tree: `lib13 select=0 inputs=0` with `cargo_gap` present; nine malformed shapes and a cell/row mismatch refused |
| R1-F2.5 | Plain generation (v12) preserved (control) | clean | final tree: `pr12` and `push12` select 0, inputs 0 |
| R1-F2.6 | Companion-only syntax lint (control) | clean | still native with no `cargo_gap`; existing tests pass |
| R1-F2.7 | Ordinary/mixed Cargo requirement (control) | clean | Cargo rows still require a profile and a build-gate mode |
| R1-F2.8 | Shared structural validator and Python mirror (control) | clean | the reporting reader now takes its mode rule from the shared `plan_contract::reporting_mode`; no Python mirror change needed |
| R1-F2.9 | Hosted Bash-only producer emits an attempt proof the verifier validates | fixed | toolchain-free proof; Ubuntu and WSL2 accepted under version 13; refusals for WSL2 off, wrong OS, dirty checkout, narrowing filter, no proof, no sweep, changed cases, missing listing, toolchain-free proof on a Cargo cell |
| R1-F2.10 | Mixed producer and syntax release-readiness contracts (control) | clean | mixed cells still record a Rust-bearing proof; syntax release tests pass unchanged |
| R1-F2.11 | Planner-output-to-reader test for both generations | fixed | `plan_generations.rs` and `ci-planner/lib/tests/l1/maintenance.rs` cover PR, push/WSL2, mixed reader, `cargo_gap`, syntax, and Cargo controls |
| R1-F2.12 | Emit/publish/qualify test under version 13 | fixed | hosted emit → publish → qualify tests for Ubuntu and WSL2; hook-side e2e `inbox::maintenance::a_hook_recorded_{companion_only,mixed}_…` |
| R1-F2.S1 | (new) `hosted emit` required Rust flags with `--capture-staging` | fixed | the four Rust facts go together or not at all; CLI tests for a partial set (exit 2) and a Bash-only capture |
| R1-F2.S2 | (new) local hook `project_hook` broke on maintenance cells | fixed | copies case results and listing; new test |
| R1-F2.S3 | (new) `capture begin` on WSL2 for companion-only cells | fixed | binds natively; test |
| R1-F2.S4 | (new) inbox `public_proof` with optional fields | fixed | tests pass |
| R1-F2.S5 | (new) inbox refused maintenance case files in hook submissions | fixed | 5 `inbox::maintenance` tests failed before and pass after; 15 refusal shapes; qualification on ubuntu only |
| R1-F2.S6 | (sibling) ci-rollup, ci-push documents, Python schema, promotion, anchors, release, retention | clean | read only keys or open shapes, or reach proofs only through the verifier |
| R1-F2.S7 | (new) hook receipt dropped a mixed cell's JUnit citation | fixed | optional receipt `cargo_reports` in Rust, Python, and TypeScript; ordinary receipts byte-identical; e2e mixed test |
| R1-F2.S8 | (new) ci-push recorded through Python, which had no maintenance support | fixed | ci-push records in-process with `staged::record_cells`; parity byte-identical on macOS and, after the kernel fix, on Windows; companion-only orchestration tests |
| R1-F2.S9 | (new) Rust recorder's Windows `host.kernel` differed from Python, so `seeded_evidence_is_what_a_hook_push_records` failed on Windows | fixed | `host_description` reads the Windows build and maps it as Python does for clients; `just cross-check repo-deps --os windows` 1161 passed (attempt 1) |
| R1-F2.S10 | (sibling) ci-push `build_facts` requires rustc and nextest facts | clean | refuses rather than fabricates; every supported developer host has a toolchain |
| R1-F3 | Invalid maintenance ownership claims still produce runnable plans | fixed | every child below fixed or clean; ci-planner `just test` 810 passed |
| R1-F3.1 | Valid single claim gives a runnable focused plan (control) | clean | `a_registration_claimed_once_by_its_owner_plans_every_mode`; real repository sweep plan has 3 cells |
| R1-F3.2 | Unclaimed suite refuses before plan emission | fixed | returned `Ok` with a broad plan before; refused naming `repo-deps` after |
| R1-F3.3 | Wrong-owner claim refuses | fixed | red before, refused after, naming both packages |
| R1-F3.4 | Multiple-owner claim refuses | fixed | red before, refused after, naming each claimant |
| R1-F3.5 | Registry audit reused | fixed | planning calls the existing `validate_suite_registry` through `ownership_problems`; no second rule |
| R1-F3.6 | Compiled registration validation (control) | clean | `a_defective_registration_is_named_before_any_plan_runs` passes |
| R1-F3.7 | Unknown claimed suite errors (control) | clean | still an error in `policy/package.rs` |
| R1-F3.8 | Deleted/renamed bound input refusal (control) | clean | `a_removed_or_renamed_script_with_a_surviving_registration_is_refused_by_path` passes |
| R1-F3.9 | (new) ordinary companion-suite ownership never validated during planning | fixed | three refusal shapes fail with enforcement disabled and pass with it; real-manifest registry test; two real unclaimed suites (`test_evidence_cutover.py`, `test_permission_scope.py`) now claimed |
| R1-F3.10 | (sibling) CLI, release, full, anchors, published-selection reuse, Python | clean | one `calculate_scope` call site; CLI wiring test; reuse keyed on planner digest and head tree; Python reads attachments only |

### Progress

- starting the work on 'R1-F1 CDPATH can defeat protection of active build directories' at 20:14:30
        - defect class: capturing a path from `cd` also captures `cd`'s informational output, so a path identity used to authorize deletion is not the real filesystem path
        - all three `cd` path captures in `scripts/sweep.sh` now use `CDPATH='' cd --`, so `CDPATH` cannot add a second line to a protected or candidate path (`''` keeps shellcheck SC1007 clean)
        - sibling found (R1-F1.5): a bare relative `SWEEP_ORPHAN_DIRS` entry (`scan`) sent candidate resolution through `CDPATH` and deleted an absolute protected `CARGO_TARGET_DIR`; the review's `.` control could not show it
        - sibling found (R1-F1.6): `scripts/linux-cargo-sweep.sh:19-20` had the same capture defect (fails closed for `run`, but `install` would write a two-line path into the unit file); the orchestrator applied the same `CDPATH='' cd --` fix; `bash -n` and shellcheck clean apart from the existing SC1091 info
        - siblings already safe: `scripts/sweep-tests.sh` (`CDPATH= cd --`), `scripts/ci/ci-planner.sh` (`unset CDPATH`), `scripts/ensure-repo-cli-tests.sh:44` (captures stderr only); other scripts capture only their own directory and authorize no deletion
        - added `orphan_cdpath_relative_root` and `orphan_cdpath_relative_target` (the latter loops over `scan`, `.`, and absolute scan locations) to `scripts/sweep-tests.sh`; both exited 1 on the unfixed script (protected root/target deleted) and pass after the fix under Bash 5.3 and macOS `/bin/bash` 3.2.57
        - registered both cases in `ci-planner/lib/src/maintenance/sweep.rs`; the L1 maintenance test's expected case list and count changed from 14 to 16
        - full sweep suite: 16 of 16 cases pass, 8.8 s total, slowest case 1.90 s (`configuration_overrides`)
        - `cd ci-planner && just test maintenance`: 28 passed, none at or above 5 s
- work completed for 'R1-F1 CDPATH can defeat protection of active build directories' at 20:23:10
- starting the work on 'R1-F2 Active evidence readers reject the new maintenance contract' at 20:24:30
        - defect class: producers and consumers disagree about the same maintenance plan and execution-proof contract
        - the version-13 reporting reader (`qualification/plan/reporting.rs`) now accepts companion-only L1 rows (native, no profile) and `cargo_gap`, taking its mode rule from the shared `plan_contract::reporting_mode` instead of a second copy; Cargo rows still require a profile and a build-gate mode, and nine malformed `cargo_gap` shapes plus a cell/row mismatch are refused
        - the reviewer's shipped-CLI reproduction (`ci-planner select … --plan-generation 12|13` then `evidence-client inputs --plan …`) now exits 0 for the PR, push/WSL2, mixed reader, `scripts/lib.rs` `cargo_gap`, and both version-12 plans
        - `attempt_proof` v1 amended without a version bump: `platform.target`, `tools.rust`, and `build` are optional together; a toolchain-free proof must be native, names no nextest, and is accepted only for companion-only cells; any Cargo-bearing cell refuses it (`execution-build`), so a native WSL2 Cargo run still never satisfies `wsl2-ubuntu`
                - alternatives: bump `attempt_proof` to 2 (changes activation's required versions and the pin rollout), or fill the fields with placeholder values (rejected as false evidence)
                - no bump because adding optional fields needs none under the schema-version rules, and activation already requires a client that reads plan 13, which includes this reader
        - the hosted Bash-only producer (`captured_test_proof`) now emits a toolchain-free proof that cites the staged case listing; the verifier binds platform (WSL2 included), checkout cleanliness, planned filter (new `execution-filter` check), exact companions, case set, and retained case/completion files
        - sibling S1 fixed: `hosted emit` required `--rust`, `--target`, `--profile`, and `--linker` whenever `--capture-staging` was given, so clap rejected every Bash-only capture before any observation was written; the four flags now go together or not at all (new CLI assertions)
        - sibling S2 fixed: the local hook's `project_hook` broke on every maintenance-bearing cell; it now copies the case results and listing and skips the nextest listing for companion-only cells
        - sibling S3 fixed: `capture begin` now binds a companion-only cell natively on WSL2
        - sibling S4 fixed: the inbox's `public_proof` handles the now-optional target, Rust, and build fields
        - sibling S5 found open: under R2, the inbox accepts only public JUnit reports, so it refuses hook submissions containing companion-only or mixed maintenance cells (sent to a follow-up agent, below)
        - sibling S6 clean: ci-rollup, ci-push documents, the Python schema mirror, promotion, anchors, release, and retention read only keys or open shapes, or reach proofs only through the verifier
        - sibling S7 caveat: ci-push `build_facts` still requires rustc and nextest facts, so a local push of only Bash-only cells needs a toolchain; every supported developer host has one, and this refuses rather than fabricates
        - tests added: planner-output-to-reader for generations 12 and 13 across the five maintenance scenarios (`plan_generations.rs`, `ci-planner/lib/tests/l1/maintenance.rs`); emit → publish → qualify under version 13 for Ubuntu and WSL2 with negatives (WSL2 off, wrong OS, dirty checkout, narrowing filter, no proof, no sweep, changed cases, listing missing at import, toolchain-free proof on a Cargo cell); maintenance reuse tests moved from `schema_version` 10 to 12
        - a 6.3 s companion test was split into four tests (slowest alone 2.6 s)
        - focused evidence-client run (`just test attempt_proof execution hosted capture qualification inbox lifecycle maintenance plan reporting promotion anchor release coverage_components`): 606 passed, none at or above 5 s; `ci-planner just test maintenance`: 29 passed; repo-deps capture/proof/build_facts: 40 passed; `just lint` clean in evidence-client and ci-planner
        - docs updated: evidence-client `contracts.md`, `hosted.md`, `qualification.md`, `recording.md`, `cli.md`; `docs/cicd/schema-versions.md`; `schemas/ci-evidence.yaml`
        - follow-up agent (S5), started 22:02:30:
                - reproduced first: against the pre-repair validator, companion-only hook submissions failed with "a public JUnit report needs the selected listing for its cell" and mixed ones with "JUnit report: unknown token at 1:1" (5 new `inbox::maintenance` tests failed)
                - S5 fixed (orchestrator decision: admit the files as public members only through the existing strict readers): the inbox admits maintenance case results as an observation report (only the observation's own cell's file, named by its `cell.report`) and the case listing only when the attempt proof cites it, both read strictly (closed fields; fixed-token suite and case names; relative recipes with no `$`, `~`, quoting, or `..`); counts must equal case counts plus JUnit counts; unknown, extra, and unused members are still refused, and the Cargo JUnit rule is unchanged
                - defect-class alignment: Rust `read_case_results` now refuses unknown suite and case fields, as Python `maintenance_result_problems` already did; a new strict Rust `read_case_listing` mirrors Python `maintenance_listing_problems`
                - `capture` now cites the case listing in every maintenance-bearing cell's proof (mixed included); `public_proof` accepts a companion-only proof's relative-path selection listing
                - refusals tested: tampered bytes, an extra case or suite field, a case not in the listing, an extra suite, a duplicate key, trailing content, a JUnit report in place of case results, a missing listing, a nextest listing in place of the case listing, another cell's listing or results, a private recipe, a case listing on a plain JUnit cell, a mixed cell whose `cell.report` is the JUnit file; the accepted submission qualifies through `evaluate_sources` on ubuntu-latest and is not credited to macos-latest
                - siblings clean: ingest (same `payload::validate`), `persist_inbox`/`with_proofs`, `retry.rs`; no Python mirror or JSON schema validates inbox manifests
                - two new open siblings found: S7 (the hook receipt's single `report` field drops a mixed cell's JUnit citation) and S8 (ci-push recorded through the Python `local_evidence.py record-cells`, which has no maintenance support: companion-only-only runs failed with "nothing to publish"; mixed cells were recorded as plain Cargo, which qualification refuses as `maintenance-unproved`)
                - `just test inbox maintenance capture hosted` 221 passed; `just test qualification recording attempt_proof execution lifecycle provenance ingest plan_generations promotion` 182 passed; repo-deps `capture` 32 and `evidence` 6 passed; lint clean; slowest test 0.30 s
        - follow-up agent (S7, S8), started 22:40:00:
                - orchestrator decision for S8: ci-push already links `evidence_client` in-process, so it now records receipts with the Rust `staged::record_cells` (the function the `evidence-client record-cells` CLI uses) instead of spawning Python; porting maintenance support into the Python recorder was rejected because the Python-retirement successor removes that recorder
                - S8 fixed and shown to be a drop-in for ordinary Cargo cells: `parity::seeded_evidence_is_what_a_hook_push_records` passes byte-identical against a Python-seeded note; the "record-cells refused the staged reports" advisory and `Validation::RecordFailed` are kept and now driven by a malformed-manifest test; a companion-only run with a staged listing but no results is recorded `partial` instead of withheld
                - S7 fixed: a receipt cell has a new optional `cargo_reports` (non-empty list of JUnit paths besides `report`), written only for mixed cells; the Rust, Python (`schema.py`, `observation_notes.py`), and TypeScript validators and adapters read it, cite it before `report`, and strip it from the observation cell, so a hook mixed observation matches the hosted shape; recorded as a receipt schema 2 amendment (optional field, no bump) in `docs/cicd/schema-versions.md`; ordinary receipts are byte-identical
                - end-to-end tests added: `inbox::maintenance::a_hook_recorded_{companion_only,mixed}_…` run `record_cells` → `project_hook` → adapt → capture → inbox `validate` → `evaluate_sources`; each passes on ubuntu-latest and is refused on macos-latest; ci-push orchestration tests cover companion-only passing, failing, and missing-result runs
                - clean, by inspection: Windows receipt `host.kernel` now reads "Windows" instead of "Windows <release>" (`host_description` moved into the library); nothing decides on that field, and the only compared kernel value is the inbox's `public-inbox`
                - remaining Python caller: `local_evidence.py record-cells` still seeds notes in the ci-push integration fixture, so it stays until Python retirement
                - runs: evidence-client 20 contract/recording/inbox/capture/hosted/parity modules 437 passed (slowest 3.76 s); evidence-client-cli 93 passed; repo-deps `ci-push` 482 passed (slowest 2.01 s); Python `test_schema test_evidence_reuse test_local_evidence` 501 passed; `tools/evidence-store` tsc clean and vitest 382 passed; darkmatter schema tests 29 passed; evidence-client `just lint` and repo-deps clippy clean
- work completed for 'R1-F2 Active evidence readers reject the new maintenance contract' at 23:54:27
- starting the work on 'R1-F3 Invalid maintenance ownership claims still produce runnable plans' at 23:55:00
        - defect class: configuration validation exists but is not enforced at the boundary that decides whether work may run
        - `calculate_scope` now runs the existing `validate_suite_registry` audit (through one `ownership_problems` function in `policy/suites.rs`, called by `check_suite_ownership` before `active_maintenance`) before any selection, anchor, or release work; unclaimed, wrong-owner, and doubly claimed registrations refuse with a message naming the suite and packages, and no plan is written
        - shown red first: the unclaimed test returned `Ok` with a broad plan, and the wrong-owner and doubly claimed tests failed; with the call disabled, all six refusal shapes (three maintenance, three companion) fail and the control and owner-absent cases pass
        - the old test `an_unclaimed_registration_selects_nothing_and_leaves_broad_ownership` asserted the defect; it is replaced by the refusal tests plus `a_snapshot_without_the_registration_record_plans_its_scripts_broadly`
        - historical boundary: a maintenance registration is judged when a package claims it or the snapshot holds its record file; the frozen reference corpus answers that file as missing (`predates_registration`) instead of weakening the check
        - sibling found and fixed (R1-F3.9): ordinary companion-suite ownership was never validated during planning (`validate_suite_registry` ran only in tests, and the shipped-registry test built claims from the registry's own owners); orchestrator decision: judge a companion when its owner is a workspace package or any package claims it
                - a first follow-up agent ended its turn while waiting on a background test watcher; a new foreground agent finished the work from the tree it left
                - that agent removed the first agent's exemption for snapshots without `ci-planner/lib/src/tables/suite_registry.json`, because it let in-memory fixtures skip the check
                - real claims fixed: `scripts/Cargo.toml` registered `test_evidence_cutover.py` and `test_permission_scope.py` without claiming them, so those suites had never been attached to `repo-deps` cells; the new literal-path test `suites_the_whole_shipped_registry_validates_against_the_repository_manifests` reads the three claiming manifests and fails when a real claim is dropped (verified by removing `test_seed.py`, then restoring it)
                - fixtures fixed by explicit claims (`registered_companions`, `suite_list`, `DISTRIBUTION_RECIPE`, `repo_deps_without_sweep()`, `test_toolkit_claiming()`); the reference replay's `LATER_COMPANION_SUITES` (11 names) adds post-freeze `repo-deps` claims to the frozen metadata and strips them from both sides, like the existing retired-suites amendment, with its own unit test
        - sibling entry points clean: release readiness, full, and anchored post-merge runs plus CLI `select`/`resolve`/`context` all pass through the one `calculate_scope` call site; `apply` and `project` read finished plans; published-selection reuse is keyed on the planner implementation digest and head tree; Python only reads plan attachments
        - CLI wiring: `select_refuses_an_unclaimed_maintenance_registration_and_writes_no_plan` checks exit 1, the located stderr message, empty stdout, and no plan file
        - real repository plans succeed: `scripts/sweep.sh` PR (3 companion-only `sweep` cells), `ci-planner/lib/src/lib.rs` PR (5 cells), `--event push --all` (455 cells), release readiness for `ci-planner-cli` (5 cells)
        - `cd ci-planner && just test maintenance policy selection reference adapter golden projection decisions wiring context inputs admission prebuilt_smoke apply diff discovery workspace_audit coverage_components test_layout`: 810 of 810 passed, slowest 2.58 s; `just lint` clean
        - docs updated: `docs/cicd/test-inputs.md`, `.github/ci/README.md`, `.claude/skills/rust-devops/ci-cd.md`, `ci-planner/docs/overview.md`
- work completed for 'R1-F3 Invalid maintenance ownership claims still produce runnable plans' at 01:29:22
- final verification started at 01:30:00
        - ci-planner `just test`: 810 passed, none at or above 5 s; `just lint` clean
        - evidence-client `just test`: 1358 passed (2 skipped by the area's default filter), none at or above 5 s; `just lint` clean
        - repo root `just test repo-deps`: 1176 passed (1 skipped), none at or above 5 s; `cargo clippy -p repo-deps --features local-tools --all-targets -- -D warnings` clean
        - every registered sweep case (16) passes; shellcheck clean on `sweep.sh` and `linux-cargo-sweep.sh`
        - Python (`scripts/ci`): `test_schema test_local_evidence test_companion_suites test_completion test_ci_local test_hosted_observations` 603 OK; `test_evidence_reuse` 224 OK (a `test_observation_notes` import error was my invocation naming a module that does not exist)
        - `tools/evidence-store`: `tsc` clean; vitest first failed `parity-fixtures` (5 frozen hosted-collection files differed only in `observation_id` and `scope_identity`, the hashes of the Python hosted plan fixture this fix changed); regenerated with `pnpm --dir tools/evidence-store exec tsx cli/capture-parity.ts`; vitest 981 passed
        - test-toolkit `ci_workflow_contracts` and `kache_recipe_contracts`: 336 passed
        - Windows cross-check (notable risk: receipt recording moved from Python into Rust): `just cross-check evidence-client --os windows` passed; `just cross-check repo-deps --os windows` first failed `parity::seeded_evidence_is_what_a_hook_push_records` (`host.kernel` "Windows 11" vs "Windows"); fix attempt 1 reads the Windows build from the registry (`Win32_System_Registry`) and maps it like Python's `platform.release()` for clients; rerun: repo-deps 1161 passed, evidence-client 1264 passed
        - reviewer's R1-F2 reproduction on the final tree: `pr13`, `push13`, `mixed13`, `lib13`, `pr12`, `push12` all `select=0 inputs=0`

### Completion Report

- **outcome: complete**; elapsed 6 h 27 min (2026-11-26T20:13:47-08:00 → 2026-11-27T02:41:00-08:00)
- parent findings: total 3 = fixed 3 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: 39 (24 fixed, 15 clean, 0 open), including 15 sibling rows found during the sweep (R1-F1.5–F1.7, R1-F2.S1–S10, R1-F3.9–F3.10)
- verified repairs:
        - R1-F1: every `cd` path capture in `sweep.sh` and `linux-cargo-sweep.sh` ignores `CDPATH`; two new fixture cases (16 in total) prove protected roots and targets survive
        - R1-F2: the version-13 reporting reader accepts companion-only L1 and `cargo_gap`; Bash-only cells earn a toolchain-free attempt proof the existing verifier binds to platform, checkout, filter, companions, cases, and retained files; the tested active, whole-tier hosted and local producers, inbox, and receipt contract agree for companion-only and mixed cells. Review correction (2026-11-27): this does not establish legacy hook publication or narrowed hook capture; both remain defective as described below.
        - R1-F3: planning runs the existing ownership audit for maintenance and companion suites before any plan is emitted
- open findings: none
- decisions flagged for the author (`human_review_items` in the review): the `attempt_proof` v1 and receipt schema 2 amendments without version bumps; the inbox admitting maintenance case files plus ci-push recording in-process through Rust; companion ownership enforcement, which also attaches two previously unclaimed `repo-deps` suites
- changed files this cycle:
        - R1-F1: `scripts/sweep.sh`, `scripts/sweep-tests.sh`, `scripts/linux-cargo-sweep.sh`, `ci-planner/lib/src/maintenance/sweep.rs`, `ci-planner/lib/tests/l1/maintenance.rs`
        - R1-F2: evidence-client `lib/src/{qualification/plan/reporting.rs,qualification/execution.rs,qualification/maintenance.rs,contracts.rs,contracts/attempt_proof.rs,contracts/cell_record.rs,contracts/original.rs,contracts/adapter.rs,recording/capture.rs,recording/public_staging.rs,recording/staged.rs,hosted.rs,inbox/payload.rs}`, `lib/Cargo.toml`, `cli/src/{hosted.rs,capture.rs,producers.rs}`, `lib/tests/l1/{hosted,plan_generations,attempt_proofs,maintenance_evidence,coverage_components,execution,qualification,lifecycle,inbox,capture}.rs`, `cli/tests/l1/hosted.rs`; `scripts/ci-push/{capture,bucket,evidence}.rs`, `scripts/ci-push/tests/{orchestration,bucket,parity,capture}.rs`, `scripts/ci-push/integration/{parity,evidence_fixture}.rs`; `scripts/ci/{schema.py,observation_notes.py,test_schema.py}`; `scripts/ci/fixtures/pre-push/plans/plan-macos-companion-only.json`, `scripts/ci/fixtures/pre-push/README.md`; `tools/evidence-store/src/contracts/{evidence,validate,adapter}.ts`, `tools/evidence-store/tests/fixtures/parity/*` (regenerated); `schemas/ci-evidence.yaml`; docs `evidence-client/docs/{contracts,hosted,qualification,recording,cli,inbox,input-validation}.md`, `docs/cicd/schema-versions.md`, `.github/ci/schemas/README.md`
        - R1-F3: `ci-planner/lib/src/{maintenance.rs,policy.rs,policy/suites.rs,selection/scope.rs}`, `ci-planner/lib/tests/l1/{maintenance,policy,selection,coverage_components,reference}.rs`, `ci-planner/cli/tests/l1/wiring.rs`, `scripts/Cargo.toml`; docs `docs/cicd/test-inputs.md`, `.github/ci/README.md`, `.claude/skills/rust-devops/ci-cd.md`, `ci-planner/docs/overview.md`
- not done: no `cargo fmt`, no commit; `fixes/2026-11-17-too-much-work/replay-selection.json` is a generated record that still lists 14 sweep cases (nothing reads it)

### Review correction — 2026-11-27

The completion report's unqualified claim that local producers and the inbox agree was too broad. The active, whole-tier examples pass, but the same public hook fixture with a version-12 plan and `ProofWrites::Legacy` fails inbox preparation for both companion-only and mixed cells: the validator requires a case-listing reference in an attempt proof that legacy records do not carry. I verified this through `record_cells` → `project_hook` → receipt adaptation → capture finish → `prepare_with_listings`, using the existing declared L1 tests; both diagnostic cases failed at preparation in about 0.18 seconds.

A second diagnostic retained active writes and added a valid narrowed filter to the mixed plan cell and its reporting requirement. The hook's actual capture request still uses `filter: None`; capture finishes with `reusable: false`, while the unchanged whole-tier companion-only control passes. Source inspection confirms that finish writes the captured filter into the proof and execution qualification compares it with the planned cell's filter. This is a producer handoff defect, not a reason to loosen qualification. The diagnostic run took about 0.30 seconds per case. Both diagnostic source edits were restored afterward. These behaviors are review-2.md findings R2-F1 and R2-F2; the original active reader and whole-tier proof repairs remain verified.

## Implementation of Review Findings #2

> **started at:** 2026-11-27T03:00:23-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/review-2.md'
- this is iteration 2 of the review-to-implement cycle 
- the review's `implemented` flag was already `false`; it stays `false` until the cycle completes
- the review lists no `human_in_the_loop` items and no blocked findings, so nothing is blocked on a ruling
- host load at start: load averages 14.72 / 13.02 / 11.09 (10-core host)

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R2-F1 | Legacy hook submissions cannot carry maintenance evidence | fixed | every child below fixed or clean; 4 hook e2e tests (active/legacy × companion-only/mixed) pass record → inbox → ingest → qualify |
| R2-F1.1 | Hook capture → inbox, companion-only, version 12 + legacy writes: submit and qualify under legacy rules | fixed | `a_legacy_hook_recorded_companion_only_cell_is_admitted_and_qualifies_on_its_environment` failed before with the review's refusal; after: version-1 submission with `case_listing`, qualifies on ubuntu from the inbox and the durable store, refused on macOS |
| R2-F1.2 | Hook capture → inbox, mixed, version 12 + legacy writes: preserve JUnit and case reports, submit | fixed | `a_legacy_hook_recorded_mixed_cell_cites_both_reports_and_qualifies_on_its_environment`: cites `L1/queue.xml` and the case results (84 tests), qualifies only on ubuntu, before and after ingestion |
| R2-F1.3 | Active hook transport, both cell forms (control) | clean | both active e2e tests pass and assert a version-2 submission binds the listing only through the attempt proof (no `case_listing`) |
| R2-F1.4 | Hosted legacy producer, both cell forms (control) | clean | `hosted` module passes; hosted envelopes never use `prepare_with_listings`, and a hosted producer naming `case_listing` is refused |
| R2-F1.5 | Legacy qualification decision (control) | clean | `maintenance_evidence` and `qualification` tests pass; legacy qualification reads no listing |
| R2-F1.6 | Submission prepare / read-back / ingestion agree through the shared payload reader | fixed | prepare, read-back (`validate` → `payload::validate`) and ingestion (`persist_inbox`) agree; new tests assert read-back equality and ingest-then-qualify; shape tests refuse null, string, array, missing digest, size, unknown field, non-attachment, version-2 use; binding tests refuse missing listing, non-hook producer, results named as listing, listing equal to selected listing, plain Cargo cell |
| R2-F1.S1 | (new) `persist_inbox` stores manifest-bound case listings, so ingestion keeps the bytes the inbox validated | fixed | without the change both legacy tests fail at ingestion with `Missing(rb/blobs/sha256/…)` |
| R2-F1.S2 | (sibling) Python/TypeScript mirrors of the inbox manifest | clean | none exist: no `inbox_submission` reader in `scripts/ci` or `tools/evidence-store`; their `expected_listing` hits are the observation's `expected_listing_digest` |
| R2-F1.S3 | (new) hook transport (`project_hook` → `save_listings` → `load_listings` → `prepare_with_listings`) carries case listings for both cell forms | fixed | e2e tests assert the bundle round-trips them; ci-push and CLI `record-cells` callers pass (repo-deps 118) |
| R2-F2 | Hook captures discard planned reader filters | fixed | every child below fixed or clean; per-cell selection bindings from the reviewed plan through begin, session, finish, and proof; verifier unchanged |
| R2-F2.1 | Hook mixed reader/maintenance capture with a narrowed filter: capture and qualify the exact planned selection | fixed | `a_{,legacy_}hook_recorded_narrowed_mixed_cell_carries_its_filter_and_qualifies_on_its_environment` failed (`reusable: false`) before, pass after; repo-deps `a_hook_capture_binds_each_planned_cells_own_filter` fails with the hook's filters forced empty |
| R2-F2.2 | Hook ordinary narrowed (document-only) reader capture retains its filter | fixed | `a_captured_narrowed_reader_proves_its_planned_filter_and_qualifies`; `the_hook_selection_is_what_the_plan_runs_here_with_each_cells_filter` |
| R2-F2.3 | Hook capture with several cells of different selections binds each selection | fixed | `one_capture_of_differently_selected_cells_proves_each_cells_own_filter`, `begin_binds_each_cells_own_filter_and_names_only_a_mismatched_cell`, repo-deps narrowed L1 + whole-tier lint push |
| R2-F2.4 | Hook whole-tier control | clean | existing whole-tier hook e2e tests pass unchanged; the whole-tier cell beside a narrowed one qualifies |
| R2-F2.5 | Hosted package producer forwards `TEST_FILTER` (control) | clean | `_package-ci.yml` passes `TEST_FILTER` to `--filter` and `BISCUIT_TEST_NARROW` to the run and listing; one cell, one filter, so the session is byte-identical to before |
| R2-F2.6 | Hosted WSL2 producer forwards the row filter (control) | clean | `_wsl-ci.yml` capture passes `TEST_FILTER` to `--filter`; the guest run itself is R2-F2.S3 |
| R2-F2.7 | Cross-check producer forwards `capture_filter` (control) | clean | `cross-check.sh` `capture_filter` forwarded; `producers::only_the_planned_narrowing_of_a_cell_can_publish_a_filtered_rig_leg` passes |
| R2-F2.8 | Capture finish → execution verifier refuses a mismatched filter (control) | clean | `a_cell_captured_with_another_selection_than_planned_is_smoke_and_refused`: smoke before launch, verifier refuses with `execution-filter` in both directions |
| R2-F2.S1 | (sibling) executor handoff: `just ci-local` applies the planned filter | clean | narrowed L1 runs `BISCUIT_TEST_NARROW=<plan test_filter> just _test`; `_tier_filter` intersects it with the tier |
| R2-F2.S2 | (new) hook captured a narrowed L1 reused from a failure, which `ci-local` never reruns | fixed | `selection()` reruns only whole-tier cells; covered by `the_hook_selection_is_what_the_plan_runs_here_with_each_cells_filter` |
| R2-F2.S3 | (new) WSL2 guest's expected listing and L1 run ignored the planned filter its capture records | fixed | both guest steps export `BISCUIT_TEST_NARROW`; `the_wsl_guest_runs_and_lists_the_narrowing_its_capture_records` (HEAD's workflow has no export, so it fails there) |
| R2-F2.S4 | (sibling) every other `BeginRequest`/`capture::begin` caller and `document.filter` reader | fixed | CLI `begin`, rig `same_capture` and filter, `finish`, and tests read per cell; CLI and rig tests pass |
| R2-F2.S5 | (sibling) run-wide `features` | clean | hook passes `None`, so each proof records its own cell's planned features; an override is smoke-marked per cell |
| R2-F2.S6 | (sibling) macOS hook running an `ubuntu-latest` narrowed test-input cell earns no attempt proof under `active` | clean | base-branch behavior (HEAD `selection()` filters by environment); verifier's cross-host route (`Expectation::ran_on`) unchanged; with no proof the hosted cell runs, so nothing gets false credit; neither the spec nor the review asks the hook to originate cross-environment proofs |
| R2-F3 | Current documentation still describes 14 sweep cases | fixed | all three children fixed; repo-wide sweep found no other current 14-case description |
| R2-F3.1 | `docs/cicd/test-inputs.md` plan and registration examples | fixed | plan table and registration example describe the registered case set without a count |
| R2-F3.2 | `docs/topics/ci-cd.md` maintenance overview and PR execution table | fixed | maintenance overview and PR execution table describe the registered case set without a count |
| R2-F3.3 | `.claude/skills/rust-devops/ci-cd.md` registered-suite guidance | fixed | skill points at `sweep.rs`'s `CASES` instead of a count |

### Progress

- starting the work on 'R2-F1 Legacy hook submissions cannot carry maintenance evidence' at 03:01:19
        - defect class: an evidence transport requires a newer generation's reference even when its producer correctly writes the supported older generation
        - reproduced first: the new `a_legacy_hook_recorded_{companion_only,mixed}_…` tests (version-12 plan without the three reporting-only arrays, `ProofWrites::Legacy`) failed with "the case results of queue/L1 need the case listing … cited by the observation's attempt proof"; the two active tests passed
        - decision: a version-1 inbox cell may name its staged case listing in a new optional `case_listing` member reference (`inbox_submission` 1 amended with an optional field, no bump; recorded in `docs/cicd/schema-versions.md`)
                - the member is refused in a version-2 submission (the attempt proof stays the only binding there), must name an attachment, must differ from `expected_listing`, and is accepted only for a hook observation whose cell report is its maintenance case results
                - alternatives rejected: early attempt-proof writes or a fabricated case-only proof (forbidden by the review); finding the listing by name among bundle members (implicit binding); allowing the member in version 2 too (two bindings for one listing)
                - limit: a client that predates this reader refuses the member as an unknown field, so protected ingestion of legacy maintenance submissions starts once main's pinned client includes this reader; legacy submissions were already refused, so nothing regresses
        - `PublicListings` (`recording/public_staging.rs`) is now `{ selected, cases }`; `project_hook`, `save_listings`, `load_listings` carry the case listing for both cell forms; `prepare_with_listings` attaches it only for version-1 submissions; ci-push `place_listings` reads `listings.selected`
        - sibling found and fixed (R2-F1.S1): `persist_inbox` (`qualification/inbox.rs`) did not store manifest-bound case listings, so ingestion failed with `Missing(rb/blobs/sha256/…)`; reverting this change makes both legacy tests fail
        - sibling clean (R2-F1.S2): no Python or TypeScript code validates the inbox manifest (grep of `scripts/ci` and `tools/evidence-store`)
        - tests: four e2e tests share helpers parameterized by `Writes::{Active, Legacy}`, each runs record → project → adapt → capture → `load_listings` → prepare → read-back → `persist_inbox` → qualify (ubuntu accepted, macOS refused); `a_legacy_case_listing_member_of_the_wrong_shape_is_refused_at_its_pointer` (null, string, array, missing digest, string size, unknown field, non-attachment, version-2 member; present and absent controls); `a_legacy_case_listing_outside_its_binding_is_refused` (missing listing, non-hook producer, results named as listing, listing equal to selected listing, plain Cargo cell; admitted control)
        - evidence-client `just test inbox maintenance capture hosted plan_generations qualification recording ingest public_staging lifecycle`: 320 passed; slowest `hosted::a_bash_only_cell_without_its_proof_its_check_or_its_cases_is_not_proved` 4.437 s in the loaded run, 0.823 s alone (load 7.1)
        - repo-deps `capture | evidence | bucket | companion | maintenance`: 118 passed (slowest 1.87 s); evidence-client `just lint` and repo-deps clippy clean
        - docs: `evidence-client/docs/{inbox,recording,input-validation}.md`, `docs/cicd/schema-versions.md`
- work completed for 'R2-F1 Legacy hook submissions cannot carry maintenance evidence' at 03:49:01
- starting the work on 'R2-F2 Hook captures discard planned reader filters' at 03:49:01
        - defect class: a run-wide default replaces a cell's actual planned selection before evidence is recorded and qualified
        - reproduced first: with the mixed hook cell planned as `binary_id(queue::l1)` (and its reporting requirement), both `a_hook_recorded_narrowed_mixed_cell_*` tests (active and legacy) failed at `finished.reusable` in about 0.28 s with `unproved` empty
        - executor handoff checked first (R2-F2.S1, clean): `just ci-local` takes the narrowed L1 cell's `test_filter` from the same reviewed plan and runs `BISCUIT_TEST_NARROW=… just _test`; `_tier_filter` (`just/devops.just`) intersects it with the tier, as the hosted producer does, so the only gap was the hook's capture request
        - decision: per-cell selection bindings
                - `BeginRequest.filter` became `filters: BTreeMap<CellKey, String>` (a cell absent from the map runs its whole tier); `SessionDocument.filters` with `filter(&CellKey)`; `begin` compares each cell's own entry with its `planned.test_filter`; `finish` writes each cell's own filter into its proof; the verifier and the begin comparison are unchanged
                - session format stays `capture_session` 1: when every cell shares one filter (or none) the writer keeps the existing top-level `filter`, byte-identical to before for every single-cell producer (hosted, rig, `cross-check`); only differing selections are written as `cells[].filter`; the reader refuses both forms together and a shared filter spelled per cell, so each session has one canonical spelling
                - alternatives rejected: separate captures per selection (splits one hook run into several sessions, preflights, and bundles); always writing per-cell filters (changes filtered rig sessions, which the older pinned reader refuses); a version-2 session (breaks every rig leg until the pin moves); having `begin` copy filters from the plan (makes the comparison a tautology; the producer must declare what it ran)
                - the CLI's `--filter` keeps its meaning: one filter for every `--cell` given
        - the hook (`scripts/ci-push/capture.rs`) now takes each cell's `test_filter` from the reviewed plan the executor runs
        - sibling found and fixed (R2-F2.S2): the hook captured a narrowed L1 cell reused from a failure, which `ci-local` never reruns; `selection()` now reruns only whole-tier cells, matching the executor
        - sibling found and fixed by the orchestrator (R2-F2.S3): the WSL2 guest's expected listing and L1 run did not receive `BISCUIT_TEST_NARROW`, while the guest capture records `TEST_FILTER` as the run's selection; no WSL2 row carries a filter today (narrowed cells execute on `ubuntu-latest`), but a narrowed WSL2 proof would have claimed a selection the run never applied
                - both guest steps in `.github/workflows/_wsl-ci.yml` now export `BISCUIT_TEST_NARROW` by expression interpolation, the step's existing pattern for consequential values
                - new contract test `the_wsl_guest_runs_and_lists_the_narrowing_its_capture_records` (`tools/test-toolkit/tests/ci_workflow_contracts.rs`); HEAD's workflow has no `BISCUIT_TEST_NARROW` (`grep -c` = 0), so it fails there; passes now (0.012 s)
        - sibling fixed (R2-F2.S4): every `BeginRequest`/`capture::begin` caller and every reader of the old `document.filter` (CLI `begin`, rig `same_capture` and filter in `producers.rs`, `finish`, tests) now reads per cell
        - sibling clean (R2-F2.S5): run-wide `features` — the hook passes `None`, so each proof records its own cell's planned features; an explicit override is smoke-marked per cell
        - sibling clean (R2-F2.S6): a macOS hook runs an `ubuntu-latest` narrowed test-input cell, but the capture binds only the host environment's cells, so under `active` that run earns no attempt proof
                - this is base-branch behavior (HEAD's `selection()` already filters by environment), and `capture::begin` requires cells of one environment
                - the verifier's cross-host route (`Expectation::ran_on`: "a narrowed attempt may credit a cell of another environment, but only after it satisfies its own") is unchanged, as the spec's "Keep the document-only exception" requires
                - neither the spec nor the review asks the hook to originate cross-environment proofs; with no proof, the hosted `ubuntu-latest` cell runs, so nothing gets false credit
        - tests added: evidence-client `capture::begin_binds_each_cells_own_filter_and_names_only_a_mismatched_cell`, `a_captured_narrowed_reader_proves_its_planned_filter_and_qualifies`, `one_capture_of_differently_selected_cells_proves_each_cells_own_filter`, `a_cell_captured_with_another_selection_than_planned_is_smoke_and_refused` (`execution-filter` both ways); `inbox::maintenance::a_{,legacy_}hook_recorded_narrowed_mixed_cell_carries_its_filter_and_qualifies_on_its_environment`; session-reader robustness extended (per-cell null, empty, both forms, shared filter spelled per cell); repo-deps `a_hook_capture_binds_each_planned_cells_own_filter` (fails when the hook's filters are forced empty) and `the_hook_selection_is_what_the_plan_runs_here_with_each_cells_filter`
        - evidence-client `just test capture inbox hosted execution qualification recording lifecycle attempt_proof plan_generations`: 309 passed, none at or above 5 s; `just test capture:: producers:: rig`: 67 passed (slowest new test 1.22 s); `just test only_the_planned_narrowing`: 1 passed
        - repo-deps `capture | evidence | orchestration | parity`: 239 passed (slowest 2.05 s); repo-deps clippy and evidence-client `just lint` clean
        - docs: `evidence-client/docs/recording.md` (begin example, per-cell selection, `filter-mismatch`, session-document table), `evidence-client/docs/cli.md` (`--filter`)
- work completed for 'R2-F2 Hook captures discard planned reader filters' at 04:45:22
- starting the work on 'R2-F3 Current documentation still describes 14 sweep cases' at 04:45:22
        - defect class: a current document restates a count that the registration owns, so it drifts when the registration changes
        - swept every `*.md`, `*.rs`, `*.py`, `*.sh`, `*.yml`, `*.json` outside `fixes/` and `target`: only the five sites the review names describe a current 14-case set
        - rewrote them to describe the registered case set without a count, as the review prefers: `docs/cicd/test-inputs.md` plan table and registration example (`// the exact case IDs \`sweep-tests.sh\` runs`), `docs/topics/ci-cd.md` maintenance overview and PR execution table, `.claude/skills/rust-devops/ci-cd.md` (points at `sweep.rs`'s `CASES`)
        - historical 14-case records (`implementation-log.md`, review-1, earlier log entries, `replay-selection.json`) are left as historical evidence
- work completed for 'R2-F3 Current documentation still describes 14 sweep cases' at 04:45:49
- final verification started at 04:45:49
        - evidence-client `just test`: 1368 passed (2 skipped by the area's default filter), none at or above 5 s; `just lint` clean
        - repo root `just test repo-deps`: the first run failed with exit 100 while a heavy build was running (load rose to 27); its output was not captured, so the failing test is unidentified; two later full runs each passed 1178 of 1178 (1 skipped), none at or above 5 s; recorded as a load-sensitive, unidentified failure
        - `cargo clippy -p repo-deps --features local-tools --all-targets -- -D warnings` clean
        - ci-planner `just test inputs` (the reader of `docs/cicd/test-inputs.md`): 117 passed, none at or above 5 s; no ci-planner source changed this cycle
        - test-toolkit `ci_workflow_contracts` (reads `_wsl-ci.yml` and the CI docs): 330 passed, none slow
        - Windows cross-check (cross-OS risk: staging file paths for `public-case-listings/`): `just cross-check evidence-client --os windows` ran 1274 tests, all passed, none at or above 5 s, with remote `cross-check-exit: 0` and a reusable capture; my local timeout then interrupted the receipt-recording step (publication is paused under the current authority), so this leg was not recorded as evidence
        - Darkmatter `just test shipped_schema_corpus` (reads `.claude/skills`, including the edited rust-devops skill): 13 passed, none at or above 5 s

### Completion Report

- **outcome: complete**; elapsed about 2 h 30 min (2026-11-27T03:00:23-08:00 → 2026-11-27T05:30:30-08:00)
- parent findings: total 3 = fixed 3 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: 29 (14 fixed, 15 clean, 0 open), including 9 sibling rows found during the sweep (R2-F1.S1–S3, R2-F2.S1–S6)
- verified repairs:
        - R2-F1: a version-1 hook submission binds its staged case listing through an explicit, strictly read `case_listing` member, refused in version 2 and anywhere outside its binding; preparation, read-back, ingestion, and qualification agree for legacy and active writes and for both companion-only and mixed cells
        - R2-F2: hook captures bind each cell's planned filter from the reviewed plan the executor runs, and each proof records its own cell's selection; single-cell sessions are byte-identical to before; the WSL2 guest now runs and lists the planned narrowing its capture records
        - R2-F3: current docs and the repo skill describe the registered sweep case set without a stale count
- open findings: none
- notes for the next review (not open work):
        - inbox `case_listing` (`inbox_submission` 1) and per-cell `cells[].filter` (`capture_session` 1) are optional-field amendments without version bumps; a client older than this reader refuses either member, so protected ingestion of legacy maintenance submissions starts once main's pinned client includes the reader. Legacy submissions were refused before, so nothing regresses
        - the first full repo-deps run's failure (exit 100, unidentified, host load up to 27) did not recur in two later full runs
- no `human_review_items` added: each decision follows the existing schema-version rules and changes no scope
- changed files this cycle:
        - R2-F1: `evidence-client/lib/src/{inbox.rs,inbox/manifest.rs,inbox/payload.rs,recording/public_staging.rs,qualification/inbox.rs}`, `scripts/ci-push/evidence.rs`, `evidence-client/lib/tests/l1/{inbox,hosted}.rs`; docs `evidence-client/docs/{inbox,recording,input-validation}.md`, `docs/cicd/schema-versions.md`
        - R2-F2: `evidence-client/lib/src/recording/{capture.rs,capture/session.rs}`, `evidence-client/cli/src/{capture,producers}.rs`, `scripts/ci-push/capture.rs`, `.github/workflows/_wsl-ci.yml`, `evidence-client/lib/tests/l1/{capture,inbox,hosted}.rs`, `scripts/ci-push/tests/capture.rs`, `tools/test-toolkit/tests/ci_workflow_contracts.rs`; docs `evidence-client/docs/{recording,cli}.md`
        - R2-F3: `docs/cicd/test-inputs.md`, `docs/topics/ci-cd.md`, `.claude/skills/rust-devops/ci-cd.md`
- final verification (macOS, final tree):
        - evidence-client `just test`: 1368 passed, none slow; `just lint` clean (R2-F1, R2-F2)
        - `just test repo-deps`: 1178 passed, none slow, in each of the last two runs; clippy `-D warnings` clean (R2-F1, R2-F2 hook)
        - test-toolkit `ci_workflow_contracts`: 330 passed (R2-F2.S3)
        - ci-planner `just test inputs`: 117 passed; Darkmatter `shipped_schema_corpus`: 13 passed (R2-F3 doc readers)
        - Windows: `just cross-check evidence-client --os windows`: 1274 passed, none slow (receipt step interrupted locally, not published)
- not done: no `cargo fmt`, no commit

## Implementation of Review Findings #3

> **started at:** 2026-11-27T05:43:41-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/review-3.md'
- this is iteration 3 of the review-to-implement cycle
- the review's `implemented` flag was already `false`; it stays `false` until the cycle completes
- the review lists no `human_in_the_loop` items and no blocked findings
- host: 10-core Apple M1 Max; load at start 4.66 / 6.62 / 7.98

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | L1 validation stalls across Rust and maintenance-routing checks | unresolved | host-stall class repaired at both run boundaries (nextest `exec-preflight` setup script, `suite_runner.py`); R3-F1.1–.18 fixed or clean; open: discovered R3-F1.19–.22 (deterministic debug-planner slowness) |
| R3-F1.1 | `attempt_proofs::a_proof_reference_needs_exactly_one_member_attachment` completes within the L1 budget on the initial run | fixed | boundary repair; final `just test` (fresh relinked binaries, initial path): 1368 passed, none ≥ 5 s, `SETUP PASS 0.281s`; review recipe on fresh binaries + 150-exec flood: 0.018–0.031 s |
| R3-F1.2 | `attempt_proofs::an_attachment_manifest_refuses_attempt_proof_members` same | fixed | same runs; 0.018 s in the flood run |
| R3-F1.3 | `attempt_proofs::a_failed_or_shared_checkout_is_retained_but_cannot_prove_a_pass` same | fixed | same runs; 0.025 s |
| R3-F1.4 | `attempt_proofs::a_version_1_record_refuses_any_proof_map` same | fixed | same runs; 0.031 s |
| R3-F1.5 | `github::tests::inbox_activity_token_uses_the_workflow_identity_or_host_precedence` same | fixed | same runs; 0.015 s |
| R3-F1.6 | `github::tests::inbox_activity_typed_fields_reject_wrong_shapes` same | fixed | same runs; 0.016 s |
| R3-F1.7 | `github::tests::inbox_activity_continuation_cannot_change_the_bound_request` same | fixed | same runs; 0.016 s |
| R3-F1.8 | `github::tests::inbox_activity_uses_ref_filtered_cursor_reads_and_exact_permission` same | fixed | same runs; 0.051 s |
| R3-F1.9 | other selected capture/inbox/hosted/qualification tests and both CLI targets (control) | clean | all 353 selected tests pass in four runs of the review recipe (13.4–14.1 s), none ≥ 5 s, including the fresh-binary flood run |
| R3-F1.10 | `MaintenanceRoutingTests.test_an_ordinary_package_plan_still_runs_its_cargo_gates_beside_the_attachment` passes within budget | fixed | 0.750–0.781 s per test (load 4–19); the 5.559 s figure was whole-process time including the ~4.9 s class setup; `suite_runner.py` now runs the preflight before a suite |
| R3-F1.11 | `test_on_macos_the_shared_cells_attachment_is_outstanding_and_its_reader_still_runs` same | fixed | 0.810–0.835 s; same preflight wiring |
| R3-F1.12 | `test_a_failing_case_fails_the_gate_and_the_run` (control) | clean | 1.098–1.128 s |
| R3-F1.13 | `test_a_missing_case_result_fails_the_gate_even_when_the_runner_exits_zero` (control) | clean | 0.748–0.784 s |
| R3-F1.14 | `test_a_refused_shared_verdict_fails_the_gate` (control) | clean | 1.164–1.208 s |
| R3-F1.15 | `test_a_shared_ubuntu_cell_stages_once_and_gets_one_combined_verdict` (control) | clean | 0.955–0.988 s |
| R3-F1.16 | `test_a_sweep_only_plan_on_macos_runs_its_cases_through_the_runner_and_nothing_else` (control) | clean | 0.734–0.744 s |
| R3-F1.17 | `test_a_sweep_only_plan_runs_no_ci_infrastructure_suite` (control) | clean | 0.734–0.742 s |
| R3-F1.18 | `test_on_ubuntu_the_lint_attachment_runs_without_clippy` (control) | clean | 0.866–0.872 s |
| R3-F1.19 | (discovered) `WorkflowScopeStepTests.test_a_scoped_request_overlays_its_blocking_evidence_even_when_empty` within 5 s | unresolved | 7.559 s in the full suite (load ~10–15), 8.185 s alone (load ~5), 7.262 s with a trial `sha1dc` opt-level override (reverted). Cause: two scope-step runs per test, each with debug-planner `context` + `resolve` status walks (index checksum hashing about half the samples). Under 5 s with the release planner CI uses (recorded by `2026-11-06-rust-ci-planner`) |
| R3-F1.20 | (discovered) `…test_a_recheck_is_planned_exactly_as_a_scoped_push_under_notes` | unresolved | 7.491 s suite, 8.431 s alone; same cause |
| R3-F1.21 | (discovered) `…test_a_scoped_push_plans_every_push_environment_without_a_diff` | unresolved | 7.161 s suite, 7.970 s alone, 6.675 s with the trial override; same cause |
| R3-F1.22 | (discovered) `…test_a_recheck_is_planned_exactly_as_a_scoped_push_while_paused` | unresolved | 6.915 s suite, 7.724 s alone; same cause |
| R3-F1.S1 | (sibling) Python contract suites run outside nextest get the same host-stall diagnosis | fixed | `suite_runner.py` `exec_preflight()`; two new tests in `test_companion_suites.py` (refusal starts no suite, writes no counts; macOS-only, passing and absent probes pass); 22 passed |
| R3-F1.S2 | (sibling) JUnit consumers of the new `@setup-script:exec-preflight` suite | defective | Review 4 verified that completion, public JUnit projection, and slow-test reporting skip setup suites, but the staged receipt counter includes them and `project_hook` leaves those counts unchanged. Mixed hook submissions then fail inbox validation; ordinary projected receipts also disagree with their reports. The recorded package runs did not test this publication handoff with setup-bearing reports. See R4-F1. |

### Progress

- starting the work on 'R3-F1: L1 validation stalls' at 05:44:30
        - defect class: a timed L1 run starts while the host cannot start fresh processes promptly (macOS code-signing check backlog), so 0.01 s tests are charged a host-wide wait as `TIMEOUT [30s]` with no evidence of why
        - observed at start: `syspolicyd` at 107 % CPU (`/usr/bin/top -l 2`), load 4.66 / 6.62 / 7.98
        - reproduction attempts of the review's recipe (`just test capture inbox hosted execution qualification recording lifecycle attempt_proof plan_generations maintenance` in `evidence-client/`):
                - plain rerun: 353 passed in 14.1 s, none ≥ 5 s
                - initial path with all four test binaries made fresh (new inodes, `cp -p` + `mv`) under a concurrent flood of 150 fresh 64 MB executables: nextest's listing phase took 69 s (no timeout applies there) and absorbed every first-exec check; then 353 passed in 13.7 s, none ≥ 5 s
                - so the documented first-exec cost of the *test binaries* cannot by itself produce test timeouts: nextest's listing already warms each binary, and a separate warm step would duplicate it. The review's eight timeouts (all eight then-running tests, two binaries) need a host-wide stall of process start while the reviewer's planner, repo-deps and Python validations ran together, consistent with the os skill's backlogged-`syspolicyd` note. The stall did not recur in this cycle, so no blocked process could be sampled
                - a warm exec during a 60-binary first-exec burst took 0.01 s; a fresh copy of `/usr/bin/true` normally starts in 0.02–0.12 s
        - repair (boundary, not test logic): `scripts/exec-preflight.sh`, run on macOS hosts by a new nextest setup script `exec-preflight` (`.config/nextest.toml`, `filter = 'all()'`, every profile inherits it). It runs after build and listing and before the first test, starts a fresh binary copy and a freshly written script, and:
                - reports a start ≥ 2 s as a `syspolicyd` backlog, so a slow test in that run is read in context
                - writes a `sample` of each still-waiting probe after 5 s to `target/exec-stall/` (the "capture a blocked process" the review asked for)
                - past 60 s, refuses the run before any test starts, with that diagnosis
                - test assertions, deadlines, retries and timeouts are unchanged; non-macOS hosts and checkouts without the script run no probe
        - verification of the repair:
                - shellcheck clean; healthy probe 0.136–0.273 s (`SETUP PASS` in default, `ci` and `local-evidence` profiles)
                - stalled-probe copy (probe replaced by `sleep N`, bound 8 s): 0 s → silent, exit 0; 3 s → notice, exit 0; 6 s → notice + sample file, exit 0; 20 s → refusal + sample, exit 1
                - under nextest with the stalled copy swapped in temporarily (then restored, `cmp` identical): `SETUP FAIL`, "Cancelling due to setup script failure", 0 tests run, diagnosis printed (`capture-stderr = false`)
                - JUnit consumers treat `@setup-script:` suites differently: `completion.py`, `public_proof.rs` and `slow-tests.rs` skip them, while local staged counts include them. Review correction (2026-11-27): public payload validation reads projected reports against unchanged observation counts, so setup-bearing Cargo hook submissions are refused. The earlier conclusion that this handoff needed no change was incorrect; see R4-F1.
        - Python `MaintenanceRoutingTests` (R3-F1.10–.18): class setup is about 4.9 s (`cargo build` no-op 0.5 s, `cargo metadata`, three 0.11 s planner runs, module import), so a single test timed as a whole process reads about 5.5 s; that is the review's 5.559 s "alone" figure, not the test. Per-test timings: 0.73–1.21 s at load 4–19
        - discovered while running the full `test_ci_local` suite: four `WorkflowScopeStepTests` SLOW (6.9–7.6 s in the suite at load ~10–15; 7.7–8.4 s alone at load ~5). Already recorded by `2026-11-06-rust-ci-planner` as debug-planner status walks. `sample` of the debug planner: about half its samples are the unoptimized `sha1dc` checksum of the index file on each gix index open
                - repair: `[profile.dev.package.sha1dc] opt-level = 3` in the workspace `Cargo.toml` (precedent: the existing `profile.test.package.*` overrides); one-time rebuild of gix dependents
                - result: about 1 s saved per test (still 6.7–7.3 s) for a 10.5-minute one-time rebuild of every gix dependent; reverted, `Cargo.toml` identical to HEAD
                - not changed: `resolve`'s second walk is the deliberate recheck that refuses a claim when the checkout changed during selection; removing it, or skipping the index checksum (`index.skipHash`), changes the planner's checkout-trust boundary and is not a proportionate repair for a debug-only test cost
        - sibling: `scripts/ci/suite_runner.py` runs the same probe before a Python contract suite (the review's Python stall ran through it, outside nextest); a refusal starts no suite and writes no counts
        - docs: `.claude/skills/os/macos.md` backlog section now records that nextest's listing absorbs test-binary first-exec cost, and describes the preflight and its sample files
- work completed for 'R3-F1: L1 validation stalls' at 06:36:08

### Completion Report

- outcome: **partial**; elapsed 52 minutes (05:43:41 → 06:36:08)
- parent findings: total 1 = fixed 0 + already fixed 0 + blocked 0 + unresolved 1 + disputed 0
        - child rows, corrected by Review 4: 11 fixed (R3-F1.1–.8, .10, .11, .S1), 8 clean (R3-F1.9, .12–.18), 4 unresolved (R3-F1.19–.22), 1 defective (R3-F1.S2, carried as R4-F1)
- verified repairs:
        - the review's defect class (a host-wide process-start stall charged to tests as 30 s timeouts with no diagnosis) is handled at the run boundary for nextest (`exec-preflight` setup script, every profile, macOS hosts) and for the Python runner (`suite_runner.py`). Test assertions, deadlines, timeouts and retries are unchanged
        - the initial validation path is demonstrated: the review recipe with freshly re-created test binaries under a 150-exec first-exec flood (353 passed, 13.7 s, none ≥ 5 s), and the final `just test` after a full relink (1368 passed, none ≥ 5 s)
        - the review's original stall did not recur during this cycle, so no blocked process from it was sampled; the sampling path itself is verified with a stalled probe
- open rows:
        - R3-F1.19–.22: four `WorkflowScopeStepTests` take 6.7–8.4 s with the debug planner (two scope-step runs per test, each with three gix status walks over a 27,900-file checkout); under 5 s with the release planner CI uses. They predate this fix and were recorded by `2026-11-06-rust-ci-planner`. Next action: remove a redundant index open per walk in `ci-planner`'s `checkout_departure` / sniff `changed_paths` (both open and checksum the same index), or give the class one shared step run where two runs only compare plans; measure each alone at ≤ 5 s
- changed files this cycle:
        - `scripts/exec-preflight.sh` (new), `.config/nextest.toml` (`exec-preflight` setup script) — R3-F1.1–.9
        - `scripts/ci/suite_runner.py`, `scripts/ci/test_companion_suites.py` — R3-F1.10–.11, R3-F1.S1
        - `.claude/skills/os/macos.md` — documentation of the rule
- final verification (macOS, final tree):
        - evidence-client `just test`: 1368 passed, none ≥ 5 s, `SETUP PASS 0.281s`; `just lint` clean (R3-F1.1–.9)
        - review recipe in `evidence-client/`: 353 passed in four runs, none ≥ 5 s (R3-F1.1–.9)
        - root `just test repo-deps`: 1178 passed, none ≥ 5 s, with the setup suite in its JUnit (R3-F1.S2)
        - `python3 scripts/ci/suite_runner.py` for `test_companion_suites` 22 passed, `test_completion` 90 passed, `test_hosted_observations` 59 passed, `test_ci_local` 157 passed with four SLOW (R3-F1.19–.22, open)
        - `MaintenanceRoutingTests`: 9 passed, 0.73–1.21 s each (R3-F1.10–.18)
        - shellcheck clean on `scripts/exec-preflight.sh`; stalled-probe branch checks as listed above
        - no cross-OS run: the probe exits 0 off macOS and the setup script is limited to macOS hosts
- not done: no `cargo fmt`, no commit

### Review correction — 2026-11-27 (Review 4)

The claim that every JUnit consumer was clean was false. The Rust receipt counter includes a successful setup script as one test; public JUnit projection removes that suite without updating the public receipt's counts. I added the setup-suite shape emitted by nextest to the existing hook fixture and ran it through the public recording, projection, capture, and inbox APIs. All four mixed variants (active/legacy, whole-tier/narrowed) failed with `the observation counts do not match the public reports`; ordinary active and legacy projections retained 83 tests beside reports containing 82. Both companion-only controls passed. The temporary diagnostic source was restored exactly. The ledger and completion inventory above now distinguish this defective handoff from the verified startup-preflight wiring. This correction does not invalidate the recorded package-test outcomes; those tests did not exercise setup-bearing publication.

## Implementation of Review Findings #4

> **started at:** 2026-11-27T06:48:49-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/review-4.md'
- this is iteration 4 of the review-to-implement cycle 
- the review's `implemented` flag was already `false`; it stays `false` until the cycle completes
- the review lists no `human_in_the_loop` items and no blocked findings
- host: 10-core Apple M1 Max; load at start 4.73 / 7.66 / 8.17

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R3-F1 | L1 validation stalls across Rust and maintenance-routing checks | fixed | every child fixed or clean; final `suite_runner.py test_ci_local`: 159 OK in 149.9 s, 0 SLOW (load 16.49 at start) |
| R3-F1.19 | `WorkflowScopeStepTests.test_a_scoped_request_overlays_its_blocking_evidence_even_when_empty` ≤ 5 s alone and in suite, both assertions kept | fixed | split into push and recheck rows; push row reuses the class's shared push baseline (0.018 s), recheck row 3.307 s alone, both well under 5 s in the suite; final suite 0 SLOW |
| R3-F1.20 | `…test_a_recheck_is_planned_exactly_as_a_scoped_push_under_notes` same | fixed | reuses the shared `notes` push baseline, one fresh recheck run: 3.349 s alone, 3.417 s in suite; final suite 0 SLOW |
| R3-F1.21 | `…test_a_scoped_push_plans_every_push_environment_without_a_diff` same | fixed | split into `_under_notes`/`_while_paused` rows over the shared push baselines: 0.018 s each alone and in suite |
| R3-F1.22 | `…test_a_recheck_is_planned_exactly_as_a_scoped_push_while_paused` same | fixed | reuses the shared `paused` push baseline: 3.102 s alone, 3.064 s in suite |
| R3-F1.C | the other 19 `WorkflowScopeStepTests` and the rest of `test_ci_local` stay < 5 s (control) | clean | other 19 class tests 2.27–3.68 s; three double-`select` receipt tests now select once (3.02–3.65 s); slowest outside the class 3.338 s; class setup 5.7 → 12.1–13.6 s (two shared push runs), class total 108 → 82 s |
| R4-F1 | Setup-script counts make passing hook submissions fail public validation | fixed | every child fixed or clean; evidence-client `just test` 1378 passed, none ≥ 5 s; `just lint` clean |
| R4-F1.1 | staged counter → `project_hook`: public receipt counts equal its projected report | fixed | `project_hook` recounts each projected cell from its published bytes with `staged::PublicCounts`, the tally the inbox validator now also uses; private staged counter semantics unchanged and documented |
| R4-F1.2 | ordinary active (v13) Cargo-only hook cell with setup suite: matching public counts | fixed | `a_hook_recorded_cargo_cell_with_a_setup_suite_counts_its_public_report`: private 83, public 82, admitted, qualifies, ingests |
| R4-F1.3 | ordinary legacy (v12) Cargo-only hook cell: matching counts, no invented active proof | fixed | `a_legacy_hook_recorded_cargo_cell_with_a_setup_suite_counts_its_public_report`; helper asserts no attempt proofs |
| R4-F1.4 | active mixed whole-tier hook: submits and qualifies 84 tests/cases | fixed | `a_hook_recorded_mixed_cell_with_a_setup_suite_counts_its_public_reports`: private 85, public 84, admitted and qualified |
| R4-F1.5 | active mixed narrowed hook: same, exact filter retained | fixed | `a_hook_recorded_narrowed_mixed_cell_with_a_setup_suite_counts_its_public_reports`; filter asserted on the observation |
| R4-F1.6 | legacy mixed whole-tier hook: same under legacy binding | fixed | `a_legacy_hook_recorded_mixed_cell_with_a_setup_suite_counts_its_public_reports` |
| R4-F1.7 | legacy mixed narrowed hook: same, filter retained | fixed | `a_legacy_hook_recorded_narrowed_mixed_cell_with_a_setup_suite_counts_its_public_reports` |
| R4-F1.8 | companion-only active and legacy hooks (control) | clean | companion-only cells keep their copied counts; both existing active/legacy controls pass unchanged |
| R4-F1.9 | adapter → capture → inbox preparation/read-back/ingestion keep strict `payload::validate` | clean | adapter and capture forward counts without reading them; both inbox entry points keep strict `payload::validate`, now sharing `PublicCounts`; adapter's `cargo_reports` read is guarded by `validate_receipt` first |
| R4-F1.10 | Python staged counter `local_evidence.junit_counts` coherent with Rust | clean | Python counter feeds private receipts only (public projection is Rust's); docstring states original-report semantics; `test_local_evidence` 21 OK |
| R4-F1.11 | hosted emitter count/report agreement (control) | clean | hosted `receipt_cell` counts and cites the same original bytes and never projects |
| R4-F1.12 | completion, slow-test, failure-report readers exclude setup (control) | clean | `completion.py`, `scripts/slow-tests.rs`, `failure_reports/junit.rs` each exclude `@setup-script:` explicitly; `test_completion` 90 OK |
| R3-F1.S3 | (discovered) a test that calls `real_planner()` in its body is charged the one-time planner `cargo build` (`ArchiveGuardLocalExecutionTests.test_a_guard_only_lint_cell_is_not_reusable` SLOW 138.6 s after the R4-F1 change rebuilt `ci-planner`); siblings `SelectedInterpreterTests`, `EmptyMatrixGuardTests`, `test_post_merge_report.ReplayFixtureTests` | fixed | `real_planner.warm()` builds in `setUpClass` (skip-tolerant); forced rebuild (`touch ci-planner/lib/src/lib.rs`): class wall 36.3 s, slowest test 1.18 s; final suites 0 SLOW; `test_resolved_plan`, `test_cross_check`, `test_evidence_reuse`, `test_completion`/`test_ci_local` rollup builds already in `setUpClass` (clean) |
| R4-F1.S1 | (discovered) `project_hook` read `cargo_reports` with `unwrap_or_default` + `filter_map(as_str)`, so a wrong-type field read as empty and a wrong-type element was dropped | fixed | `cargo_reports(cell, index)`: absent → none (existing companion-only exception); non-array, empty, non-string or blank element → located `InvalidInput`; `a_hook_projection_refuses_cargo_reports_that_are_not_a_list_of_report_paths` with the recount test as control |
| R4-F1.S2 | (sibling) rig/cross-check receipt in `cli/src/producers.rs` | clean | it projects JUnit first and builds `rig_receipt` from the projected report, so counts describe the published report |
| R4-F1.S3 | (sibling) failing names drift the same way (a failing setup suite named in `failed_tests` but absent from public reports) | fixed | `recounted` rewrites `failed_tests`/`failure_detail_truncated` from public reports; a failing cell whose only failure was the dropped setup suite is refused (falls back to private proof, as other projection errors do) rather than published as `fail` with no failing test; `a_hook_projection_names_only_public_failures` |

### Progress

- starting the work on 'R3-F1: L1 validation stalls (R3-F1.19–.22)' at 06:49:48
        - defect class: workflow contract tests repeat expensive full-checkout planning within one timed test, exceeding the L1 budget. Each `WorkflowScopeStepTests.run_step` runs the scope job's shell and the real debug `ci-planner` over a 28,046-file hosted checkout (about 3.5–4 s); R3-F1.19 and .21 looped over two rows and R3-F1.20 and .22 compared two runs, so each made two runs
        - profile of one `run_step` (push, `notes`; load 6.83 / 7.88 / 8.22): 4.0–4.7 s in total. Fixture: `fixture_repository` 0.03 s; the three seed `workspace_commit`s 0.43 s; `check_out` 0.12 s; `StepRun` (one `project`) 0.11 s; scratch check 0.01 s. Steps 0–2: 0.09 s. Scope step: 3.2–3.9 s, of which planner `context` 0.6–1.2 s, `resolve` 1.5–1.6 s, `apply` 0.13 s; the rest is trampolines, `local_evidence.py verify` (0.09 s), and the step's own `jq` calls
                - `sample` of the debug `resolve`: its two `checkout_departure` walks (in `committed_facts` and the `recheck_checkout` integrity recheck) are about 770 of 1,061 main-thread samples; selection about 250. Each departure reads the 4.2 MB index twice on two gix handles, once in `checkout_departure` and once in sniff's `GitRepo::changed_paths` (`configure_cache`), about 88 samples each, mostly debug `sha1dc`. The second read is redundant, about 0.3 s per run over three departures
                - not changed: removing that read needs a new public sniff seam that hands `changed_paths` an opened gix handle, a cross-area API change for a debug-only cost of about 0.3 s per run. The fixture repair below leaves at least 1.3 s of margin without it. The integrity recheck is unchanged
        - repair, all in `scripts/ci/test_ci_local.py`:
                - each row is its own test. R3-F1.19 is `test_a_scoped_push_overlays_its_blocking_evidence_even_when_empty` and `test_a_recheck_overlays_its_blocking_evidence_even_when_empty`, which share `assert_overlays_empty_blocking_evidence`. R3-F1.21 is `test_a_scoped_push_plans_every_push_environment_without_a_diff_under_notes` and `..._while_paused`, which share `assert_scoped_push_plans_every_push_environment`. These are explicit methods, not generated from a table, so no coverage guard is needed. Every assertion, row, and push/recheck comparison is kept
                - `scoped_run(event, mode, authority)` memoizes each evidence-free scoped request once per class and hands each caller a `deepcopy`. A `StepRun` reads every file when it is built, so it is immutable once made. A failed run is stored and raised to every test that asks for it, so it is never retried. `setUpClass` makes the two push baselines (`notes`, `paused`). R3-F1.20 and .22 reuse them and make only their own recheck run, while the push rows of R3-F1.19 and .21 reuse them as well. The `recheck`/`notes` run is shared by R3-F1.19's recheck row and R3-F1.20, and whichever runs first pays for it
                - the seeds `seed_commits` and `seed_deletion_and_rename` are `functools.cache`d once per process, because the commit objects are immutable and the snapshot is already cached once per process. This removes about 0.43 s of `workspace_commit` per run, and `check_out` to an unchanged head becomes a no-op. `planned_plan` (the receipt fixture's `select --repo ROOT`) is cached per `(base, head)`, so a test that publishes two receipts selects once. The class docstring and the re-check comparison's comment about "each run has its own fixture history" were updated to match
        - measurements (per test, setup/teardown included, class setup excluded; `TimedResult`). Before: whole class alone (load 4.80 / 5.96 / 7.24): class setup 5.686 s; R3-F1.19 7.638 s, .20 7.417 s, .21 7.116 s, .22 6.870 s, all SLOW; slowest other 4.382 s; class 108.0 s
                - after, whole class alone (load 3.20 / 4.89 / 6.57): 25 pass; class setup 13.139 s; slowest 3.654 s; class 82.4 s
                - after, each alone in its own process (load 7.10 → 5.51 / ~6.2 / ~6.9): R3-F1.19 push row 0.018 s, recheck row 3.307 s; R3-F1.20 3.349 s; R3-F1.21 `notes` 0.018 s, `paused` 0.018 s; R3-F1.22 3.102 s; class setup 12.957–13.570 s
                - after, full `test_ci_local` through `suite_runner` (run 1: load 9.49 / 7.16 / 7.18 → 8.29 / 7.32 / 7.20): 159 tests OK in 150.0 s, no SLOW line
                - after, full suite run 2 through the same `suite_runner.main` with a wrapper that records durations (load 9.86 / 7.72 / 7.35 → 12.89 / 8.66 / 7.71): 159 OK in 147.0 s, 0 SLOW. `WorkflowScopeStepTests` class setup 12.116 s. R3-F1.19 0.018 s and 0.017 s; .20 3.417 s; .21 0.017 s and 0.017 s; .22 3.064 s; slowest test in the suite 3.677 s (`test_a_scoped_requests_qualifying_failure_reaches_the_overlay_as_blocking`)
                - class setup grew by about 6.5 s, the two shared push runs. The class's total work fell from 108 s to 82 s, and the suite went from about 180 s (Review 4) to 147 s
        - sweep: every `WorkflowScopeStepTests` method now makes at most one fresh `run_step`. The other 19 make one each and take 2.27–3.68 s in the suite. The three that published two receipts (`test_passing_cells_are_reused_and_failing_cells_are_retained`, `test_a_pull_request_passes_no_blocking_evidence`, `test_dispatch_ignores_published_validation_outcomes`) were the class's other instance of the pattern, two `select`s over the workspace in one test. They were under budget (4.29, 4.38, and 3.70 s before) and now select once (3.63, 3.65, and 3.02 s)
                - outside this class, the methods with more than one runner call are `test_a_standalone_run_is_labeled_smoke_and_a_hook_run_is_not` (1.675 s), `test_platform_fallback_retains_policy_when_sniff_fails` (0.206 s), `test_plan_finds_a_record_in_the_default_store_without_the_variable` (0.541 s), and `test_a_fresh_worktree_is_installed_once_before_its_node_suites_run` (0.233 s). They use stub planners and are clean. The slowest test outside this class is `EmptyMatrixGuardTests.test_a_documentation_only_plan_skips_both_matrix_jobs`, at 3.338 s, which builds the class's shared `plans()` once and is clean
        - note (orchestrator): not an open row of this finding. `features/2026-11-06-rust-ci-planner/deployment/cutover.patch` and `rollback.patch` are generated from the working tree (`export-patches.sh`) and still contain the old test names. Re-export them before that rehearsal; that feature owns them, so they were not regenerated here; its `rehearse.sh` checks `trees.env` against the working tree and fails a stale export at step e, and earlier cycles of this fix had already changed the tree after the last export
- work completed for 'R3-F1: L1 validation stalls (R3-F1.19–.22)' at 07:09:01
- starting the work on 'R4-F1: Setup-script counts make passing hook submissions fail public validation' at 07:09:01
        - defect class: projecting away non-test report entries leaves observation totals describing the original report rather than the published report. `staged::junit_counts` (and Python's `local_evidence.junit_counts`) count every `testsuite`, including nextest's `@setup-script:exec-preflight` suite (`tests="1"`, now in every macOS run); `project_public_junit` drops setup suites, but `project_hook` kept the receipt cells' original counts, so the inbox's strict check refused passing hook proof (Cargo 83 vs 82, mixed 85 vs 84)
        - repair (the review's smaller one, at public hook projection; no change to the inbox check, report format, or private receipts):
                - `staged::PublicCounts` is now the one tally of public reports: `add_junit` (over `junit_counts`), `add_cases` (case results), `failing()` (sorted, truncated to `FAILURE_DETAIL_LIMIT`, with the truncation flag). `inbox::payload`'s observation validation uses it in place of its inline sums, with the same semantics
                - `public_staging::project_hook` recounts every projected cell from the bytes it publishes: `counts`, `failed_tests`, and `failure_detail_truncated` are rewritten (`recounted`). A mixed cell's cases count once, read with `read_case_listing(..).read_results(..)`, the reader the validator uses; a mixed cell without its case listing is refused (the inbox would refuse it anyway). Companion-only cells keep their copied counts
                - a failing cell whose public reports name no failing test (only the dropped setup suite failed) is refused by `project_hook` with a located `InvalidInput`, so the producer falls back to private proof (`producers.rs` prints why); rewriting it would have produced a `fail`/`complete` receipt with no failing test, which `validate_receipt` refuses and which would have failed the whole `record-cells` run
                - R4-F1.S1: `cargo_reports` is read by `cargo_reports(cell, index)`: absent is no nextest report (the existing companion-only exception); a non-array, an empty array, or a non-string/blank element is a located refusal (`/cells/{i}/cargo_reports[/{j}]`), matching `validate_receipt`'s `cargo_reports_problems`
                - comments: `junit_counts` (Rust) and `local_evidence.junit_counts` (Python docstring only) now state they count the original report and that public projection recounts; `project_hook`'s doc gains the recount contract and an `# Errors` section. Docs: `evidence-client/docs/recording.md` (projection recount, a counts table, the refusals) and `inbox.md` (counts are of the cited public reports)
        - sweep (dispositions):
                - R4-F1.1 Rust staged counter → hook projection: fixed at projection; the staged counter keeps original-report semantics, documented
                - R4-F1.2/.3 ordinary Cargo hook cells (active v13, legacy v12): fixed; new `Shape::Cargo` in the end-to-end helper
                - R4-F1.4–.7 mixed whole-tier/narrowed, active/legacy: fixed; 84 public tests/cases, filter retained
                - R4-F1.8 companion-only active/legacy: clean, unchanged; existing controls pass
                - R4-F1.9 adapter → capture → inbox: clean; the adapter and capture forward counts unchanged (capture never reads counts), and both inbox entry points keep the strict `payload::validate`, now sharing `PublicCounts` with the producer. The adapter's own `cargo_reports` `filter_map` is clean by invariant: `adapt_receipt_with` runs `validate_receipt` first, which refuses a malformed `cargo_reports`
                - R4-F1.10 Python mirror: clean, unchanged semantics (it records private receipts only; public projection is Rust's); docstring updated
                - R4-F1.11 hosted emitter (`lib/src/hosted.rs`): clean; it counts and cites the same original bytes and never projects
                - R4-F1.S2 rig/cross-check receipt (`cli/src/producers.rs`, `publish-receipt --kind rig`): clean; it projects the JUnit first and builds `rig_receipt` from the projected report path, so counts describe the published report
                - R4-F1.12 completion (`completion.py`), slow-test log (`scripts/slow-tests.rs`), failure reports (`failure_reports/junit.rs`): clean; each excludes `@setup-script:` explicitly
        - tests (all in `evidence-client/lib/tests/l1/inbox.rs`, `inbox::maintenance`, consolidated `l1` binary): `queue_report(setup)` adds the setup suite (nextest's shape, root `tests="83"`) to the shipped 82-test fixture; `hook_submission` gains `Shape::Cargo` and a `setup` parameter; new end-to-end tests (record → project → adapt → capture → prepare/validate → qualify → ingest): `a_hook_recorded_cargo_cell_is_admitted_and_qualifies_on_its_environment` (control), `a_hook_recorded_cargo_cell_with_a_setup_suite_counts_its_public_report` (.2), `a_legacy_hook_recorded_cargo_cell_with_a_setup_suite_counts_its_public_report` (.3), `a_hook_recorded_mixed_cell_with_a_setup_suite_counts_its_public_reports` (.4), `a_hook_recorded_narrowed_mixed_cell_with_a_setup_suite_counts_its_public_reports` (.5), `a_legacy_hook_recorded_mixed_cell_with_a_setup_suite_counts_its_public_reports` (.6), `a_legacy_hook_recorded_narrowed_mixed_cell_with_a_setup_suite_counts_its_public_reports` (.7); projection-level: `a_hook_projection_recounts_a_mixed_cell_from_its_public_reports`, `a_hook_projection_refuses_cargo_reports_that_are_not_a_list_of_report_paths` (S1: wrong-type field, wrong-type element, empty list; control is the recount test), `a_hook_projection_names_only_public_failures` (failing setup only → refused; failing test plus failing setup → only the test named, counts 82/81/1)
        - commands (from `evidence-client/`, load ~9–10):
                - `just test hook_recorded hook_projection`: 17 passed, 1363 skipped; none ≥5 s (slowest 1.518 s)
                - `just test capture inbox hosted execution qualification recording lifecycle attempt_proof plan_generations maintenance`: 363 passed, 1017 skipped; "L1 run recorded: 363 test(s), none at or above 5.0s"; slowest 1.992 s
                - `just lint`: exit 0 (both packages)
                - from the repo root, `python3 scripts/ci/suite_runner.py test_local_evidence`: 21 tests OK
                - not re-run: the new tests against the pre-repair code; the review's diagnostic already showed the same fixture refused there ("the observation counts do not match the public reports"), and the new assertions on public counts of 82/84 would fail on the retained 83/85
- work completed for 'R4-F1: Setup-script counts make passing hook submissions fail public validation' at 07:36:10
- starting the work on 'phase verification and R3-F1.S3 (in-test planner build)' at 07:37:00
        - orchestrator review of R4-F1: read `project_hook`, `recounted`, `cargo_reports`, and `PublicCounts`; the producer and the inbox validator now count public reports with the same code, and the strict equality check is unchanged
        - evidence-client `just test` (load 13.63 at start): 1378 passed, 2 skipped, "none at or above 5.0s"; `just lint` exit 0; `just check-tier-coverage evidence-client`: 0 stranded
        - first full `suite_runner.py test_ci_local`: 159 OK, but `ArchiveGuardLocalExecutionTests.test_a_guard_only_lint_cell_is_not_reusable` SLOW at 138.573 s
                - cause: `ci-planner` depends on `evidence-client`, so the R4-F1 change made the debug planner stale; that test calls `real_planner()` in its body, and the first call in a process runs `cargo build`, so the build was charged to the test
                - defect class: a one-time fixture build is charged to whichever test first asks for it. Siblings with in-test or lazy `real_planner()` calls: `SelectedInterpreterTests` (fed recipe runs), `EmptyMatrixGuardTests.plans()`, `test_post_merge_report.ReplayFixtureTests`. `test_resolved_plan`, `test_cross_check`, `test_evidence_reuse`, `MaintenanceRoutingTests`, `WorkflowScopeStepTests` and both `ci-rollup` builds already build in `setUpClass` (clean)
                - repair: `scripts/ci/real_planner.py` gains `warm(enforced_by=…)`, which builds the planner in `setUpClass` and swallows only `unittest.SkipTest`, so the class's tests that need no planner still run on a Cargo-less host and a required-Cargo host still fails loudly; the four classes call it from `setUpClass`
                - verification: forced a planner rebuild (`touch ci-planner/lib/src/lib.rs`, mtime only), then ran `ArchiveGuardLocalExecutionTests` alone: 11 OK, class wall 36.3 s (the rebuild), slowest test 1.184 s; `EmptyMatrixGuardTests` 5 OK, slowest 3.335 s
        - final Python suites, run one after another from the repo root:
                - `test_ci_local`: 159 OK in 149.859 s, 0 SLOW (load 16.49 / 9.98 / 9.35 at start)
                - `test_post_merge_report`: 84 OK, 0 SLOW; `test_local_evidence`: 21 OK; `test_companion_suites`: 22 OK; `test_completion`: 90 OK, 0 SLOW
        - `ci-planner` (dependent of the changed `evidence-client` lib): `just test` 810 passed, none ≥ 5 s; `just lint` exit 0
        - `just slow-tests fresh`: exit 0
        - cross-OS: not run. The R4-F1 change is JSON/XML counting with no path, process or platform code; the Python changes are test-fixture sharing. Neither carries notable cross-OS risk; CI covers the other environments
- work completed for 'phase verification and R3-F1.S3 (in-test planner build)' at 07:56:34

### Completion Report

- outcome: **complete**; elapsed 67 minutes (06:48:49 → 07:56:34)
- parent findings: total 2 = fixed 2 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
        - R3-F1 fixed: R3-F1.19–.22 and the new R3-F1.S3 fixed, R3-F1.C clean
        - R4-F1 fixed: R4-F1.1–.7 and the new .S1 and .S3 fixed; .8–.12 and .S2 clean
- verified repairs:
        - R3-F1: the four `WorkflowScopeStepTests` now make at most one fresh scope-step run each. Independent rows became separate tests, and the two push baselines are made once per class and shared as deep copies; a failed shared run is re-raised, never retried. Every assertion, row, comparison and the planner's integrity recheck is kept. Class setup grows from 5.7 s to about 13 s, while the class as a whole drops from 108 s to 82 s
        - R3-F1.S3: the planner build is fixture work in `setUpClass` (`real_planner.warm`), never charged to a timed test
        - R4-F1: public hook receipts count exactly the reports they publish, through the same `PublicCounts` tally the inbox validates with. A setup-bearing hook submission is admitted, qualifies and ingests for Cargo-only and mixed cells, active and legacy, whole-tier and narrowed. A malformed `cargo_reports` is a located refusal
- decisions (ledger only; none needs the author):
        - the review's smaller repair (recount at projection) was chosen over excluding setup suites in both staged counters; private receipts keep original-report counts, and the comments say so
        - a failing hook cell whose only failure was the dropped setup suite is refused at projection and falls back to private proof. Publishing it would have produced a `fail` receipt naming no failing test, which `validate_receipt` refuses. Before this cycle the inbox refused it anyway
- open rows: none
- note: `features/2026-11-06-rust-ci-planner/deployment/{cutover,rollback}.patch` are working-tree exports owned by that feature and need a re-export before its rehearsal, which detects a stale export. This was already true after earlier cycles of this fix
- changed files this cycle:
        - `scripts/ci/test_ci_local.py`: R3-F1.19–.22, R3-F1.C, R3-F1.S3
        - `scripts/ci/real_planner.py`, `scripts/ci/test_post_merge_report.py`: R3-F1.S3
        - `evidence-client/lib/src/recording/staged.rs`, `evidence-client/lib/src/recording/public_staging.rs`, `evidence-client/lib/src/inbox/payload.rs`: R4-F1.1–.7, .S1, .S3
        - `evidence-client/lib/tests/l1/inbox.rs`: R4-F1 tests
        - `evidence-client/docs/recording.md`, `evidence-client/docs/inbox.md`, `scripts/ci/local_evidence.py` (docstring only): R4-F1.1, .10
- final verification (macOS, final tree):
        - `evidence-client`: `just test` 1378 passed, none ≥ 5 s; `just lint` clean; tier coverage 0 stranded (R4-F1)
        - review recipe in `evidence-client/`: 363 passed, none ≥ 5 s (R4-F1, R3-F1.1–.9 regression)
        - `ci-planner`: `just test` 810 passed, none ≥ 5 s; `just lint` clean (dependent of R4-F1)
        - `suite_runner.py`: `test_ci_local` 159 OK, 0 SLOW; `test_post_merge_report` 84 OK; `test_local_evidence` 21 OK; `test_companion_suites` 22 OK; `test_completion` 90 OK (R3-F1, R3-F1.S3, R4-F1.10/.12)
        - `just slow-tests fresh`: exit 0
- not done: no `cargo fmt`, no commit, no lifecycle move
