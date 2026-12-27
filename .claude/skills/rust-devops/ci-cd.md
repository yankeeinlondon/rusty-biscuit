# CI/CD and Releases in Rusty Biscuit

This page records the non-obvious decisions an agent needs before changing the
repository's CI, pre-push hook, or release automation. The live authorities are
`docs/topics/ci-cd.md`, `docs/releases.md`, `.github/ci/README.md`, package
`[package.metadata.ci]`, and `.github/ci/environments.json`.

## The jobs of `ci.yml`

`ci.yml` defines exactly 13 top-level jobs and a contract test pins the set:
`validation`, `promote`, `scope`, `release-guard`, `preflight`, `build`, `area-ci`,
`area-drift`, `permission-scope`, `ci-gate`, `publish-observations`,
`ci-reporting`, and `post-merge-record`. `ci-gate` folds `validation`,
`scope`, `preflight`, `build`, `area-ci`, `area-drift`,
`permission-scope`, and `release-guard`. Promotion (R2 path) and observation
publication (Git-note path) are outside the gate but can fail the run.
`ci-reporting` and `post-merge-record` (a scoped request's run record) are
advisory and carry `continue-on-error: true`.

**The post-merge queue.** Pushes to `main` and a main `recheck` dispatch share the
concurrency group `ci-post-merge` with `cancel-in-progress: false` (pull
requests still cancel superseded runs on `ci-<ref>`). `validation` (`Admit
CI request`) admits one head, re-reading `main`'s tip when a queued run
starts and uploading `ci-admission-<attempt>` before the full checkout, and
`promote` and `scope` check out what it admitted. The evidence authority
(`scripts/ci/evidence_client.py authority`: `notes`, `paused`, `r2`) is read
once in `validation`. Under `r2` the order is promote (`evidence-client
promote`; a push and a re-check alike first run `hosted ingest --recent 20`),
anchors read (`evidence-client anchors read --event push`), plan, fan-out; certification and
release run afterwards in `evidence-ingest.yml`, because a certification needs
the run's own evidence in the bucket: its `ingest` writes a pull-request run to
`prs/<n>/` and a `main` push or dispatch run (or a historical schedule run)
to `main/` (head
verified as `main`'s history; the checkout has `fetch-depth: 0`). Under `notes` the frozen path is
reduced to the per-cell note verifier and `publish-observations`; a scoped
request plans every push environment in full (`policy-uncertified`). Under `paused` nothing is reused
or published and a post-merge run plans in full. The writer credential is reached
only through the `evidence-operator` GitHub Environment (default branch only);
`docs/cicd/evidence-ingestion.md` is the record. Protected cutover admission
and the immutable receipt chain live in `evidence-cutover.yml`. Follow the
[cutover runbook](../../../evidence-client/docs/cutover.md) and
[bootstrap order](../../../evidence-client/docs/installation.md).

**Cadence and recovery.** `ci.yml` has no schedule trigger; the former nightly
is retired, and its durations say nothing about a scoped post-merge run. A
scoped request (a push, or a main dispatch in the default `mode: recheck`)
plans every environment but macOS from current evidence. Under `notes` alone, a
push omits Linux when `reuse_validation.py check` finds its pull request's
successful run on the same tree and base and the previous merge's run finished
(`--proven-event pull_request` beside `--full-recovery-anchors`). The run
receipt (`ci-validation-v2-…`, `docs/topics/ci-cd.md`) lists the packages whose
Linux work that run did only in part, and the push restores them
(`--reduced-packages-file`); its `lint_packages` lists those it only lints on
Linux again (`--lint-packages-file`); a receipt or planner that refuses means Linux in
full. A scoped request carries coverage forward from each environment's R2
anchor, keeps a same-input qualifying failure as a `known-failure` cell
instead of executing it again, and ends with the advisory `post-merge-record`
(`ci-post-merge-record-<attempt>`), outside `ci-gate`. `mode: full` validates
any ref's full workspace on every environment with no reuse. Windows and
WSL2 failures after merge are fixed forward: read the push run on `main` and
its post-merge record. User-facing walk-through:
[`docs/cicd/evidence-ingestion.md`](../../../docs/cicd/evidence-ingestion.md).

- Recover with a scoped re-check at main's tip, `gh workflow run ci.yml
  --ref main -f mode=recheck`. A pending request the queue replaced needs no
  re-dispatch: the next push or re-check plans its changes.
- `ci-infra-retry.yml` reruns a scoped request's original admission job (so
  everything after it) only while the admitted head is still main's tip; a
  stale head dispatches nothing. Pull requests and full dispatches keep the
  failed-jobs rerun.
- `evidence-ingest.yml`'s protected `certify` job (`evidence-client anchors
  certify --run-id ID --attempt N`) evaluates each environment on its own,
  from the attempt's observed cells and durable evidence, never from
  `ci-gate`. A Windows failure does not hold back WSL2 or the reverse; a
  failed shared Linux archive build blocks the environment consuming it
  (WSL2); a cancelled attempt advances nothing; the notes path certifies
  nothing. Release is called only for a validated scoped request
  (`scoped_request=true`).
- For a scoped `main` run, `ingest` also stores the attempt's run records
  (`hosted ingest --source-receipt-out`, gated on the pin advertising
  `ci_run_record_receipt`), and the read-only `receipt` job (`always()`, no
  `evidence-operator`) publishes `ci-ingestion-source-<attempt>`. Repair a
  missing run record by dispatching `evidence-ingest.yml` on main with
  `expected-main`, `source_run_id`, and `source_attempt`.
- `os-failure-reports.yml` runs on every completed `Evidence ingestion`
  (`workflow_run`, any conclusion) and by dispatch (`preview`, `reconcile`,
  `resume`), always from main, in one never-cancelled concurrency group. It
  is outside `ci-gate`, schedules no tests, holds only `EVIDENCE_R2_READ_*`
  (its store refuses writes), and gets the report App token only after
  `failure-report check-publication` passes. Its decisions live in
  `evidence_client::failure_reports`; keep the workflow thin, keep any new
  event input out of `run:` scripts (the client validates
  `$GITHUB_EVENT_PATH`), and update `ci_workflow_contracts::os_failure_reports_*`
  with it. Delivery state is on `ci/report-state` (App-signed CAS commits);
  a report-only diff under `fixes/` selects no cells. Operator runbook:
  `docs/cicd/os-failure-reports.md`.

**No job owns a test suite on CI's behalf.** `preflight` is bootstrap
prerequisites only — checkout, `rustup show`, `just`, nextest, the
toolchain/tooling verification, the no-wrapper `cargo metadata` probe, and
`just check-canonical`. It runs no Python, Rust, or TypeScript suite, because a
suite there would be a second scheduler for work the plan already placed. Two
further jobs and one specialized Biscuit TUI workflow were deleted for the same
reason — each existed to run work a package cell now owns — and a contract test
fails if any of them reappears.

`preflight` and `area-ci` are matrix jobs carrying a **scalar** `if:` guard read
before matrix expansion (`preflight_os != '[]'`, `has_packages == 'true'`), so a
run that schedules nothing resolves both to `skipped` right after `scope`
instead of depending on GitHub's empty-matrix handling. Neither may declare a
`name:` containing a matrix expression — GitHub never evaluates the matrix
context for a job it skips, so such a label reaches the Checks tab as raw
expression text. `preflight` carries the literal `Verify build prerequisites`;
`area-ci` carries none, so its `area-ci (<area>)` prefix stays automatic.

## Affected scope

The Rust `ci-planner` (`ci-planner/`) is the canonical deterministic calculator
for local and hosted runs: the hook links it, local tools run
`scripts/ci/ci-planner.sh calc|carried`, and hosted jobs install the pinned
release (`.github/actions/setup-ci-planner`). It replaced the Python planner,
`scripts/ci/affected_scope.py`, which is retired. Its package policy is
deliberately narrow:

- **Hosted planning installs a pinned release.** The pin is
  `.github/ci/ci-planner-pin.json` (kind `ci_planner_pin`, generated and checked
  by `scripts/ci/ci_planner_pin.py`; validated by the action's `install.py`).
  The pin does **not exist yet**: it can only be generated from the first
  published planner release. Until `main` has the file, scope builds the
  planner from its own checkout with a warning, and promote and release
  publication fail at the setup step with `invalid pin … does not exist`. Once
  the file exists there is no build: a broken pin fails scope. A pin-only
  change selects `repo-deps`, the `.github/ci/`
  suite owner (`SUITE_OWNER_PREFIXES` in `ci-planner/lib/src/tables.rs`), so
  its suites run, including `test_setup_ci_planner.py` (the installer and
  generator contract). None of them reads the committed pin's bytes, so run
  `python3 scripts/ci/ci_planner_pin.py check` on it before pushing.
  The planner ships macOS and GNU Linux assets only; see the `os` skill for the
  Windows and WSL2 consequences. Operations, recovery, and pin updates:
  [`ci-planner/docs/operations.md`](../../../ci-planner/docs/operations.md) and
  [`ci-planner/docs/installation.md`](../../../ci-planner/docs/installation.md);
  reuse of published selections:
  [`ci-planner/docs/plan-reuse.md`](../../../ci-planner/docs/plan-reuse.md).

- **The frozen reference corpus guards its output.**
  `ci-planner/tests/fixtures/reference/` holds real pushes and synthetic
  requests with every input the planner read (files, listings, stats,
  `cargo metadata`, Git and `ci-build key` tapes, fixed verifier and guard
  answers, argv, policy date) and the plan and stdout the Python planner
  produced. `just reference-replay` (in `ci-planner/`) replays them through
  the Rust planner with no Git, Cargo, or network, and the Rust planner must
  reproduce the same bytes from the same records. `capture.py` and
  `harness.py` run the Python planner, so recapturing works only from a
  checkout that still has it. Stored inputs are minimized only where a replay
  proves the result unchanged.

- **Release mode plans what a release needs.** `--release-packages-file`
  takes `{"kind": "release_packages", "schema_version": 1, "packages": [...]}`,
  validated before any workspace read; it selects each candidate
  `release-plz.toml` enables (through `release_path.load_release_config`) as if
  its source changed, plans all four environments regardless of `events`,
  never mutates capabilities, and prints the resolved plan with
  `release_scope` (`packages`, `ineligible_packages`,
  `environments_without_cells`). Gaps stay in `policy_gaps`; unchanged
  consumers stay in `reverse_dependencies` and the owning check cell's
  `dependents`, never synthetic cells. It refuses every diff, event,
  evidence, constraint, and anchor input. `docs/cicd/release-planning.md`;
  fixture `evidence-client/tests/fixtures/release-plan/`.
- **Environments are scheduled by event.** Each
  record in `environments.json` names the GitHub events that schedule it; the
  planner takes `--event`, plans nothing (no cell, build, or preflight runner)
  for an environment the event does not schedule, and records it in the
  plan's `deferred_environments`. A pull request proves `ubuntu-latest` and
  `macos-latest` (the latter normally from the hook's local evidence); a push
  to `main` proves every environment but macOS (hosted macOS runners are not
  available, so macOS is proved only by the pull request's local evidence). A main `workflow_dispatch` defaults to
  `recheck` and shares the non-cancelling `ci-post-merge` queue with pushes.
  Admission reads main's tip when the job starts. An explicit `full`
  dispatch plans the selected revision in full. Under R2, protected
  preplanning ingests the inbox and promotes durable evidence. The canonical
  plan (version 14, or 15 when active) reads independent anchors and carries
  an unresolved verified failure as an omitted `known-failure` cell that
  still fails its audit; `ci-planner apply --blocking-evidence` records the typed
  failure or conflict (`blocking_evidence`) on the cell it governs.
  Missing or unusable anchors widen scope. Historical scheduled jobs can
  explain their audit context and grant no durable coverage. The bootstrap
  still verifies the exact successful push run as well as notes at its SHA.
  See `docs/cicd/evidence-ingestion.md` and `docs/cicd/schema-versions.md`.

- A package owning changed source receives lint, L1, and its declared higher
  tiers — and `check` when it declares `example` or `bench` targets or has
  unchanged direct reverse dependents. The L1 build already compiles the
  `lib`, `bin`, and `test` kinds, so a separate compile job exists for the
  kinds no test gate produces: one check cell on `CHECK_ENVIRONMENT`
  (`ubuntu-latest`, like lint), running `cargo check -p <pkg>` with explicit
  `--examples`/`--benches` selectors (`check_args`), never `--all-targets`.
  A plan that does not carry that environment lints and checks nowhere. The
  check cell is satisfied by the package's passing per-cell L1 receipt on the
  same environment (`check_evidence`), so a host that just built and tested
  the package there is not compile-checked again. The reused cell links that
  receipt with no test counts; a version-1 whole-environment note never
  satisfies it, and the cell that compiles unchanged dependents is never
  reusable. That dependents-only cell exists only when the event schedules
  `DEPENDENTS_ENVIRONMENT` (`ubuntu-latest`).
- `schema.validate_resolved_plan` refuses (`malformed-receipt:`) any cell
  naming an environment outside the plan's cell-bearing environments: one
  absent from `environments`, or one listed in `producing_environments`.
  `calculate_scope` runs that validation before returning, so the planner CLI
  exits nonzero and writes neither `--plan-out` nor stdout for such a plan.
  `_wsl-ci.yml` declares no archive selector at all — it takes one row and
  resolves that cell's build record from the plan through `cell_contract.py` —
  so a check selector has nowhere to
  leak into. Every cell records `target_kinds` and `compile_coverage_from`, and
  an archive-only environment names the runner that built its archive rather
  than claiming to have compiled anything.
- An unchanged direct reverse dependency is **reported by name** in the plan's
  `reverse_dependencies` and selected nowhere: no area, no job, no result cell.
  It used to receive a compile-check entry, which presented an untested area as
  a green top-level result (PR #76). Its seam is compiled inside the changed
  package's own `ubuntu-latest` check cell instead (Open Question 1, ruled
  Option B 2026-09-12): the package record's `dependent_seam` carries the
  sorted names and one `cargo check` string (`-p` per dependent plus the
  `--lib`/`--bins`/`--tests` selectors their declared kinds need), the cell's
  status records the names and which half failed, and the rollup renders
  "also compiled N dependent(s)" on the cell. A dependent that is itself
  selected, or gates nothing, is not compiled there; local `ci-local` runs
  execute no check cell. Neither ordinary dependencies nor transitive reverse
  dependencies are selected.
- `dependent_seam.native` carries the sorted Ubuntu prerequisites of the
  consumers' complete build closures. The projection's `dependents_native`
  reaches only the owning Ubuntu check, where setup combines it with the
  changed package's own requirements. Other jobs retain the original native
  map.
- Documentation, manifests, lockfiles, and Just recipes select no package jobs
  — unless compiled code reads the changed file. Then the tests that read it
  run, narrowed, on one environment; see
  [`docs/cicd/test-inputs.md`](../../../docs/cicd/test-inputs.md) and the
  lessons under "Scheduling by input, not by suffix" below. Another package's
  *source* is scanned the same way only for a package that lists it in
  `[package.metadata.ci.tests] source-inputs` (test-toolkit's kache suites
  declare the two `repo-deps` kache scripts they execute).
- **A Just file selects by recipe where something names recipes.** A test
  declared in `just-recipes` and the two owner triggers in
  `SUITE_OWNER_RECIPES` (`just/distribution.just`, `tools/test-audit/justfile`)
  run only when the recipe closure they name differs between base and head
  (`ci-planner/lib/src/inputs/recipes.rs`). Anything not comparable selects as
  before. Applies to plan generations 14 and 15. Rules:
  [`docs/cicd/test-inputs.md`](../../../docs/cicd/test-inputs.md#a-test-of-one-just-recipe-just-recipes).
- After changing selection, run `just example-replay` in `ci-planner/`: it plans
  a recorded 122-file change and fails on any cell that differs from its case.
- **A registered maintenance script selects its checks, not its owner.** A
  `.sh` file under a package directory is that package's source; registering
  it (a `MaintenanceSuite` in `ci-planner/lib/src/maintenance/<name>.rs`,
  listed in `maintenance::SUITES`, and claimed by name in the owner's
  `companion-suites`) removes it from directory ownership. Its exact
  `scripts` and `record_path` (old rename paths included) then plan only
  checks-only (`companions_only`) cells of the owner: one `lint` command and
  one `L1` gate that runs `<recipe> <case>` once per exact case ID, on the
  registered environments the event schedules — no build, Clippy, nextest,
  archive, dependents, or unrelated companions. `sweep` is the example:
  `bash -n` on Ubuntu, every case in `sweep.rs`'s `CASES` on Ubuntu, macOS, and WSL2, never Windows;
  a sweep-only pull request is 3 cells and 0 builds, a push 4. `sync-recipe`
  is the smallest: one Ubuntu `bash -n` cell and no cases. Owner source
  keeps full gates with the checks attached (one cell per key); a narrowed
  reader of the same key merges into the checks-only cell; a governed WSL2
  Cargo gap turns that L1 into checks-only with `cargo_gap`. A registration
  that applies to the snapshot (its `record_path` is there, or some package
  claims it) and is unclaimed, claimed by a non-owner, or claimed twice
  refuses every plan of that snapshot with `validate_suite_registry`'s
  located message (`policy::ownership_problems`, which judges ordinary
  companion claims the same way); a snapshot with
  neither predates it and plans the script broadly. A
  missing bound input (script deleted or renamed while its registration
  survives) refuses every plan of that snapshot by path, so retire the
  registration and the claim in the same change. Results live under
  `<stage>/companions/<gate>/<package>/` (`companions-expected.json` first,
  then `companions.json`); completion needs a `pass` for exactly every
  planned case. Rules, examples, and evidence:
  [registered maintenance scripts](../../../docs/cicd/test-inputs.md#registered-maintenance-scripts).
- A package not built yet declares `[package.metadata.ci.tests]
  unimplemented = "<why>"`. While a scan of its own source finds no test it
  gets no test cell (zero tests fail `completion-expected-empty`); the first
  test schedules it again and the plan's `unimplemented.tests_found: true`
  says the marker is stale. Never use it to silence a package that has
  tests, and never infer it: only declaring packages are scanned.
- CI's own inputs are the exception, because CI's own suites now have owners.
  The planner's suite registry (`ci-planner/lib/src/tables/suite_registry.json`)
  declares every suite's owner,
  canonical recipe, environment, and kind (`cargo`, `companion`, or
  `maintenance`, the last merged in from the compiled maintenance
  registrations);
  `SUITE_OWNER_PREFIXES` / `SUITE_OWNER_PATHS` map the inputs those suites read
  to that owner. `.github/ci/**` and `scripts/Cargo.toml` select `repo-deps`;
  `.github/workflows/**`, `tools/test-audit/**`, `pnpm-lock.yaml`,
  `pnpm-workspace.yaml`, and `tools/test-toolkit/Cargo.toml` select
  `test-toolkit`. `scripts/**` and `tools/test-toolkit/**` need no entry — they
  are those packages' own directories. One exact path selects both owners —
  `.github/ci/schemas/contract.json` — because a Rust test reads it as well
  as `test_schema.py`; the rest of that directory keeps the `.github/ci/**`
  selection, so the cross-language set stays a named list rather than a
  directory. The manifest entries are a deliberate
  two-path exception to the repository-wide "a manifest selects nothing" rule
  and are not generalized. A trigger selection is narrower than a source
  change: it reports no reverse dependencies and carries no dependent seam,
  because the changed path says nothing about the owner's public API.
- `workflow_dispatch` is the explicit full-workspace path. Do not turn an
  infrastructure edit or uncertainty into an implicit full run.

The scope job calculates once and emits **one** canonical resolved plan:
selected areas with a reason each, the packages contributing to each, and one
`{package, environment, gate}` cell per unit of work carrying its execution
(`execute`/`reuse`), origin, state, evidence, and governance.
`schema.validate_resolved_plan` is its contract and
`.github/ci/schemas/contract.json` is the field list Rust tooling asserts
against. Downstream jobs consume that document rather than rediscovering scope.
The planner's metadata read is registry-free (`cargo metadata --no-deps --offline`);
member edges come from `member_dependency_graph`, and nothing may read `resolve`. A new
input that needs the resolve needs its own decision (docs/topics/ci-cd.md, "How the
planner reads the workspace").
Package remains the stored identity everywhere; **area is a derived grouping**,
computed from the manifest directory with the same rule as
`sniff repo package-area` and kept honest by a drift contract rather than by a
committed mapping file.

`RESOLVED_PLAN_SCHEMA_VERSION` became **7** as the union of two lines of work
that each numbered themselves 5: the archive-path guard's scope (below; removed
again in versions 10 and 11) on `main`, and the
direct-cell-execution work, which reached 6 on its own branch. That is the
version-4 situation again, resolved the same way. Direct cell execution makes a
hosted job expand one matrix row per executing cell and answer every execution
question from the plan, so the document gained the plan-level
`skip_policy` snapshot of `.github/ci/ci-baseline.toml`, the area-level
`execution_path` (only `rows` is admitted — every area switched together,
and rollback is a revert, not a per-area allowlist), the per-cell `profile`
and `requires_node`, and the derived `rows` the matrices expand. The planner
refuses, before emitting anything, a row set over 256, an area's rows over
16 KB, or all areas' rows over 512 KB (they travel as one `area_rows` job
output); the `2026-09-19-direct-cell-execution` feature's `spikes/capacity.py`
re-measures full-workspace plans against those ceilings.

`scope.json` carries **no per-package environment list**: `matrix` and
`area_matrix` were retired in that feature's Phase 8. A package fact (gates,
test or check arguments, backends, runner tools) comes from the plan's
`packages[]`, and whether a cell runs comes from `cells[]`. `just ci-local`
reads `--plan-out`'s plan, and producers read `cell_contract.py`. Do not
reintroduce a scope-side lookup: `jq` returns `null` for a missing key, which
iterates to nothing, so the gate loop would run no gate and still report green.
`no_shipped_reader_consumes_a_retired_environment_list_projection` sweeps for
that.

The same work adds **two producer-side documents on their own version lines**,
so how a job proves its cell never invalidates a resolved plan. The
expected-test manifest (`just _expected_manifest`) is at **2**: it records
`tests`, `ignored`, and `excluded` identities separately plus the listing's
provenance — environment, tier, target triple, resolved nextest version,
archive mode, and the selection applied. The completion record
(`scripts/ci/completion.py`) is at **1**: a producer writes it only after the
observed identities satisfy the expected ones, so an absent record and a
`complete: false` one are the same verdict. Its refusals are a fourth
vocabulary, `schema.COMPLETION_REJECTIONS`, all prefixed `completion-`; the
tool exits `1` for a cell that did not prove itself and `2` when it could not
read its own inputs.

**Proving the cell is the producer's job.** Every executing test job runs
`_expected_manifest` after provisioning (listing executes the binaries) and
before the gate, runs the gate, then runs `completion.py` and uploads
`completion-<package>-<gate>-<environment>` with no `continue-on-error`, so a
producer that cannot publish its proof fails. Check and lint jobs call
`completion.py` with no manifest. The WSL2 guest does all three itself, because
its reports, listing, and plan are on guest ext4 (the `os` skill's `wsl.md`).

**One suite runs on the build owner, outside every cell.** Schematic's
fresh-output guard (`just -f schematic/justfile test-fresh-output`) compiles
generated crates with a child Cargo, so `ci.yml`'s `build` job runs it before
`produce-owner.sh` whenever its `build_owners` row sets `fresh_output_guard`
(selected before reuse; a guard-only row has `builds: []` and skips archive
transport, the producer tool, production, and publication), and uploads the
JUnit as `fresh-output-schematic-gen-<producer>`. Consumers skip it only because
the guard's tests are `slow_` and `schematic-gen` keeps `l1-include-slow` off;
`completion.py` accepts no other per-test exclusion. No completion record
covers the guard, so a red guard surfaces as a failed `build` job; a reused
`schematic-gen` keeps it on a guard-only owner. `ci_workflow_contracts` pins the step order and
the selection.

**The audit reads the record, not the tests** (result document **5**). Every
cell the plan executes — check and lint included — carries a `completion`:
`ci-rollup rollup` finds `completion-<package>-<gate>-<environment>`, requires
it to name that cell, claim `complete`, name the plan's `head` and the cell's
planned `build`, name `--run-id`'s run (any attempt), and declare exactly the
reports uploaded for the cell. It never changes the cell's state for it;
`verdict` blocks an otherwise-green unproven cell (`completion-unproven`) and a
record for a non-executing cell (`completion-unplanned`). An executing cell's
skip set is its observed `<skipped/>` only — its producer already refused an
absent test and an unapproved skip — so the audit reports those skips
(`skip-certified`) and still retires a stale approval (`skip-resolved`).
**The skip rule is deliberately tighter than it was:** only an explicitly
ignored test or an observed, approved skip passes. An expected test with no
report is `completion-test-missing` even when an unexpired, exact-cell approval
names it — the old baseline let such a test count as a skip, and that reading
is gone. Do not reintroduce it to quiet a red cell; `#[ignore]` the test or fix
the report. The
version-1 `--expected-manifest` diff and `skip_evidence_degraded` survive for
**legacy cells only** (reused, gap, or rolled up without a plan); a version-2
manifest handed to `ci-rollup` is refused with `completion.py` named as its
reader. The whole chain runs end to end in
`test_completion.py::AuditEndToEndTests` against the real binary.

Every document's version history, the rules for bumping one, and the mirrors
that must move with it are in
[`docs/cicd/schema-versions.md`](../../../docs/cicd/schema-versions.md). Read
it before bumping any version, and record the bump there in the same change;
`test_schema.py::SchemaChangelogVersionTests` fails when its table falls behind
a constant.

The `archive_guard` scan scope and the `deleted` half of the change inventory
were added together (version 5). The scope is gone from version 10 on (10–15):
the guard now always scans the full eligible tree, so the plan decides only
whether it runs, through the lint cell's `archive-path-guard` companion.
Historical 7, 8, and 9 still carry the member, which no reader interprets.
`change_inventory.deleted` stays, because deletions still select work.
`--deleted PATH` is how a caller declares a removal, because
`git diff --name-only` cannot tell one from a missing file. Every selection
boundary — `ci.yml`'s scope step and `just/ci-local.just` — therefore takes
`git diff --name-status -z` and renders it through `scripts/ci/diff_scope.py`,
the one parser that emits
`--deleted <path>... --renamed-from <path>... -- <changed path>...`; the
pre-push hook's `ci-push` diffs the committed trees itself and writes the same
tail, held byte-equal to the parser's by `ci_push::tests::git`. A rename
contributes its destination to the changed list; its source is not a reported
deletion, and listing it as changed would be exactly the unexplained absence
the declaration exists to remove. It travels only as `--renamed-from`, whose
one reader is the test-input search: a test still naming a file that moved
away must be selected.

Version 3 added the required
`change_inventory`: the calculator's own input paths, normalized to one
repository-relative spelling, sorted, de-duplicated, and bucketed exhaustively
into `configuration`, `documentation`, `source`, `other` with per-bucket and
total counts. A rename is one logical path; `--all` records that no diff was
consulted rather than an empty list that would read as "nothing changed". It is
a **sibling** of `change_class`, not a replacement — `classify_preflight()`
still returns `change_class`, and that is still what sets preflight breadth.
Both readers consume the one field and neither re-derives it: `ci-plan` in the
terminal, `ci-reporting` in GitHub Markdown.

Only the plan version moved, both times. `SCOPE_RECEIPT_SCHEMA_VERSION` stays
1, and the scope receipt is retired: no caller fetches or reads one.
`RECEIPT_SCHEMA_VERSION` and
`LEGACY_RECEIPT_SCHEMA_VERSION` are unchanged, so validation receipts stay
reusable wherever their cell and gate-input checks still qualify.

## Scheduling by input, not by suffix

Reusable lessons from closing a "docs change ran no test" gap
(`2026-09-22-test-input-blind-spot`):

- **Derive the file-to-test map from source; never declare it.** A declared
  list of the files a test reads is a second copy of each path, and a stale
  copy of a path is exactly the failure being prevented. Walking each target's
  `mod` tree from its root also yields exact nextest identities.
- **Declare a coupling only where deriving it is too broad.** Scanning every
  source path for cross-package readers (measured 2026-09-24) matched 1,875
  paths, almost all through guard tests that walk whole directories. So
  `source-inputs` names the *files* whose readers matter and still derives
  *which tests* read them. Keep the declaration from going stale by testing
  it: the planner refuses a missing, non-source, or own-source entry, and a
  real-workspace test fails when no L1 test of the declarer spells the path
  (`2026-09-23-ensuring-kache-support`, review 5).
- **Measure precision against real history before shipping a selector.** The
  first cut here would have scheduled cells on 49 of 62 merges; excluding
  tempdir-relative joins and mock literals brought it to 32, all genuine.
- **Follow an input's own includes before asking tests to list them.** Tests
  that composed shipped prompts kept hand lists of the fragments each prompt
  pulls in with `::file`, and every new fragment broke them. Staging now
  follows the directives, and so does the planner: a changed file transcluded
  by a document a test reads schedules that test. Replayed over the last 62
  merges to `main` (2026-10-04), it added units on 3, all tests composing a
  prompt whose fragment changed.
- **Justify cross-host evidence by the change, not the test.** Whether a test
  is OS-independent is undecidable in practice and an annotation drifts. "No
  source in this package changed, only a data file it reads" is derivable, and
  is what makes one run anywhere sufficient — with exact-tree evidence only,
  because the data file is not a compiled input.
- **Nextest ORs repeated `-E` flags.** A narrowing passed as an extra `-E`
  widens the run; intersect explicitly.
- **`--no-tests=pass` hides a stale filter.** A narrowed run must use
  `--no-tests=fail`.
- **A filter is a union, so nextest is content when one part matches.** Pass
  `selectors` (`BISCUIT_TEST_SELECTORS`) with the filter: `completion.py`
  looks up each one in the listing. An exact or family selector for an
  `#[ignore]`d or `cfg`-ed-out test therefore fails its cell; select the
  binary instead.
- **A filter and its reason travel together.** `test-input` (reads a changed
  file) is Linux L1 only and may be proved on any host; `test-code` (uses
  changed test code) may be any test tier and environment and is proved only
  in its own. Compare both, never the text alone: an absent `filter_kind` is
  `test-input`, and it is written only for `test-code`.
- **Who compiles a changed file is asked on every incremental plan.**
  `Selector::compiled` classifies a change over both sides' routes for every
  event and each anchored base; the answer only adds packages to directory
  ownership. Narrowing (next item) is the only pull-request-only part, so never
  put a consumer lookup behind its restrictions. An unreadable side withholds
  the selection. A `Tools` that wraps `ProcessTools` must forward `source_tree`
  and `files`. See
  [`docs/cicd/test-inputs.md`](docs/cicd/test-inputs.md#a-file-that-a-package-compiles).
- **A pull request's test-only change is narrowed; nothing else is.**
  `selection/changes.rs` classifies (shipped > unknown > test-only, over both
  sides), `selection/test_code.rs` selects, `test_code_selection` builds the
  cells. Only a `.rs` file every route of which is a test build qualifies.
  Uncertainty widens to the binary, never silently to nothing; a tier whose
  known tests are all conditional or ignored runs whole, because a binary
  selector that matches nothing fails its cell. See
  [`docs/cicd/test-inputs.md`](../../../docs/cicd/test-inputs.md#when-only-test-code-changed).
- **Deferred environments are never narrowed.** The reporting view of a pull
  request states what the merge owes, which is whole.
- **A narrowed plan must say what it left out.** `reductions` compares the
  final cells with the package's ordinary ones; `reduced_packages` feeds the
  run receipt, and the push restores those packages
  (`--reduced-packages-file`, a `Group` with `packages`; `lint_only` in it for
  `--lint-packages-file`). Never put a lint-only package in the plan's
  `reduced_packages`: validators derive that list from `reductions`. The restored
  environment's anchor row still lists every package's requirements, so it
  cannot certify from one package's run.
- **A search that fails or times out must not be shared.**
  `Outcome::withheld` keeps the claim unpublished; put the cause in the
  diagnostics, never in the plan.
- **A host's own cell decides what its run was.** It runs or records another
  environment's `test-input` cell only when the plan has no test cell of that
  package and tier here (`Plan::test_filter_here`, `stands_in` in
  `just/ci-local.just`).
- **`cross-check` cannot prove a narrowed cell.** It plans `--all`, which
  narrows nothing, so a narrowed leg is feedback only.
- **Consume a narrowing variable; do not leave it exported.** Tests that spawn
  the same recipe (archive fixtures running `just _test`) inherit it and
  narrow their own selection to nothing.

## Local scope and validation evidence

Linked worktrees share one Git hooks directory. Never install `pre-push` as a
symlink to one checkout's tracked hook: whichever worktree last ran the
installer would make every sibling execute that checkout's version. `just
init` installs the stable `.githooks/pre-push-dispatcher` as a regular file;
at invocation it resolves `git rev-parse --show-toplevel` and executes the
active worktree's `.githooks/pre-push`.

That hook is a launcher only: it `cd`s to the top level and `exec`s `cargo run
-p repo-deps --no-default-features --features local-tools --bin ci-push`.
Every decision lives in `repo_deps::ci_push::run` (`scripts/ci-push/`); the
behavior is documented in
[How the hook runs](../../../docs/topics/ci-cd.md#how-the-hook-runs). When
changing it:

- **Put logic in Rust, never in the launcher.** The launcher forwards argv,
  stdin, cwd, and exit status; nothing else. Its tests read it with
  `include_str!` inside each `launcher::` test, so editing it schedules
  exactly those tests (and the dispatcher's D1 test reads the dispatcher).
- **Decisions are tested in-process** through the `PushSession` fake in
  `scripts/ci-push/tests/orchestration.rs`, which asserts the exact helper
  argv; the `ci-push` integration target runs the real binary, real Git
  transport, and the real Python helpers. Fixture tools are one compiled
  binary (`ci-push-test-tool`) copied under each name, found with
  `bin_exe!`, so archives work. Run `just test-githooks`.
- **Every Python child uses the interpreter `ci-push` selected.** A Python
  helper or recipe must never relaunch `python3` itself; the gates get it as
  `BISCUIT_CI_PYTHON` plus a NUL-separated `BISCUIT_CI_PYTHON_ARGS_FILE`, which
  `just ci-local` honors.
- **The hook resolves authority once** in `scripts/ci-push/bucket.rs`.
  The library reads the committed signal from the exact canonical main
  SHA. Only a local transport outage allows the owner-restricted cache.
  In `r2`, the hook verifies inbox and durable candidates together, stages
  public proof separately from private reports, and submits it through a
  create-only Git lease before the ordinary push. The existing gate
  outcome governs that push. No authority state records or publishes a
  scope receipt. See [authority](../../../evidence-client/docs/cutover.md)
  and [inbox](../../../evidence-client/docs/inbox.md).
- **A reusable run never uses the developer checkout.** A run of the
  reviewed plan goes through `scripts/ci-push/capture.rs`: it is materialized
  in a private worktree, bound with `capture::begin` (preflight printed
  before launch), checked again after the gates, and finished with
  `capture::finish` under `paused`/`r2`. The generation is the activation's
  (`evidence_client::activation::github_activation`, read with the authority
  in `Bucket::read`): only `active` stages version-2 records and hands
  `--plan-generation 15` to the planner and the evidence overlay; `refused` verifies
  nothing and withholds the receipt (`ActivationRefused`). A bare
  `just ci-local` on a clean committed branch with `origin` re-enters this
  path by feeding `.githooks/pre-push` (strict) the update line its push
  would send; any other run is smoke in the checkout, prints why, and is
  never published.
- **Every activity of a captured cell is recorded, or the cell is
  unproved.** Under proof staging `ci-local` runs the planned companion
  suites (not the archive-path guard, which has its own step) into
  `reports/companions/{pkg}-{gate}.json`, lints with `-D warnings`, and
  writes `reports/commands/{pkg}-{gate}/{status,argv,completion}.json`
  (`completion.py --run $BISCUIT_CI_RUN_ID --attempt 1`). A maintenance
  attachment (Bash, e.g. `sweep`) is different: it runs in every plan-driven
  run, only for an executing cell of the host's environment, through
  `companion_suites.py --stage <reports>` into
  `reports/companions/{gate}/{pkg}/`, and a failed or missing result fails
  the gate. A companion-only cell runs no Cargo work and its `completion.py`
  verdict is the gate; a narrowed reader sharing the cell gets one combined
  verdict under proof staging. Other environments' attachments print as
  OUTSTANDING. The hook decides tests and commands apart (`evidence.rs`,
  `Staged`): a manifest record or an L1/L2/browser attachment's case results
  make a receipt, and a lint (or, off `notes`, a check) is published without
  one. `EmptyManifest` means neither was staged. Refused or unpublishable
  tests never cost the lint: `stage_bundle` finishes the session again with
  the commands alone. A bound capture
  passes `--install-node`, so `companion_suites.py` runs `pnpm install
  --frozen-lockfile` once in the private worktree before a Node suite
  (never in the author's checkout); a missing pnpm or failed install
  records the Node suites as failures. The hook's
  `evidence::local_activities` turns them into `capture::local_command`
  observations (run `local:capture`/session ID/1, the only command run the
  inbox admits) and `capture::staged_companions` activities citing
  `companions-{pkg}-{gate}-{env}.json`. A Unix `cross-check` leg runs its
  cell's companions the same way at the remote and the rig publisher
  carries them through the same call. `capture::finish` marks every
  planned companion with no passing activity unproved, so an adapter that
  omits one (the native Windows rig leg, seed) is never reported reusable;
  `ci-seed` reports companion-bearing L1 cells `unsupported`. A gate that writes an ignored
  file into the source tree withholds evidence unless it lies in a declared
  output: `target/`, and the `node_modules` a pnpm install writes at the root
  and in every `pnpm-workspace.yaml` member (pnpm installs the whole
  workspace from any member). The hook's `OUTPUTS`, the hosted test and
  lint captures, and `cross-check.sh`'s `NODE_OUTPUTS` declare exactly that
  set, and tests in `repo-deps`, `test-toolkit`, and `test_cross_check.py`
  derive it from the workspace file, so a new member must be declared in
  all three. Otherwise fix the writer rather than widening the
  declared outputs.
- **Review blocks in every mode.** Only an ordinary gate failure passes in
  `warn`; an interruption, a constraint refusal (exit 1), and a review failure
  (exit 2) never do.
- The end-to-end parity tests are portable except those that send Unix
  signals; the native Windows launch paths (Git Bash, PowerShell) are
  `launcher::windows_*`, one push per test. A push through `ci-push` and the
  real `ci-local.just` together is too slow for an L1 test on native
  Windows, so the real recipe runs directly as `ci-push` starts it
  (`parity::the_real_recipe_*`), the hook tests use a gate that stages
  what the recipe stages, and prior evidence is seeded through the real
  helpers; tests pin each substitution to the real thing.

Parallel test workers default to `max(1, logical_cores - 2)` locally. CI uses
all logical cores on runners with four or fewer, otherwise `logical_cores - 2`.
The policy preserves capacity on developer and larger shared hosts without
crippling small CI runners. It controls test concurrency, not CPU affinity or a
guaranteed reservation. L2 runs in parallel at
`max(1, floor(logical_cores / 2))` workers on every host (`_test_l2_threads`);
only a package declaring `l2-serial` with an
`l2-serial-reason` runs serially, and explicit `BISCUIT_L2_THREADS` overrides
both.

`_test_threads` in `just/devops.just` detects CI using `CI=true`,
`GITHUB_ACTIONS=true`, or nonempty `BISCUIT_CI_ENVIRONMENT`; the `ci` Nextest
profile alone leaves the local budget in effect. L1, sanity, and real-resource
recipes preserve explicit `NEXTEST_TEST_THREADS` and otherwise export this
default. Direct local Nextest runs use `.config/nextest.toml`'s
`test-threads = -2`. Cargo build-job limits are unchanged. Resource-specific
CI-profile groups still cap Claudine L1 at four and Sniff L1 on Windows at one.
Do not add a package-wide Claudine CLI L1 group: its former
`max-threads = 1` cap overrode the OS-aware budget and serialized 2,500+ tests
on every 3–4-core public runner. See the
[central policy](../../../docs/topics/ci-cd.md#layer-1--local-pre-push-hook).

Keep two claims distinct:

- **Scope evidence** identifies what the deterministic calculator selected for
  an exact `{base, head, tree, schema}` tuple.
- **Validation evidence** records the per-package, per-environment, per-tier
  outcomes of a complete local run against that scope.

When changing the current evidence implementation, preserve these agreed
semantics:

- A published selection for the exact planning context is reusable; a
  missing, invalid, stale, or conflicting candidate makes CI calculate scope
  itself. The hook plans in process and, after a successful review and
  before any gate, submits the pristine selection as a selection-only inbox
  submission (withheld when the context is unpublishable, the authority is
  not `r2`, the activation does not write, or a checkout planned in place
  changed while it was planned). `ci-planner context`/`resolve` plan a
  checkout that is not the clean committed tree of `--head` as a
  `worktree-preview` (no key, no reuse, no claim; `adapter::checkout_departure`,
  rechecked before the claim by `adapter::recheck_checkout`); untracked
  top-level names absent from the committed tree, such as the scope job's
  `context.json` and `planner-trusted/`, do not count. On an `r2` pull request
  `ci.yml` runs `ci-planner context`, `evidence-client plan candidates`,
  `ci-planner resolve` (`rustup show` only when there is no candidate),
  `evidence-client verify`, then bound `ci-planner apply --verification`;
  under `notes` it calculates and applies `local_evidence.py verify --cells`
  output with `ci-planner apply --accepted-cells`. No scope note is read or
  written; `refs/notes/ci-local/scope` is historical.
  Validation evidence never reopens selection: accepted cells are overlaid
  on the carried plan and `scope.json` is re-projected from it, reading
  nothing from the checkout. The
  plan has been self-contained since schema version 2 so that it can — it carries its `environments`
  table, per-package `l1_include_slow`/`exclusion`, per-cell `reusable`, and
  (since version 3) its `builds[]` records. The overlay derives no
  build key: it only drops the demand a satisfied cell no longer makes, which
  is what keeps the published-selection path free of a Rust toolchain.
- Only a complete passing cell is reusable. CI omits exactly those host cells;
  a complete failure remains published for diagnosis but is rejected with
  `failed-cell` and scheduled again. This rule is enforced by both the
  receipt verifier and the planner boundary.
- An interrupted run, an unavailable required backend, dirty outgoing state,
  or an explicit package override is not complete exact-tree evidence. CI runs
  any cells that are not proven.
- Local evidence may suppress only the equivalent L1/L2/browser cells it
  actually measured. `lint` and `check` stage no JUnit report, so they can
  never come from a receipt cell; the hook's local command observations prove
  them through the command decision (lint alone under `notes`, both under an
  `active` activation). A receipt is keyed by environment, so it never stands
  in for another OS, for Level 3, or for a companion suite it did not execute.
  The two exceptions are a macOS or Windows lint (next item) and a narrowed
  test-input cell, satisfied by an exact-tree
  run carrying the same filter from any host
  ([`docs/cicd/test-inputs.md`](../../../docs/cicd/test-inputs.md)). A
  maintenance check's Bash result gets no such exception: it proves only its
  own environment (a WSL2 run proves the WSL2 cell), is bound to the content
  of its registration's inputs, and never supplies compile coverage.
- **A recorded lint satisfies Linux's Clippy, never the cell's other checks.**
  `evidence-client`'s `decide_lint` is the only judge; Python asks it through
  `ci-planner notes-helper` (`{"command":"lint",…}`) and holds no lint rule.
  Clippy proved with a suite unproved (always so for `archive-path-guard` and
  maintenance checks) is `outcome: command-pass`: `apply` makes the cell
  `companions_only` and records `clippy_evidence`. A macOS or Windows lint
  needs a pull-request plan of generation 14 or 15 whose Linux lint cell's
  `native_lint` says `eligible` (`selection/portability.rs`); the evidence then
  carries `supplied_by`, and `reuse_validation.py` adds the package to the run
  receipt's `reduced_packages` so the merge's push lints it on Linux. A Linux
  lint that ran in CI and is `refused` for either system goes to the receipt's
  `lint_packages`, so the push lints it too. The verdict decides, because the
  hook never records a refused lint (`scripts/ci-push/capture.rs`). Never
  rewrite the record's environment, and never write `native_lint` for another
  event. See [`docs/cicd/evidence.md`](docs/cicd/evidence.md#a-lint-you-already-ran).
- Once the activation is `active`, the environment is the one the attempt
  proof shows the run had, never the producer kind or host: the verifier
  compares the proof's Sniff platform (OS, WSL2, architecture, target),
  execution mode, build settings, and coverage with the plan's contract for
  the cell's environment (`evidence-client/lib/src/qualification/execution.rs`,
  [execution qualification](../../../evidence-client/docs/qualification.md#execution-qualification)).
  A native-capable environment admits a native run or a verified archive;
  archive-only `wsl2-ubuntu` admits only a verified relocated archive, so a
  native WSL2 run is refused with `execution-mode`. WSL2 is recognized only by
  the plan environment's `wsl2-` name prefix
  (`qualification/plan/environment.rs`); keep it on any new WSL environment.
- **A proof records observed execution facts, never the plan's.** Every
  producer (the hook's `capture::build_facts`, a rig leg's remote `capture
  observe`, the hosted jobs' `capture observe` step) reads the compiler,
  flags, linker, Cargo configuration, and runner tools through
  `evidence_client::recording::observe`, and the verifier compares them
  through the same table: the compiler with the reporting-generation (15, 13, or 11) plan's
  `rust_toolchain` (`execution-toolchain`), a lint or check proof with the
  `dev` profile and, for lint, the environment's flags plus `observe::LINT_FLAGS`,
  which must stay equal to the lint job's `RUSTFLAGS` in `_package-ci.yml`
  (a workflow contract test holds them together), and a browser cell with
  its recorded browser family (`execution-browser`). A setting no proof can
  spell withholds the build settings rather than recording the planned value.
  An archive consumer keeps its verified manifest's settings and observes only
  its runner tools.

Browser receipts remain supported by the existing per-cell implementation:
only a measured `browser` outcome for the matching package and environment
can satisfy that gate, under the same completion and gate-input verification
as other recordable tiers. This creates no browser job or cross-environment
coverage. Audit W9 records an explicit B0 deferral of alignment with the
absorbed September 10 specification's browser-reuse exclusion; it is not a
new user ruling or authorization to expand browser scheduling.

These semantics are live as of 2026-09-12. Version 1 is the legacy
whole-environment receipt: exact-tree-only, pass-only, and unable to carry
per-cell measurements or gate-input equivalence. Version 2 is keyed per
`{package, environment, gate}`; `strict` and `warn` both publish a complete run,
passing or failing, but only passing cells qualify for reuse. `off` is a
deprecated alias of `scope-only`. A receipt's
`host.report_dir` is where the hook retained the run's JUnit reports —
`$BISCUIT_CI_EVIDENCE_DIR/<head sha>/<environment>/`, root default
`~/.rusty-biscuit/ci-evidence` — copied there before the receipt exists;
`record-cells` refuses an empty or non-retaining directory rather than
inventing one. `just ci-evidence` (`evidence-client inspect`, through
`scripts/ci/evidence_client.py exec`) lists the store by branch and subject,
pending bundles included, without changing its SHA-keyed layout. Every
non-Rust launcher (`just test-evidence`, the planner's inherited blockers) asks
`evidence_client.py authority` first: `notes` keeps the Python path, `r2`
calls `evidence-client`, `paused` reuses nothing and only records locally;
under `r2`, `just test-evidence` then reads `evidence_client.py activation` for
its generation and credit, as the hook does.
`cross-check.sh` (once per run), `seed.py`, and `release_path.py admit` ask
`evidence_client.py activation` (the release path the trusted client's
`activation`) instead, which carries the same authority plus the plan
generation, the rig's `--proof-writes`, and the credit and writes refusals.
The launcher's `client-unavailable` fallback is `legacy` only where
`activation::decide` answers before reading the runtime (`notes`, `paused`,
`r2` with no pin named); otherwise it is `refused`. Never widen it: an
adapter that cannot hear the decision must not grant more than the decision
could. Release admission refuses on a `refused` or unreadable decision.

Same-head retries must update that evidence cumulatively. The planner skips
the already-passing cells, so replacing the note or clearing the retained
report directory with only the retry's staged files silently discards exactly
the evidence that caused those skips. Overlay the report directory and publish
through the collection (never `git notes add -f` a receipt over the note). A
hook observation carries no `retry_of`, so a same-head retry that disagrees
with the earlier result is unordered and the cell executes. Retry lineage is
established at execution, never from the order observations are published: a
rig leg names the predecessor `retry-predecessor` reported before it ran, and a
hosted re-run attempt names the earlier attempt of the same run.

The rollup consumes that evidence. `ci-rollup rollup --plan` reads the resolved
execution plan, so a cell a receipt satisfied is reported as a completed
local-origin result with its counts, duration, and the notes ref behind it —
not as `MISSING`. Result documents are `schema_version: 5` — version 4 made a
cell's `counts` an optional measurement, so an unmeasured cell omits it instead
of reporting zero, and version 5 added `completion` (above) — and a document from another generation is refused by its
version before any cell is interpreted, naming the migration and telling the
reader to re-run the rollup. The skip-only baseline keeps its own version 3. `--area` on `rollup`
and `verdict` narrows a document to one area's slice (cells, scope, scheduled
set, and accepted evidence together), and `summarize` folds slices into a view
that applies no policy.

Two cases worth knowing before reading a result:

- **A cell the plan reused and CI also executed reports the execution.** The two
  documents can disagree; when they do, the result with a report behind it is
  the honest one and the disagreement is stated in the cell's reasons. A reused
  cell is therefore not a guarantee that no job ran for it.
- **`lint` and `check` cells have no JUnit walker behind them.** Their state
  comes from the producer status, which is why a lint job that never reported is
  `MISSING` rather than absent. Any scheduling change must keep uploading those
  statuses.

`ci.yml` fans out one caller identity per selected AREA (`area-ci`, over the
planner's `scheduled_areas`) into `_area-ci.yml`, which calls
`_package-ci.yml` **once for the whole area**, which delegates each WSL2 row
to `_wsl-ci.yml` — four levels including the caller. GitHub documents ten, but
`ci_workflow_contracts` holds the chain at four; adding a fifth level is a
design decision, not an edit.

**The unit of dispatch is a plan CELL, not a package.** `_area-ci.yml` passes
the four disjoint row sets the planner's `row_sets` derives — `test` (native
L1/L2/browser), `check`, `lint`, `wsl` — and skips the execution call entirely
when all four are empty, which is what makes an all-reused or gap-only area
schedule nothing while keeping its audit, its slice, and its gap publisher.
`_package-ci.yml` expands each set as an `include:` matrix behind a scalar
`inputs.<set>-rows != '[]'` guard. A row is `{package, gate, environment,
runner}` and nothing else; every other value the job needs comes from
`scripts/ci/cell_contract.py`, the one reader, which joins the row back to its
cell in `ci-resolved-plan` and refuses an unknown, duplicated, non-executing,
or mismatched row with a `cell-contract-*` code before anything runs. Every
upload whose name comes from `steps.cell.outputs.*` (status, JUnit, WSL2
observation) also carries a `!= ''` check on that output, so a refused
contract shows only its own error, not a second invalid-artifact-name one. **No job
reads `environments.json`, a Cargo manifest, or a package policy block**, and
no reader-facing workflow declares an environment-list input any more.

Two consequences worth knowing. **Job labels carry the whole cell**: GitHub
builds a matrix job's label from every value in its row, in key order, so a
producer reads `area-ci (playa) / Run package work / test (playa-cli, L1,
macos-latest, macos-latest)`. The order `package, gate, environment, runner`
is the label contract (ruling R1 of `2026-09-19-direct-cell-execution`, which
accepted the duplicated runner token rather than keep a second runner-lookup
document aligned with the rows): reordering the row, or dropping `runner`, is a
label-format change for `runner_loss.py`, which parses both that four-token
form and the older three-token one. A WSL2 row rides on the delegating
`wsl2 (…)` segment, because `_wsl-ci.yml`'s own job name is the static
`Run guest tests`. And **no test job waits on another** (ruling R3): the
`needs: test` staging that used to order L2 and browser behind L1 is gone,
because a red L1 must never erase a required tier's evidence. Each area's `coverage-audit` job runs `if: always()` behind
its producers, renders the result slice, and narrows runner-loss attribution to
that area's packages. It runs `verdict --area --producers <result>` when the
area's producer call **succeeded or was skipped**: an ordinary producer failure
already reaches `ci-gate`, which avoids two red checks for one test failure. A
skipped call is how an all-reused or gap-only area is still judged, and over
executing cells it blocks as `producers-skipped` — never a silent pass. When it
enforces, the audit is fail-closed for missing, unproven, or unscheduled
evidence, invalid gaps, and legacy exact-skip violations.
Area remains a grouping, not an identity; only the per-area slice artifact name
contains it (`ci-results-<slug>`, with `/` spelled `--`).

**An all-reused area must still fan out.** If a receipt covers every cell an
area owns and the area then dropped out of `scheduled_areas`, no
`ci-results-<slug>` slice would be written and that area's local-origin results
would be reported nowhere. The planner derives `scheduled_areas` from each
package's *declared* gates rather than its executing cells, and the audit reads
package membership from the plan rather than from the rows, which is what gets
this right; nothing turns red when it breaks, so it is pinned by a fixture.

Two rules the presentation depends on, both cheap to break:

- No job `name:` may contain an expression. GitHub does not evaluate the
  matrix context for a skipped job, so a `name:` holding `${{ matrix.… }}`
  reaches the Checks tab as raw expression text. Two kinds of job follow from
  that. **Infrastructure jobs** that own no result cell carry a literal,
  descriptive name (`Choose required work`, `Run package work`,
  `Check required results`, `Run guest tests`, …; the full map is in
  `docs/topics/ci-cd.md`, "Reading job and check names"). **Cell-carrying matrix
  jobs** — `ci.yml`'s `area-ci` and `build`, and `_package-ci.yml`'s `check`,
  `test`, `lint`, `wsl2` — carry **no `name:`**. A literal name does NOT drop
  the suffix (GitHub renders `<name> (matrix values)` for an expanded matrix
  job, so `preflight` reads `Verify build prerequisites (<os>)`); it replaces
  the job id (`test`, `check`, `lint`, `wsl2`, `build`) that `runner_loss.py`
  matches, and `area-ci` keeps the `area-ci (<dir>)` spelling every recorded
  run uses. Their label is the job id when skipped and `job-id (matrix
  values)` when it runs, so the suffix keeps the stored wording (`L1`,
  `wsl2-ubuntu`) and repeats the runner for native cells. A display-only
  `label` row value was rejected because GitHub cuts each name segment at 100
  characters (97 + `...`): a leading label pushes the runner, sometimes part
  of the environment, past the cut for package names of about 13-15
  characters and up (display check run 42963148323). The package half of the
  identity comes from the caller, because a
  called workflow's jobs render as `<caller job name> / <called job name>`.
  That composite label is a **parsed contract**, not just presentation, for
  exactly two grandfathered readers; add no third. `runner_loss.py` reads the
  row parenthetical `<job> (<package>, <gate>, <environment>, <runner>)` from
  the tail (for a `Run guest tests` leaf, only from the immediately enclosing
  `wsl2 (…)` segment, else `None`) to attribute a dead runner's cell, and still
  accepts the pre-row `<package> / <gate> (<env>)` form and the old
  `package-ci` / `test (wsl2-ubuntu)` spellings. `reuse_validation.py`'s
  `AUDIT_JOB` finds each area's audit as `coverage-audit` or
  `Check required results`, so older runs stay readable;
  `post_merge_report.py` uses it to find each area's audit.
  `ci.yml`'s title (`Continuous integration`) is a third coupling: the
  `workflow_run` triggers in `evidence-ingest.yml` and `ci-infra-retry.yml` match
  it by title, and a contract test pins them together. Phase 6's renaming broke all six
  producer labels at once and nothing turned red, because every fixture spelled
  the names by hand. `test_runner_loss.py` now derives them from the shipped
  workflows instead, and runs wherever a planned cell attaches it as a
  companion.
- Advisory jobs carry `continue-on-error: true`. `ci-gate` folds
  `needs.*.result`, and `continue-on-error` turns a failed job's result into
  `success` for that fold, so it is exactly what keeps a reporting job out of
  the gate — and exactly why no blocking job may carry it.
- A failed gate command fails both the cell and its producer job. Status and
  JUnit publication run under `always()` or `!cancelled()`, so the area
  coverage audit still provides the package/environment/gate diagnosis.
  Every matrix uses `fail-fast: false`, so one OS failure does not cancel
  sibling cells that still require execution. Only recovery, diagnostic, and
  advisory steps may carry `continue-on-error`; workflow contract tests pin
  these properties.

## Producing and consuming a Nextest archive

CI splits a test cell in two: a native
**producer** compiles one immutable archive per planned build key, and every
**consumer** verifies and executes those exact outputs without a compiler.
`ci-build produce` and `ci-build verify` (`scripts/ci-build-archive.rs`) are the
two halves; the plan's `builds[]` records are their only scheduling input.

Four facts about `cargo nextest` this cost real time to learn, on 0.9.136:

- **`archive.include` accepts `relative-to = "target"` only.** There is no
  `"workspace-root"`. A repository *file* therefore cannot enter an archive that
  way — which is fine, because every consumer already checks the source out and
  `--workspace-remap` points the run-time `CARGO_MANIFEST_DIR` at it. Archive
  includes are **build outputs**.
- **A tool config's `profile.default` loses to the repository's.** Passing
  `--tool-config-file` with a `[profile.default] archive.include` is silently
  ignored when `.config/nextest.toml` sets the same key. A **named** profile in
  the tool config wins, so `produce` writes `[profile.ci-build-archive]` and
  passes `--profile ci-build-archive` — and merges the repository's own
  `profile.default` entries in, because replacing them would quietly drop
  whatever the repository declared from every archive.
- **A workspace `dylib` is not archived.** Test binaries, non-test `bin`
  targets, build-script output directories, and linked paths are; a `dylib` and
  an example are not. That is what `archive-includes` exists for.
- **An include only COPIES; an example is never built.** `cargo nextest archive`
  builds lib, bin, and test targets, so a declared `examples/<name>` include
  would error on a file that was never going to exist. `ci-build produce`
  therefore builds each declared example first. This was live: the repository's
  own `profile.default.archive.include` carried `discovery_probe` for two
  hard-coded layouts with `on-missing = "ignore"`, which matched neither the
  macOS nor the Windows producer and silently shipped `biscuit-terminal`
  archives without the example its PTY tests panic on. It is now
  `biscuit-terminal`'s own `archive-includes` entry.
- **`nextest list --message-format json` is the inventory.** `rust-binaries`
  gives every binary id and `rust-build-meta` gives the non-test binaries,
  build-script output directories, and linked paths — so the manifest's
  inventory and runtime assets are *discovered*, not restated.

A verification failure is a **verdict, not an error**: `ci-build verify` answers
a versioned document, exits `3` (distinct from `2`, a tool failure), and never
compiles a replacement for what it refused. Codes come from
`schema.BUILD_REJECTIONS`, asserted against `contract.json` from the Rust side.

All three canonical tier recipes (`_test`, `_test_l2`, `_test_browser`) accept
archive mode: `-p <pkg>` moves into the filterset because `--archive-file`
forbids it, `_archive_drop_build_flags` removes the Cargo build flags, and a
missing `cargo-nextest` is a hard error — the `cargo test` fallback recompiles,
which is the one thing an archive consumer must never do.

The verified `<build>/tools/ci-build[.exe]` is also exported as the key helper:
`_ci_build_verify` emits `key_helper=${tool}` only after verification, the
`gate` step (not `expected`) requires it nonempty and exports
`BISCUIT_CI_BUILD_BIN`, and `just cross-check` binds the same variable in its
Unix and Windows archive scripts. The planner itself runs no helper:
`ci-planner` computes build keys in-process with `biscuit-hash`, and
`ci-build key` remains the command-line contract for the same keys. A
`requires-toolchain` suite still makes its
own deliberate Cargo calls; only the helper build is avoided. On BUILD_WIN a
planner test passes in ~0.3 s when `python3` is the Store alias — check captured
output, not PASS.

`scripts/ci/fixtures/archive-portability/` is the proof: a three-member
workspace carrying one of every payload class, built in one checkout and run
from another with the producer's target directory renamed away and no Cargo,
rustc, or linker on `PATH`.

### The owner job, and what it is not

`ci.yml`'s `build` job uses one matrix leg per producer environment from
`build_owners`. Publication is **incremental**: the `actions/github-script`
step "Produce and publish the archives" runs `scripts/ci/artifacts/produce.cjs`,
which starts `scripts/ci/produce-owner.sh --key <key>` once per record in Rust's
`(package, key)` byte order, every child sharing one target tree, and publishes
each record before starting the next. It lives in github-script because only
JavaScript actions receive the artifact runtime token; exporting that token to
shell steps would widen its exposure. A failed child or upload is remembered and
later records are still attempted. Artifact transport must not change build
ownership. Its Node dependencies are pinned by `npm ci`.

```mermaid
flowchart LR
    C[produce.cjs] -->|PRODUCE_MODE=record, --key| W[produce-owner.sh]
    W --> U[upload archive]
    U -->|resolved| L[ledger write]
    L --> D[delete archive + sidecars]
    U -->|failed| K[keep payload, status stage=upload]
    D --> S[upload status]
    K --> S
    S --> C
    C -->|done| F[always() finalizer]
```

- `produce-owner.sh`: `PRODUCE_MODE` unset is the local, upload-free, single
  `ci-build produce` run (it writes `owner-timing.json`); `record` is one child
  of the coordinator, which owns owner timing; anything else exits 2.
  `CI_BUILD_OUT` overrides the output directory (default `$RUNNER_TEMP/build`).
- `publish.cjs` exports `publishRecord` and `finalizeOwner` (`publish` is an
  alias of the latter). `<out>/publication-ledger.json` records `archive` and
  `status` uploads separately, written by temp file + rename **after** the
  awaited upload and **before** any deletion. Artifact names are immutable in a
  run: a failed status upload retries the status alone, never the archive, and a
  failed archive upload is not retried (its status already says `upload`). A
  process lost between a remote upload and the ledger write is an
  infrastructure failure, never papered over by overwriting.
- Deletion releases only the uploaded archive and `<artifact>-sidecars`, after a
  containment check (inside `out`, not a symlink, no realpath escape). Manifests,
  statuses, the verifier copy, counters, and `target/` stay. A failed deletion is
  logged and never fails the published record.
- The `always()` step "Publish package builds and statuses" runs
  `finalizeOwner`: it uploads only what the ledger lacks, synthesizes a
  `failure`/`cancelled` status at stage `produce` for records never reached, and
  publishes the owner compiler-work total. The coordinator step is not
  `always()`, so a failed schematic guard skips production and still fails the
  job.
- Only incremental publication was enabled as a storage remedy. Deleting
  inventory scratch and isolating the Ubuntu target cache were not: neither
  measured any removable bytes. The guard's `target/schematic-fresh-output` is
  live target output and is not deleted. Hosted confirmation that a
  full-workspace Ubuntu owner now fits its disk is still outstanding.

The Ubuntu owner alone samples storage: the job's first step exports
`BUILD_DIAGNOSTICS` on Linux, workflow steps call `scripts/ci/storage_sample.py`
around the cache restore, the schematic guard, and publication, and
`produce-owner.sh` passes the same sampler to `ci-build produce
--sample-command '<json argv>'`, which runs it at producer start and after every
record's status is written; under the coordinator each per-key child therefore
adds a `produce-start` sample before its record. Samples land in `build-diagnostics-<producer>`
(always uploaded). Every sample step ends in `|| true` — never
`continue-on-error`, which the owner job may not carry — and the producer
ignores the sampler's exit: a diagnostic never decides a result.

Manifest generation 3 verifies clean tracked source at the planned commit on
both boundaries. That makes the checkout ref part of the contract: every
`actions/checkout` in `ci.yml`, `_area-ci.yml`, `_package-ci.yml`, and
`_wsl-ci.yml` is pinned, because `pull_request` otherwise checks out GitHub's
merge branch and no job could produce or verify. `ci.yml` resolves the revision
once as `github.event.pull_request.head.sha || github.sha` for the two jobs that
precede the plan; the scope job then publishes the plan's own `head`, and the
reusable workflows are handed it as a required `tested-revision` input rather
than recomputing it. `scripts/cross-check.sh` meets the same contract by
committing the local tree as one throwaway commit, shipping it as a `git
bundle`, and naming it as the plan's head — no host applies a patch.

Native requirements are observed from payload binaries and
resolved again on the consumer; external library hashes/Mach-O UUIDs must match.
This conservative compatibility rule can reject ABI-compatible library upgrades.
`--source-tree` only asserts the observed Git tree; it cannot override it.
The producer-scoped workflow entry point is covered by a real-Cargo shared-dependency
fixture, which drives `produce.cjs`'s local command line with a fake directory
upload. Opt-in measurements put each record's own counts in its package artifact
and the owner total in `compiler-work-owner-<producer>`; hosted comparisons still
decide the architecture's acceptance.

Declaring `executes` in `environments.json` is what makes an environment a
producer, and all three own the archive their consumers execute: Linux (with the
WSL2 guest it hosts), macOS, and native Windows. There is no held-back state —
Task 6.5 removed the `archive_cutover` migration switch together with the
compile-in-place paths it guarded, and a contract that still carries the field
is refused. **No test tier installs a toolchain or restores a Cargo cache**, and
`just _ci_build_consumer` refuses a cell the plan names no build for rather than
answering "compile in place": on a toolchain-free consumer that fallback would
not even fail honestly.

**The runner label is not the compatibility authority.** `ci-build produce`
refuses a record at the `preflight` stage — before it compiles, per record, so a
sibling key still finishes — when `rustc -vV`'s host is not the record's `host`,
or when the toolchain has no standard library for its `target`. Compiler host
and target are keyed inputs, so an archive produced by the wrong toolchain
verifies fine (the consumer compares against the *planned* key) and hands its
consumers binaries of another machine.

**Consumer paths are spelled for the consumer's own OS.** Under Git Bash — what
`shell: bash` gets on a Windows runner — `$PWD` is `/d/a/repo`, which
`--workspace-remap`, insta, and the JUnit staging root cannot open, while
`$RUNNER_TEMP` is a Windows path in the same shell. `just _native_path` answers
the drive-qualified forward-slash spelling (`cygpath -m`, no `\\?\` prefix, the
one form both MSYS and Win32 accept) and `_ci_build_verify` computes the
workspace once, publishing it as the `workspace` step output that all three
tiers bind to `ARCHIVE_WORKSPACE`.

**`check` and `lint` compile on purpose and are counted as their own
configurations.** Clippy is another compiler driver with its own flags, and
check-only example/bench kinds may emit no executable, so neither consumes an
archive. Both jobs now carry the command-scoped compiler-work counter under
`check <environment>` / `lint ubuntu-latest`, so a post-cutover measurement
shows one archive plus two *named* configurations rather than an unexplained
second compile.

**A build is not a result cell.** It has no `{package, environment, tier}`
identity, publishes no JUnit or `status-…` artifact, and is never baselined. It
publishes `build-status-<package>-<producer>-<key>/build-status.json` under
`always()` — success, compile failure, upload failure, cancellation — and
`runner_loss.py attribute --plan` synthesizes one from the plan when the owner's
runner died; its detail says the per-record production/publication outcome is
unknown, and a real status always wins over a synthesized one.

**Consumers check the status before the archive.** `_package-ci.yml` (gated on
`consumes_archive`) and `_wsl-ci.yml` (on the Windows host, before guest
provisioning) run "Download this cell's build status" — the only
`continue-on-error` step allowed there, see
`only_recovery_and_diagnostic_steps_ignore_errors` — then
`scripts/ci/build_status.py`, then the archive download. The checker reads with
`schema.loads_strict` and exits 0 only for a valid `success` status whose
`package`/`key`/`producer`/`artifact` match the cell. `failure`/`cancelled`
renders `not run: producer failed: build <key> for <package> on <producer>
concluded <result> at the <stage> stage`; an absent file renders
`not run: producer outcome unknown: …` naming the owner job; anything malformed names its
file and field. No fallback compile and no completion record follow, so the
audit sees the cell `MISSING`. `ci-rollup` renders a cell with no results as
`not run: producer failed; build <key> (…) concluded …`, and a cell that did run
tests keeps its result with `producer failed; build …` added as context. An
absent status never blocks in the rollup — it cannot tell a missing status from
a lost consumer report — and the skip baseline can never excuse a blocked cell;
an unrelated key proceeds.

The producer stages `ci-build` itself inside the artifact. A consumer with no
Cargo — the WSL2 guest above all — cannot build a verifier, and shipping it
separately would let the archive and its verifier drift apart. Verification runs
**in the guest**, not on its Windows host: `host_runtime()` reads `cfg!`, so a
host-side run would report `msvc` and prove nothing about the machine that runs
the tests.

The guest clones to a path of its own (`GUEST_ROOT`), unrelated to the
producer's. It previously recreated the manifest's `producer_workspace`, because
`--workspace-remap` rewrites only the run-time `CARGO_MANIFEST_DIR` and ~160
test sites read the compile-time `env!`. Those sites now use
`biscuit_test_harness::manifest_dir!()`;
`tools/test-toolkit/tests/archive_path_guard.rs` scans the repository and fails
on a new one, and the `slow_` relocation fixtures in
`scripts/ci-build-archive-tests.rs` produce a real package's archive, delete the
producer's checkout, and run it from somewhere else. `producer_workspace` stays
in the manifest as provenance inside the realized digest, and nothing executes
by it.

### Divergent base features multiply workspace compiles

In one owner tree, Cargo reuses a unit only when its features **and every
dependency's identity** match. One third-party flag that only some owners
enable therefore gives a new identity to every workspace crate above it,
and that crate is rebuilt. The dependency cache restores the third-party
variants, so only the workspace crates cost time. Measured for a ten-package
selection (2026-09-21 attribution):
25 workspace crates in 90 configurations on Linux, and 93% of the divergent
compile seconds came from third-party flags.

- **The flags arrive in bundles.** No single flag was the only cause of more
  than 2 s. Aligning the obvious base flags (`libc/extra_traits`,
  `proc-macro2/span-locations`, `serde_core/default`) would save about 1 s.
  Only aligning nearly every divergent third-party crate saves much (about
  70%).
- **Host and target sides are separate.** The owner passes `--target`, so a
  dev-dependency's `proc-macro2` flag reaches the target-side copy only,
  never the derive macros.
- **A heavy crate on a light incidental edge is the multiplier.**
  `schematic-definitions` was 49% of the divergent seconds because one
  `biscuit-file` edge tied it to the whole runtime stack.

To measure a selection, run `cargo run -p repo-deps --bin feature-attribution --
--owners <pkgs> --target x86_64-unknown-linux-gnu`. It needs no build: each
configuration beyond a crate's first names its root cause (`own`,
`workspace-dependency`, or `third-party`, with the crate and flag).
`--events <ci-build counter dir>` from a timed local pass adds seconds.
Read **sole** (what removing that cause alone saves) before **split**, and
use `--align <crates>` to model a proposed alignment before writing one.
It stays a local `local-tools` diagnostic on purpose: no CI job emits it, and
it is not a `ci-build` subcommand. It answers a question asked when owner
build time regresses, not on every run.

### What each stage cost, and why three numbers are observed from outside

Seven windows are reported, never folded into one another: producer **queue**,
**compile+archive**, and **upload**; consumer **download**, **verify**,
**extract**, and **execute**. The point is negative — a measurement must not be
able to hide transfer or setup inside test time.

Three of them no tool can see from inside itself, so the workflow observes them
between steps. Queueing closes before `ci-build` starts (`scope` publishes a
`plan_epoch`; the owner marks its own start) and the upload opens after it exits,
and both are merged into `build-status.json` as `stage_seconds`. An artifact
download is an action rather than a command, so a `transfer` marker step opens
the window and `_ci_build_verify` closes it.

**Extraction is the verifier's, deliberately.** `cargo nextest run
--archive-file` extracts inside the run, so a consumer cannot time that
extraction apart from its tests without replacing `--archive-file` with
`--binaries-metadata`/`--target-dir-remap` in every tier recipe. The verifier
already performs a full `--extract-to` of the same archive on the same host
(listing the inventory requires it), and `ci-build verify --verdict-out` reports
that window as `extract_ms`. Same for compile and archive on the producer side:
one `cargo nextest archive` command, one number, named for what it measures.

**Seconds outside, milliseconds inside.** macOS and Git Bash have no
`date +%s%3N`, so workflow-observed windows are whole seconds and tool-measured
ones are milliseconds; the unit is in every field name. An **absent**
measurement stays absent — `ci-rollup` renders `—`, never `0s`, and a status
step omits the object rather than publishing zeros. Both status scripts treat a
malformed measurement as absent too: they run under `always()` and are the
cell's only evidence, so instrumentation must not be able to lose it.

The WSL2 guest cannot write `$GITHUB_OUTPUT` (it is a Windows path), so it
leaves `wsl-timing/verify.seconds`, `wsl-timing/l1.seconds`, and a copy of the
verdict in the 9p workspace and the host's status step reads them — the same
reason the manifest is read on the host.

`ci-rollup` renders **Build provenance** (one row per executing cell: planned
key, realized digest, producer, and its four stages) and **Build records** (one
row per key: producer, result, queue, compile+archive, upload). Neither table is
an identity: artifacts, receipts, baselines, and JUnit stay keyed on
`{package, environment, tier}`, and no gate outcome is derived from either.

`ci-rollup` keeps writing plain GFM rather than the `renderable` Markdown tree.
That is not an oversight: it is the always-runs merge-gate binary, it links none
of the monorepo's crates, and its only output target is GitHub's own renderer.
`ci-plan` and `ci-build` do render through `TerminalRenderable`.

## Traps in the workflow files themselves

`actionlint`'s `github` context model **does not include `run_started_at`**,
even though GitHub documents and populates it. A workflow that reads it lints
red on the required `actionlint` check with "property is not defined in object
type". Carry the run id and attempt plus a `date +%s` taken in the job's first
step instead, and join them against the jobs API wherever the reader lives.
That is also the portable choice: parsing an ISO timestamp in a workflow needs
GNU `date -d` on Linux and BSD `date -jf` on macOS.

**`RUSTC_WRAPPER` is per-command, never per-job.** All four reader-facing
workflows set `RUSTC_WRAPPER: ""` at workflow level to clear a stray host
value. The compiler-work counter of the
producer/consumer split is the only thing that ever sets a
non-empty one, and it does so in a single gate step's own `env:`, sourced from
the preceding step's output. A job-level value would also wrap the runner-tool
stub builds and the counter's own build, mixing wrapped and unwrapped units in
one `target/`. `ci_workflow_contracts::the_compiler_work_wrapper_is_never_global`
enforces the rule; the switch that enables any of it,
`measure-compiler-work`, is exposed on `ci.yml`'s `workflow_dispatch` alone and
defaults false at every level of the chain.

**The counter's report crosses into JavaScript.** `ci-build`'s `Report` is
serialized into each manifest's `compiler_work`, and
`scripts/ci/artifacts/publish.cjs` reads `compiler_invocations` and
`compiler_ms` out of it by name to build the owner aggregate
(`compiler-work-owner-<producer>`, published once by the finalizer) that AC8's
compile-once claim is read from. Node cannot see the Rust struct, so its test
asserts against `scripts/fixtures/compiler-work/publisher-documents.json`,
which `ci-build-tests.rs::the_javascript_publisher_reads_a_fixture_generated_from_this_report`
generates and compares byte for byte. Renaming a `Report` field turns that test
red; regenerate with `BLESS_COMPILER_WORK_FIXTURE=1` and update the publisher in
the same change. Nothing selects that suite through a Cargo package or a pnpm
workspace entry, so its `SUITE_REGISTRY` entry `artifact-publisher` is the only
thing that schedules it. The fixture lives outside `scripts/ci/` because
`build_baseline_revision.py` carries it with the instrument and refuses a
constructed revision that adds a `scripts/ci/` path.

**Every job in a run shares one REST budget.** `github.token` is an
installation token limited to 1,000 REST requests an hour for the whole run,
plus a secondary limit on bursts. A run-wide download (`run-wide: "true"` on
`.github/actions/download-artifacts`, or `actions/download-artifact` with
`run-id:` and `github-token:`) costs one request per listed page **and one per
artifact downloaded**; the tokenless in-run form does not touch that budget. A
full-scope run now carries at least 1,144 artifacts (four from each of its 286
executing L1 cells) across 35 areas, so one run-wide listing is 12 or more
pages. When full runs carried ~350 artifacts, an unnarrowed run-wide overlay in
every area's `coverage-audit` spent ~7,500 requests. That failed the (since retired) nightly's audits and then the
`ci-infra-retry` that read the same run (2026-09-28 → 2026-10-03). So the overlay runs only when
`github.run_attempt > 1` and downloads only the area's own packages, and
`runner_loss.py` classifies only the area's jobs and waits out a rate limit
(15 minutes at most) instead of failing. Scale any new REST-reading step by
area count × artifact count before adding it.

**A pattern download goes through `.github/actions/download-artifacts`.**
`actions/download-artifact` extracts a lone pattern match into `path` itself,
not `path/<name>/`, so every reader that finds artifacts by directory name
(audit, run report, run record, binding verifier, runner-loss, rollup) missed a
run's only slice or status. The composite action anchors in-run downloads with
a per-job artifact so zero, one, and many matches all land as `<name>/`
(the in-run listing can lag that upload, seen 2026-12-25, so a download without
the anchor is cleared and repeated once), and
reads run-wide downloads itself (`scripts/ci/artifact_dirs.py fetch`);
`ci_workflow_contracts::every_pattern_download_places_each_artifact_in_its_own_directory`
refuses a direct one.

**A run-wide artifact listing is complete at its `total_count`.**
`artifact_dirs.py`, `hosted_observations.py`, and evidence-client's
`hosted::list_artifacts` read 100-artifact pages up to 100 pages (10,000
artifacts, several full-scope attempts), stop as soon as the listed count
equals the page's `total_count` (so a full last page needs no extra request),
and refuse an absent or non-integer `total_count`, a count above the cap, a
page over 100, or a short page before the count. Keep the three bounds equal.

**A skipped ancestor skips everything below it, silently.** GitHub adds
`success()` to an `if:` that names no status function, and `success()` is false
when any ancestor was skipped, not only a direct need. So a job that tolerates a
skipped need (`!cancelled()`) does not protect its own dependents: they are
skipped and the run still reports success. Each dependent needs `!cancelled()`
plus the `needs.<job>.result == 'success'` checks it relies on.
`no_job_is_silently_skipped_by_an_optional_ancestor` (`repo-deps`) checks every
workflow.

## Where CI's own suites run, and where area drift is enforced

**CI runs no separate job for its own tooling.** Those suites are scheduled by
the planner's suite registry (`ci-planner/lib/src/tables/suite_registry.json`)
and executed by
`scripts/ci/companion_suites.py` from the `Run companion test suites` step of
`_package-ci.yml`'s `test` job (and `Run companion lint suites` in `lint`, for a
suite declaring a `lint_recipe`). A registered suite must also be named in its
owner's `companion-suites` manifest list — registration alone schedules
nothing. Before every plan, `policy::ownership_problems` runs
`validate_suite_registry` over the real claims: a companion that is
unclaimed (judged when its owner is a member or anything claims it),
claimed by a non-owner, or
claimed twice refuses every plan with a located message naming the suite and
packages. Add or retire a suite's registration and its claim in one change.

`repo-deps` owns the twenty-eight `scripts/ci/test_*.py` planner contracts plus
`artifact-publisher` and `distribution`; the unit tests of its Rust binaries (`ci-rollup`, `ci-plan`,
`ci-build`, `drift`, `feature-attribution`) run in its own `repo-deps-l1`
cell. `test-toolkit` owns
`ci_workflow_contracts` (`test-toolkit-l1`), `test-audit-typecheck`,
`test-audit-vitest`, and the **lint-only** `archive-path-guard`.

`archive-path-guard` is the one registered suite with no `recipe` at all: a
source-policy scan has no test half, and giving it one would run the same scan
a second time inside its owner's L1 cell under that package's evidence rules.
It is also the one suite selected by the source it CHECKS — any changed or
deleted `.rs` file the scanner would read, a full-scope request, or an
nine-entry list of its own inputs (`ARCHIVE_GUARD_OWN_INPUTS` in
`ci-planner/lib/src/tables.rs`) — rather than by its
owner's package directory. An input is owned when its configuration has no
consumer but the guard: the matcher, its fixture corpus, the driver, the
canonical recipe, the planner's registry entry
(`ci-planner/lib/src/tables/suite_registry.json`), `tools/test-toolkit/Cargo.toml` (the
`companion-suites` registry binding), `_package-ci.yml` (the companions-only
fold), and `cell_contract.py`, the conduit that carries `companions_only` to
the job. `ci.yml`, `environments.json`, `schema.py`, and `just/ci-local.just`
are deliberately **not** owned; see the policy's own comment for each reason.
When nothing else selects `test-toolkit`, the
plan gains exactly one cell, `{test-toolkit, ubuntu-latest, lint}`, carrying
`companions_only: true`: its required work is the guard and not Clippy. The
guard is decided before dependent seams are attributed, so `test-toolkit` is
never also compiled in a changed package's `dependent_seam` (the schema
refuses a dependent that holds a record). When it would have been, for
example a `biscuit-hash` source change (a Unix dev-dependency), the same one
cell instead runs ordinary Clippy over its declared targets, which is that
consumer compile: `targets` is set, `companions_only` is absent, and it still
carries only the guard. No
selection is made unless the event schedules `ubuntu-latest`. The scan is
always full-tree, and lint cells are never reusable: package-local source
identity cannot represent a repository-wide scan.

**The same rule holds across anchor groups.** A post-merge plan selects each
anchor group on its own, so one group can compile or report a package that
another group, or a reopened or policy-delta cell (`apply_policy_delta`),
selects. `reconcile_selected_dependents` runs once on the final selection,
before any reporting-generation (15, 13, or 11) projection: a package holding a record leaves
`reverse_dependencies`, every `dependent_seam`, and every check cell's
`dependents`. Where an Ubuntu check cell really compiled it, its own Ubuntu
lint cell (Clippy over its declared kinds) takes that compile over: an
existing one already does, a guard-only cell is turned into a compiling one,
otherwise its ordinary lint cell is added. A seam from a group without the
check host compiled nothing, so nothing is added. A dependents-only check
cell left empty is dropped. The merged record keeps the first group's seam,
which need not match the Ubuntu check cell, so the check cells are reconciled
on their own. On a single-group plan the pass is a no-op
(`SelectedDependentReconciliationTests`, `ReopenedDependentReconciliationTests`).

That field reaches the workflow like every other execution input: the lint
job resolves its row through `cell_contract.py` and reads
`steps.cell.outputs.companions_only`. No workflow input carries it — the
reusable workflows accept rows and run scalars only. In `_package-ci.yml`'s
`lint` job it does three things, and the third is the one to get right:

- the Clippy step carries `if: ${{ steps.cell.outputs.companions_only != 'true' }}`
  — gated, never deleted, so every ordinary lint cell is untouched;
- nextest is installed only when the guard is attached, and `Run companion
  lint suites` runs it through `companion_suites.py`; a missing
  `ci-resolved-plan` artifact fails the job before that;
- `Record producer status` folds a companions-only cell from its **companion's**
  outcome, where only `success` passes. Reading the skipped Clippy as a failure
  blocks every Rust pull request; reading it as a pass greenlights a cell that
  ran nothing.

Failure reaches `ci-gate` through the existing `needs.*.result` fold with no
new top-level job; a planned cell that never ran is `MISSING` in the owning
area's coverage audit. `just ci-local` runs the guard only for an *executing*
planned `ubuntu-latest` lint cell carrying it, and on a non-Linux host prints that the planned `ubuntu-latest` execution remains outstanding
rather than implying a local pass stood in for it. The scan's skipped
directories — `target`, `.git`, `node_modules`, `.gitnexus`, `examples`,
`fuzz`, `features`, `fixes`, and the broad `scripts` — are a documented limitation, not a claim
that those trees are unexecuted. See
[`.github/ci/README.md`](../../../.github/ci/README.md#the-archive-path-guard).

The sniff area contracts (`scripts/ci/test_resolved_plan.py`, class
`AreaGroupingTests`) are enforced **on the merge path**, by `ci.yml`'s own
`area-drift` job:
`ci-gate` folds `needs.area-drift.result` like every other blocking job. The
job builds `sniff-detection-cli` once behind a `rust-cache` entry, puts it on `PATH`, and
sets `BISCUIT_REQUIRE_SNIFF=1` so an absent sniff **fails** rather than skips.

It is a job of its own rather than a companion suite because a release
`sniff-detection-cli` measures 264.6s cold / 99.5s warm, and because a sniff compile
error would then redden a package's ordinary test cell rather than the check
that exists to report it. What makes the cost acceptable is scope. A
second planner flag, `area_drift`, schedules the job, and it is true for
`sniff/**`, `ci-planner/lib/src/policy/toolchain.rs`,
`scripts/ci/test_resolved_plan.py`, **and every `Cargo.toml` at any depth** — a
manifest that appears or moves re-maps areas without touching either
implementation, and `git diff --name-only` cannot say which manifest edits did.
On every other pull request the job is `skipped`, which the fold accepts.

`.github/workflows/area-drift.yml` keeps only its schedule and
`workflow_dispatch`, as the backstop for the one defect the gate job cannot
catch: the gate job is scheduled *by* the planner, so a bug in `area_drift`
itself would skip the check silently. Its `pull_request` trigger is gone —
on a pull request the gate job already runs the identical class.

The contract asks sniff what area a *directory* resolves to. For a member
sniff discovers as a package, one `sniff filesystem --json` discovery answers
that for every member at once: from a package's own directory, `sniff repo
package-area` returns that package's `package_area`, and the five-layout test
checks that the two answers agree. A member sniff does not discover is still
asked from its directory (one `sniff repo package-area` each, a whole-repository
walk every time); `biscuit-test-harness` is that member, and the one divergence
`SNIFF_SELF_INCONSISTENT` exists to record. The inverted query (areas, then
packages per area) answers a different question and loses
`biscuit-test-harness`.

Three rules when adding a Python suite to the registry:

- **Gate every host tool through `scripts/ci/tool_guard.py`.**
  `require_tools("just", "jq", enforced_by=…)` (or the `@requires_tools` class
  decorator) skips where the tool is genuinely absent and **fails** where a job
  declared it provisioned with `BISCUIT_REQUIRE_<TOOL>=1`. `enforced_by` is
  keyword-only with no default, so a guard cannot be written without naming the
  job that does run the contract — a skip saying only "requires just" claims
  nothing about coverage. The declaration is **per job, never a blanket fail
  under `CI`**: `preflight` runs on up to three operating systems and
  provisions neither `sniff` nor `jq`, so a global rule would turn macOS and
  Windows red on every push. Today `_package-ci.yml`'s `Run companion test suites` step
  declares `BISCUIT_REQUIRE_CARGO`/`JUST`/`JQ`/`BASH`, and `area-drift`
  declares `SNIFF`.
  `ci_workflow_contracts::every_tool_guard_declaration_is_set_by_the_job_that_enforces_it`
  holds both directions: a guard whose variable no job sets, and a variable no
  guard reads.
- **Check what the suite needs from Git history.** The registry vocabulary has
  no fetch-depth field and nothing consumes one, so history is a *job-side*
  guarantee: `_package-ci.yml`'s `test` job checks out with
  `fetch-depth: ${{ inputs.companion-suites != '[]' && '0' || '1' }}`, which
  gives full history to the packages declaring companions and depth 1 to the
  rest. The digits are quoted because GitHub reads a bare `0` as false, which
  would yield 1 on both branches. `test_build_baseline_revision.py` resolves
  `BASE_REVISION`; at depth 1 that revision is absent and the suite reported
  **11 tests green having run 3**.
- **Expect no ordering control.** The registry cannot say "run after the step
  that built what I shell out to", so a suite that shells out to a binary
  another step builds must expect that binary to be absent and build it
  itself. The retired `test_build_key.py` paid ~14–26s for that `cargo run`,
  against 0.1s beside a built binary.

`just ci-local` runs no CI suite of its own: a registered suite runs only as a
companion of a planned cell, so a change no cell attaches it to (a sweep-only
edit, say) runs none. The two local-only suites no registry carries,
`test_consolidation.py` and `test_evidence_index.py`, run through
`just test-ci-local-only`.

Measurements: `reviews/2026-09-15-python-test-code/spike-3-results.md` and
`spike-4-results.md`.

## The evidence store (explicit ingestion only)

`tools/evidence-store` (a Cloudflare Worker over D1 and a private R2 bucket)
is **not part of CI scope or gating**. It has no CI cells, no Node
provisioning, and no entry in the planner's suite registry; a change
under it schedules nothing. Git-note publication (`publish-receipt`, the
pre-push hook, `ci.yml`, `seed.py`) remains the authority and never calls the
service — do not add a call site.

Evidence reaches the store only by explicit ingestion:

- `just evidence-ingest INPUT --endpoint URL --repo ID --token-file PATH --state PATH [--proof-dir PATH]`
  from a host submits a v3 collection or a v2 receipt (converted locally) and
  stages the files `--proof-dir` maps; `just evidence-resume STATE` continues
  from the `--state` file without rerunning anything.
- A producer only stages bytes. `just evidence-finalize STATE --token-file PATH`
  with a **verifier** token publishes them.
- `.github/workflows/evidence-store-demo.yml` is manual-only
  (`workflow_dispatch` on `main`): it assembles one named CI cell's retained
  `observation-`, `junit-`, and `completion-` artifacts into a collection
  (`tools/evidence-store/cli/hosted-collection.ts`) and ingests it with a
  GitHub OIDC token (audience `rusty-biscuit-evidence-store`), which the
  service grants producer and reader only. Dispatch it with `just demo-hosted`;
  it runs no tests and is not a publication hook.

Local checks go through the root delegation, `just evidence-store <recipe>`
(`typecheck`, `test`, `lint`; `test-real` and `deploy` need a deployment).
The operating guide is `docs/cicd/evidence-store.md`.

## The merge gate

`ci.yml`'s `ci-gate` job is the single required check: a policy-free fold
(Open Question 3, ruled 2026-09-12; the ruleset "require workflows" rule is
organization-only, so the fixed-name conjunction job was selected and proven in
a scratch repository fixture on 2026-09-12). It `needs`
every blocking top-level job, runs `if: always()`, and passes only when each
`needs.*.result` is `success` or `skipped`. An unselected area's skipped job
does not block; `failure` and `cancelled` do; a `MISSING` cell is caught by
its area's coverage audit, never by the fold. It reads no plan, policy, baseline, or
artifact — `ci_gate_is_the_single_required_check` in
`tools/test-toolkit/tests/ci_workflow_contracts.rs` pins that, and
`WorkflowGateStepTests` in `scripts/ci/test_ci_local.py` runs the extracted
fold against every result shape.

`permission-scope` is an ordinary blocking need of the fold, and fails only
when the checker errors. It builds the **base** commit's checker
(`darkmatter::config::widening`, run as
`darkmatter/lib/examples/permission_widening.rs`) outside the workspace and
reads the candidate only as Git objects; it never checks out, builds, or runs
candidate code. The trusted `scripts/ci/permission_scope.py decide` prints
`permission_change=widens|narrows|unknown|none` from the resolved
before/after policies only (a `checker-input-changed` reason is code review,
never reported) and writes the template's data to `$PERMISSION_REPORT_DATA`
(an older base copy ignores the variable, so it posts nothing). For anything
but `none`, the example's `--render` mode composes the base commit's
`.github/ci/permission-report.md` with that data through Darkmatter (values
arrive as literal tokens; any composition warning fails the job), and the job
keeps the result as one marked pull-request comment
(`<!-- permission-report -->`, rewritten on every push; `pull-requests: write`
is its only write). Nothing waits for an approval: the merge is the decision.
`config_widening::the_permission_report_template_states_each_change_verbatim`
pins the template. User docs: `docs/topics/ci-cd.md` ("Permission-change
report").

Ruleset `protect-your-bacon` (19747338) has required `ci-gate` since
2026-09-13. It named `ci-verdict` until then, and because that job no longer
existed in `ci.yml`, every pull request sat on a `ci-verdict — Expected` check
that could never arrive; the swap was taken as the cicd-cleanup
specification's Validation and Rollout step 6. The admin bypass actor is
untouched. The consumers moved with the job: `runner_loss.py`
excludes `ci-gate`, `just ci-diff` downloads the per-area `ci-results-<slug>`
slices and folds them through `ci-rollup compare --base … --base … --head …`,
and `.claudine/scripts/ci-watchdog.ts` waits for `ci-gate`.

The run conclusion is a faithful conjunction: exactly two jobs
(`ci.yml:ci-reporting` and `ci.yml:post-merge-record`) carry
`continue-on-error: true`, both advisory and outside the fold. Certification
never reads the `ci-gate` result as proof; it reads the run's conclusion only
for cancellation, which the scratch fixture showed can read `cancelled` at run
level with a green gate (s6).

## `ci-reporting`

The run's one reader-facing report, and deliberately powerless. `if: always()`,
`continue-on-error: true`, and `needs: [validation, scope, area-ci, ci-gate]`
— it waits for the whole run so it is written after the decision it declines to
make. It may state that no package test was required; it must never claim
mergeability, and it applies no baseline, accepted-gap, missing-cell, or merge
policy.

Three modes, chosen from its `needs` results:

1. **Reused PR validation** — link the authoritative prior run, state that this
   run executed no package cell.
2. **Successful scope** — download the resolved plan and this run's
   `ci-results-<slug>` slices and render them through `ci-rollup summarize`.
   That is the same typed model the areas wrote; parsing the raw JUnit
   artifacts here would build a second result model free to disagree with the
   area that produced them.
3. **Failed or cancelled bootstrap** — name the first actionable infrastructure
   failure in dependency order (`validation`, then `scope`). `area-ci` is
   deliberately absent: every package gate is a cell in its own area's coverage
   audit.

Mode 2 renders the change inventory, the direct and reverse dependency sets,
per-environment test counts and durations including machine-recorded companion
counts, the Linux-only `ci` lint **command** duration labeled as such, and each
cell's literal `ci` / `local` / `prior-local` origin. An unavailable measurement
renders as `not recorded` with its reason — never `0`. There is no `cicd`
origin literal, and `check` and `lint` stay CI-origin. A reporting-generation plan (15, 13, or 11) also
gets `## Evidence coverage (advisory)`: per reporting environment (on a pull
request, the deferred Windows and WSL2 cells too) the required count and the
verifier's six outcome counts, read from the `ci-evidence-advisory` artifact
by `ci-rollup`'s own strict reader. It renders those outcomes and derives
none; a missing or invalid artifact shows `artifact-missing` /
`artifact-invalid`, and nothing in it reaches `ci-gate`
([run report](../../../docs/topics/ci-cd.md#evidence-coverage-in-the-run-report)).

On a pull request it also gets `## Candidate selections (advisory)`: what a
search for the tests of a *shipped* change proposes
(`### Proposed selections`, from the document alone, so it never depends on
the results), then which failed tests that would have run
(`### Compared with this run's failures`). The
scope job's `Describe the candidate selections` step (after the plan upload,
`continue-on-error`, PR only) runs `ci-planner select --candidate-out …
--candidate-plan resolved-plan.json`; `ci-rollup summarize
--candidate-selection … --plan-sha256 …` compares. `ci-rollup` links no hash,
so the workflow passes the plan file's own SHA-256. Reviewed misses live in
`.github/ci/candidate-misses.toml`. It never narrows a shipped change; what a
proposal to do so must show is in
[`operations.md`](../../../ci-planner/docs/operations.md#what-a-proposal-to-run-fewer-tests-must-show).

Every area uploads its result slice under `always()`, including an area whose
cells were all reused, so a missing slice means that area never started rather
than that it had nothing to say.

## Governed policy gaps

A tier a package owns tests for that an environment cannot host is governed
**once**, in `.github/ci/environments.json`, as a capability object carrying
`available: false` plus `reason`, `owner`, `expiry`, and optionally `closes` —
the tracked work that ends the gap. A plain `false` is an *ungoverned* absence.

- A governed, unexpired gap is a distinct machine-readable **`ACCEPTED GAP`**
  state: neither a pass nor a test failure, and it does not block. The coverage audit
  renders its owner, expiry, policy entry, `closes` link, and revocation
  instructions where a reader sees the cell.
- It is also published **immediately** — before any producer runs — as one
  `neutral` check run per cell on the PR head by `_area-ci.yml`'s
  `accepted-gaps` job (`scripts/ci/publish_gaps.py`, OQ4 ruled 2026-09-12).
  The name identifies the cell; title, summary, and text carry the marker,
  owner, expiry, reason, revoke instructions, `closes`, and a `details_url`
  on the policy entry. `neutral` leaves the PR clean and never alters the run
  conclusion; the tool refuses an ungoverned or expired cell rather than
  present it as harmless. That job is the only one holding `checks: write`:
  `ci.yml`'s `area-ci` carries the grant as a cap (a called workflow's token
  cannot exceed its caller's) and `package-ci`/`coverage-audit` stay read-only.
- An absent, incomplete, or expired acceptance is a blocking `POLICY GAP`.
- The state is decided by the planner before the run and is **never inferred
  from a GitHub cancellation conclusion**. A real failure outranks it.
- Do not put a policy gap in `ci-baseline.toml`; gaps are planner-owned
  governance records, while the baseline contains only exact skip budgets.

A `gates = false` package owns no plan cells at all. Its governed
`NOT SCHEDULED` entries come from the resolved-package policy document, which is
the only place its owner, class, and expiry live — that document cannot be
deleted without moving the exclusion metadata into the plan first.

A receipt's `base` is the reviewed trigger context's base — the scope
receipt's, so a stacked pull request records its target tip rather than a
merge base with `origin/main` — and scope verification requires that exact
comparison base, even when the PR target has advanced beyond the head's branch point. Version-2 recording
accepts that advanced base. Validation verification uses the merge base only
to enumerate candidate notes; reuse still requires exact tested-tree identity
or independently recomputed gate-input equivalence.

The local gates consume evidence too (ruling D2, audit W14): on a clean
checkout the hook feeds HEAD's reviewed, evidence-overlaid plan to `just
pre-push` (`just ci-local --plan-in`, via `BISCUIT_CI_PLAN_IN`), so the
planner never selects twice, a cell prior passing evidence covers is skipped,
a cell whose newest evidence is a failure is rerun, lint always runs, and the
receipt — recorded against that same plan and base, so its `scope_identity`
is the reviewed plan's identity — lists only the cells that ran. A dirty
checkout or `RUSTY_BISCUIT_PRE_PUSH_AREAS` keeps the working-tree replan and
publishes nothing, saying why.

An interrupted local validation publishes no validation receipt, even when an
earlier gate staged a passing report. The hook handles INT/TERM/HUP directly;
`ci-local` aborts on signal exit codes and writes an `interrupted` marker in
its report directory so the hook retains that decision across Just wrappers.
Ordinary complete failures still publish their measured outcomes.

A receipt from an **older head** is reusable only when the cell's gate-input
identity is unchanged (algorithm 2, `gate-input/v2`; canonical page
`evidence-client/docs/input-identity.md`). It covers the `git ls-tree` entries
of the package's `input_paths`, minus each dependency's `.rs` files only that
dependency's own tests compile, plus files compiled from outside them; the
gate's global inputs; and what `just::resolve` finds the gate's CI recipes
run. So a `biscuit-file` test edit leaves `sniff`'s cells reusable, and a
recipe CI never runs (`pre-push`, `cross-check`, all of `just/plan.just`)
moves no identity, while an edit to `_test` or `_tier_filter` moves every
test-tier cell. Anything the route index is unsure about stays in; a
package whose *own* targets are incomplete (`darkmatter`, `claudine`, and nine
others, see `just route-index`) ignores no dependency file.
Verification recomputes it over both trees rather than trusting the identity
the receipt stored, and a missing Git object is *unproved*, never a mismatch.

**One implementation.** Only `evidence_client::git_inputs` computes it. The
Python note scripts ask `ci-planner notes-helper` (one JSON request per line);
do not reimplement any of it in Python. Producers and `publish-observations`
have no planner, so the scope job writes `gate-input-identities.json` for every
planned cell inside the plan artifact, `emit` copies from it, and `publish
--identities` refuses a disagreement. Changing how the digest is computed
needs a new `identity_algorithm` in the policy file and invalidates every
identity once; algorithm 1 survives only under `test-fixtures` for corpus
replay. The planner's orchestration files
(`ORCHESTRATION_PATHS`: `ci.yml`, `_area-ci.yml`, `_package-ci.yml`,
`_wsl-ci.yml`, `environments.json`, `.github/actions/`;
this and the other gate-input tables live in `scripts/ci/gate-input-policy.json`,
which the Rust evidence client embeds and `local_evidence.py` reads for the
global-path tables)
are **not**
gate inputs: they decide what CI runs, never what a local gate produces, so a
workflow edit leaves every published cell reusable. Before that rule one such
edit invalidated 38 cells and cost a 45-minute pre-push. `schema_version: 1` notes are exact-tree,
pass-only, whole-environment, never upgraded in place, and render their
measurements as `not recorded (v1 receipt)`.

A gate that staged no JUnit report is recorded `partial`: it has an exit code
and nothing to attribute it to, so it is published and refused for reuse rather
than credited as a tested cell. That is how a compile failure stays a CI job.
For local evidence, Nextest still resolves the configured relative JUnit path
under the workspace `target/nextest/<profile>/` tree even when
`CARGO_TARGET_DIR` isolates build artifacts elsewhere. `just ci-local` therefore
sets `BISCUIT_JUNIT_TARGET_DIR` to the workspace target explicitly and uses the
`local-evidence` profile: it emits the report without inheriting the CI-only
Claudine concurrency caps.

## Execution constraints before a push

Reuse qualifying passing evidence per required cell on every OS. If no
qualifying passing evidence exists, execute the required tests. A request to
avoid rerunning passed tests is not an environment ban. Only a separately
explicit instruction (such as an environment unavailable during maintenance)
creates an execution constraint; never infer a blanket WSL prohibition.

A separately explicit execution ban also applies to automatically triggered
jobs. Review the final matrix against those bans. The CI cleanup WSL example
was mistakenly promoted to a permanent ban; Ken corrected it on 2026-09-12.
Missing qualifying passing evidence schedules required coverage, including WSL.

The planner takes a verified **per-cell** result set (`--accepted-cells`),
either while selecting or, on the `notes` paths of `ci.yml` and
`just test-evidence`, applied afterwards to the plan already in hand
(`ci-planner apply`). Under `r2` both of those overlays are bound instead:
`apply --verification <decision> --context <own context> --scope <scope>`
takes `evidence-client verify --output json`'s whole decision and refuses one
made for another selection, head, tree, scope, or cell order; no R2 caller
hands the planner a bare accepted-cell projection. Both paths decide a
reused cell's shape in one helper and are pinned byte-identical. An accepted
cell has its execution omitted and stays a cell with local origin, so the
rollup expects a local-origin result for it instead of reporting `MISSING`;
suppressing the matrix entry while leaving the policy expecting a CI result was
the PR #76 seven-cell regression.

`local_evidence.py verify --cells` produces that set by reading **every**
note on every environment's notes ref from the coverage boundary (the merge
base, included) to the outgoing head — or, for an all-zero base, the annotated
ancestors of the head, bounded at 500 — so a macOS receipt from this push and a
prior WSL receipt combine in one run. A note is a version-3 **observation
collection**; version-1 and -2 notes are read as one observation per cell. All
candidates are gathered first and resolved per `{package, environment, gate}`
afterwards: among those that qualify (exact tree, or an unchanged gate-input
identity), a `retry_of` link or a descendant commit supersedes, and results
nothing orders that disagree are `conflicting-evidence` and execute. So a later
run that covered fewer packages does not hide an older, still-equivalent passing
observation, a newer failure is never hidden by an older pass, and a later
passing retry restores reuse. A complete failure never enters the accepted set.
A passing observation also needs its reports (`observation-report-unavailable`).
Each refusal describes one candidate, carries a code from `schema.REJECTIONS`,
and is published with the plan.

Publication goes through `scripts/ci/observation_notes.py`: local write first,
then fetch, union, and a non-force push retried up to five times, so concurrent
publishers keep each other's observations and a remote failure keeps the proof
local. `rig`, `hosted`, and `seed` producer kinds need a `proof` object (a
failing cell may omit it); the hook publishes `hook` observations,
`cross-check.sh` publishes `rig` ones for its archive-mode WSL2 and native Windows
legs, and the post-merge hosted producers publish `hosted` ones.

**Hosted observations** (`scripts/ci/hosted_observations.py`, post-merge runs
under `notes`). Each hosted test producer records its finished cell after its completion
step (`emit`, `continue-on-error`, `!cancelled()`) and uploads
`observation-<package>-<gate>-<environment>`; passes need a succeeded gate plus a
completion record bound to the cell, head, run, and attempt, honest failures are
recorded without one, and a cancelled, skipped, or report-less cell records
nothing. `publish-observations` (`ci.yml`, a `main` push or `recheck` dispatch under `notes`, `always()`,
`contents: write` + `actions: read`, not in `ci-gate`) validates and publishes
them through `observation_notes.py`; a refused push fails that step red and
prints that the proof is local. A run whose publisher never ran is recovered by
`publish --recent --main-recovery` (the newest `RECOVERY_RUNS` completed historical
scheduled, push, and dispatch `ci.yml` runs on `main`, any conclusion): the post-merge `scope` job runs it with
`--no-push` before verifying, needing only its `actions: read`, and
`publish-observations` runs it with a push. Discovery passes `hosted_observations.gh_probe`
as `verify_cells`' `report_probe`, which downloads the producer run's artifact
and credits the cell only when the cited bytes and proof digests match
(`producer.host.label` is the environment it derives the artifact name from).
Nothing outside `publish-observations` may hold `contents: write`;
`accepted-gaps` remains the only `checks: write` job. Unverified on a hosted
run: that rulesets let `GITHUB_TOKEN` push `refs/notes/*`, cancellation
behavior of the publisher, re-run attempts that repeat an artifact name.

**Activation read.** The scope job's `Decide the evidence generations` step
runs `evidence_client.py activation --authority A [--pin <main's pin>]
--github-output` once, before planning (off r2 it launches no client and
answers `legacy`). Its outputs, through `scripts/ci/plan-generation.sh`
(which steps down to 13 or 12 for a pinned planner that cannot write 15 or
14), are the only source of `--plan-generation`
(planner and evidence overlay), of `evidence_proof`, and of the
credit guard that skips every verifier; the r2 verifier writes the advisory
only for a written version 13 or 15 plan, uploaded by a separate best-effort step,
and the bound overlay requires one decision per selection cell, never the raw
`accepted` list. `ci-reporting` passes `--evidence-advisory`,
`--evidence-authority`, `--evidence-unavailable`, `--pr-admitted-head`, and
`--pr-live-head` with `contents: read` and `pull-requests: read` only. The
contracts are the `the_scope_job_decides_activation_once_before_planning`
group at the end of `ci_workflow_contracts.rs`.

**Write restriction.** `evidence_writes` reaches `_area-ci.yml`,
`_package-ci.yml`, and `_wsl-ci.yml` as the required boolean
`evidence-writes` (`needs.scope.outputs.evidence_writes == 'true'`, so an
empty output is `false`). False skips every observation recorder and upload,
the capture client, and `capture begin`; status and completion uploads stay
for the area audit. Because ingestion reads those statuses as command
evidence, the scope job uploads `ci-evidence-writes-refused` before the plan
whenever writes are not `true`, and `hosted::collect_run` refuses a run that
lists it (`WRITES_REFUSED_ARTIFACT`). `promote`'s recovery, inbox ingestion,
and promotion, and `publish-observations`, follow the same output.
`withheld_evidence_writes_record_no_producer_evidence` proves the producer
side by evaluating each step's `if:` over every value the earlier steps'
guards permit (a small expression model in the contract file), so a new
recorder step without the guard fails it.

**Proof mode** (`evidence-proof: attempt-proof` on `_package-ci.yml` and
`_wsl-ci.yml`; default `legacy`; `ci.yml`'s `area-ci` passes the scope job's
`evidence_proof` through `_area-ci.yml`). Each producer
installs the pinned client (`setup-evidence-client`; in the WSL2 guest,
`install.py --dest` for the Linux asset), runs `capture begin` before the gate,
and finishes it on `!cancelled()`: tests through `hosted emit
--envelope-version 2`, lint and check through `hosted command-proof` plus an
`attempt-proof-<package>-<gate>-<environment>` upload. All of these steps are
`continue-on-error` and credential-free, and the Python recorder takes over
when the client is missing; the contracts are
`the_attempt_proof_capture_is_dormant_and_credential_free` and
`every_command_cell_uploads_its_attempt_proof_after_its_completion_record`.
`ci-artifacts/` is added to `.git/info/exclude` and declared an output, or
the capture's checkout check refuses it as untracked.

`scripts/cross-check.sh` offers each finished leg for publication under that
leg's environment and prints why when it publishes nothing. It ships the
developer's local tree, uncommitted work included, so most of its runs test a
tree no head names. Under `notes`, `observation_notes.py` files archive-mode
`wsl2-ubuntu` and `windows-latest` legs only, from the tree, dirty, and filter
markers. Under `paused`/`r2`, `evidence-client publish-receipt --kind rig`
judges the leg by its two remote `capture begin` sessions, never by the
producer kind: the captured tree is the head's, the head has a scope (`main`
when `origin/main` reaches it, else the `--branch` the script passes; never
decided by the producer), the plan has the cell, the filter is none or the planner's
narrowing, features are the plan's, no native WSL2 run, the checkout was clean
and unchanged, and an archive leg's archive verified. With legacy writes only
`wsl2-ubuntu` and `windows-latest` can be filed (a version-1 record proves
nothing about where it ran); with the activation's `attempt-proof` writes any
environment can, and `--mode native` on Windows qualifies `windows-latest`.
`paused` keeps the leg as a pending bundle (exit 4). The full list is
[`publish-receipt`](../../../evidence-client/docs/cli.md#record-cells-and-publish-receipt);
the `os` skill's [ci-evidence.md](../os/ci-evidence.md#rig-legs-just-cross-check)
has the per-OS view. A rig observation's proof documents sit beside its report
in a per-run directory and are rechecked byte for byte by a reader on the same
host.

**Record the restriction, do not remember it.** The store at
`<home>/.rusty-biscuit/ci-constraints/<repository>/` (beside the evidence
directory; `BISCUIT_CI_CONSTRAINTS_DIR` overrides it) holds `{environment,
gate?, reason, owner, expiry, repository?, branch?}` records. `just ci-local
--plan` and the pre-push hook enforce them; CI never reads them, so a
constraint can only stop a push. The default is resolved only at those two
trigger boundaries — `constraints.py directory` hands it to the planner's
`--constraints`, which CI never passes — and an unknown repository reads the
store root recursively, so every record binds. `<home>` is `Path.home()`, so a
test that relocates it sets both `HOME` and `USERPROFILE`.

The hook decides them per **branch update**, in the order Git supplies them:
each pushed revision's committed `base..head` path set, planned by the planner,
manifests, and policy committed there — in a temporary detached worktree unless
the revision is the clean checkout — with published evidence applied in
process (`ci_planner::apply_evidence`, or `apply_carried_evidence` under
`notes`). Each update is checked under its own identity: the repository is
the remote URL Git hands the hook, the branch is the remote branch the update
writes, and a renamed refspec (`feature:other`) binds a record under either
name; the checked-out branch and `origin` are never substituted. Deletions,
tags, and other non-branch refs trigger no run and are skipped by name; the
first failing update blocks the push before any note is published. HEAD's
pristine selection, the plan before evidence and local bans, is what it
submits, so the two cannot disagree. `just test-evidence` is the
working-tree preview; a committed change masked by an unstaged revert is
absent there and present in the hook's review, which is why the preview is
not the decision.

Each update is planned against the base of every run it triggers, because
`ci.yml` fires `push` for `main` only and `pull_request` for every target
branch: the remote's `main` for a push to `main`; otherwise the current remote
tip of each open pull request's target branch (`gh pr list` on a GitHub
remote — `gh` missing, unauthenticated, or failing blocks the push
and names the command), each context planned and checked in turn with the
first failure blocking; or a provisional plan against the remote's `main` when
no pull request is open. When the same push also updates a target branch, the
server may apply the two updates in either order, so that run is reviewed in
both states — against the target's current tip and against the incoming
revision; a target the push deletes leaves its pull request no base, and the
hook blocks that update by name. The pull request opened next — from the web UI, where
no hook runs — is a trigger the hook cannot see, so the provisional plan is
constrained too. The submitted selection is the first context's, even when
that base has advanced beyond HEAD's branch point. The reviewed plan feeds
clean local validation independently of selection submission success.

If prior evidence cannot be reused or CI cannot express the requested
exclusions, resolve that limitation before pushing. Preserve the restriction
while explaining what is missing; do not silently substitute a new test run or
fabricate current-head evidence. These are execution constraints, distinct from
whether a package must support the environment.

## Intentional bypass modes

The default mode, `auto`, already runs no gate for a push that starts no CI
run (neither `main` nor a branch with an open pull request); `just pr` forces
`strict` for the push that precedes opening a pull request, because the hook
cannot see a pull request that does not exist yet.

Prefer a repository-provided **scope-only** mode over `git push --no-verify`
when the goal is to skip local tests and let CI exercise every supported
environment. Scope-only resolves and prints the plan of every pushed branch's
committed tree — so a recorded execution constraint is still enforced and the
run is still reviewable — but runs no gate, publishes no validation outcomes,
and excludes no CI cells. It does publish the standalone *scope* receipt, so CI
takes the committed scope from it on an exact `{base, head, tree}` match and
recalculates only on a miss.

`git push --no-verify` prevents the pre-push hook from executing and produces
no new evidence. It does not invalidate already-published matching receipts:
CI still verifies them and can omit their covered environment. If strict
validation was run separately on the exact clean outgoing head and its receipt
was published and verified, the branch transfer can use `--no-verify` without
repeating that validation. Otherwise, the absence of qualifying evidence leaves
the corresponding CI cells scheduled. The flag itself excludes no environment.

A hook run long enough to select the whole workspace (a workflow-file or
`.config/nextest.toml` change; about 45 minutes on the development Mac,
2026-09-17) can outlive the SSH transport Git opened before the hook started.
The symptom is `Pre-push validation passed.` followed by `git push` exiting
141 (SIGPIPE) with the branch ref unchanged on the remote, while the hook's
own note push of the evidence went through on its own connection. The hook
did not fail and nothing needs bypassing: run `git push` again. The published
receipt already covers the head, so the hook reuses every cell and finishes in
minutes, and the transfer completes. Confirm with `git ls-remote --heads
origin <branch>` after every push rather than trusting the exit code.

Mode intent is as follows; the default `auto` resolves to `strict` or
`scope-only` per push, as described above:

| Mode | Push after local failure | Scope evidence | Complete host outcomes | CI host cells |
|---|---:|---:|---:|---|
| `strict` | No | Yes, before the gates | Pass or fail | Omit qualifying passes; rerun failures |
| `warn` | Yes | Yes, before the gates | Pass or fail | Omit qualifying passes; rerun failures |
| `scope-only` | No tests run | Yes; plan resolved and printed | No | Run all |
| `--no-verify` | Yes; hook does not run | No new evidence | No new evidence | Existing valid receipts still apply |

Do not implement a failing local-evidence job as an upstream dependency that
causes the remaining matrix to skip. Keep failures diagnostic-only and ensure
every remaining OS continues before the final verdict fails.

## Release contract

Release-plz is the sole version/tag/changelog authority. `docs/releases.md` is
the operational guide (App setup, cutting, recovery, dry run); this is the
contract it defines. Every event decision is made by
`scripts/ci/release_path.py` reading `GITHUB_EVENT_PATH`; the job `if:` guards
are a coarse filter, not the authority.

1. **One release job.** `release-publication.yml` `publish` (concurrency
   `r2-release-publication`, non-canceling) is the only route to a tag or
   Release. `evidence-ingest.yml` calls it after certification validates a
   scoped `main` request (a push or re-check; `scoped_request=true`), whatever
   coverage it earned, and its own manual dispatch on the default branch
   reaches it too after a successful ingestion; a full dispatch never does. It runs on the R2 path only. It checks out
   the default branch (not a SHA: release-plz needs `@{upstream}`) and runs
   `release_path.py admit` at that tip, which selects one mode. `draft`
   (an ordinary tip): `release_path.py draft-calculate` (release-plz's
   `--release-draft-report` edit at H, committed in a disposable clone and
   guarded), `draft-content` (spans and deterministic description), the
   `draft-release-notes` action (the only step with `ZAI_API_KEY`;
   `notes.ts draft` then `splice`, `continue-on-error`), `draft-content
   --notes` (byte check plus second guard, restoring release-plz's sections
   on any failure), then, with the App
   token, `release_path.py propose`, which pushes a `release-plz-*` branch
   and opens or maintains the one draft Release PR once its plan is ready on
   all four environments (item 4). `publish` (the tip is the merge of an
   accepted Release PR) and `recover` (an authorized batch with a matching
   tag): `evidence-client release reconcile` over the request and plan (exit
   1, something still to publish, is expected), then `release_path.py
   publish` at the accepted commit. Versions and changelogs reach `main`
   only through that author-accepted Release PR; nothing is published
   until the author merges it.
   The one exception is the client's own first release,
   `evidence-client-cli-v0.1.0`: `evidence-client-bootstrap.yml` (dispatch on
   `main`, same concurrency group, `notes` authority only) proves it from Git
   notes, stores a `client-bootstrap-certificate` artifact before writing the
   tag, and never runs the evidence client; distribution accepts that
   certificate for that tag alone (`docs/distribution.md`). It is retired at
   cutover.
2. **Writes use only a release App installation token**, minted before
   draft maintenance or publication, scoped to this
   repository with contents and pull-requests write. Configuration is
   `RELEASE_APP_ID` (variable), `RELEASE_APP_PRIVATE_KEY` (secret), and
   `RELEASE_APP_BOT_LOGIN` (variable, exact login with `[bot]`). There is never
   a `GITHUB_TOKEN` fallback (its events would not trigger `release:
   published` downstream). Workflow default is `contents: read`; checkouts
   set `persist-credentials: false`; release-plz gets the token as
   `GIT_TOKEN` plus a credential helper injected through `GIT_CONFIG_COUNT`
   in its own environment, so nothing is written to disk or Git config.
3. **Distribution** (`distribute-binaries.yml`) passes `--evidence-client` to
   `distribution.py` when the authority is `r2`, with the bucket's read-only
   credential.
4. **Publication requires a verified Release PR.** `release_path.py admit`
   recovers started batches first and identifies the next operation. Draft
   calculation selects packages at H. After the named release plan passes
   on all four environments, `release_path.py propose` uses live R2 authority,
   a read of main, and the App to open one draft. Its immutable proposal
   record is keyed by pull request number. At A the trusted planner checks
   scoped Cargo, lockfile, and changelog edits with `release-guard`. Its
   comparison projection is the input of `release authorize --accepted-plan`.
   The forge and record proof is `evidence-client release comparison` (Rust;
   `EvidenceClientRunner.comparison` in admission and publication; the
   Python `release_path.py comparison` is gone). In `ci.yml` the `scope` job
   (`pull-requests: read`) prefilters by bot login, builds `release-guard`
   and `evidence-client` from a clone of fetched main in
   `$RUNNER_TEMP/release-trusted`, runs the comparison with `--head` from
   `needs.validation.outputs.head` (a nonzero exit writes an `unavailable`
   document), and plans with the pinned `ci-planner` installed by main's
   `setup-ci-planner` action. It exposes
   `release_classified` (prefilter matched and comparison not `ordinary`),
   set before the planner, so the `release-guard` job (`always()` on that
   flag, `actions: read`, no checkout or build) still runs after a failed
   scope step. It fails on an absent plan artifact, a missing or stale
   `release_comparison`, a non-`conforming` or incomplete projection, and
   writes the escaped summary from jq. Contract tests:
   `ci_workflow_contracts::release_comparison_*` and `release_guard_*`.
   The evidence client pins and checks the plan at H and selects an immutable
   attempt for A (manifest v2 `approval`). Publication reads exact notes at A
   (the new version's changelog section only, never the PR body) and records
   what the forge shows after each package. The read-only distribution
   command verifies the selected manifest and recorded Release.
   Admission: `ordinary` → `draft` only; `conforming` → `publish`;
   `rejected` (e.g. `changelog-input`) or `unavailable` (e.g.
   `record-missing`) → `refused`, exit 1. `recover` re-guards the stored
   `approval.base` against A and keeps A's notes. Draft lifecycle in
   `propose`/`maintain_drafts`: main is checked before opening and again
   after `proposal-put`, closing the run's own draft if it moved; a recorded
   same-H draft is kept with its edits; stale or unrecorded App drafts are
   closed (a failed record write leaves a `record-missing` draft that the
   next same-H attempt replaces). See `docs/releases.md#how-the-draft-is-kept-current`.
5. **Inventory and recovery**: every candidate's remote tag (peeled) and
   Release is classified before any write: `new`, `recovery` (correct tag,
   no Release), `complete`; a tag at another commit, a Release without its
   tag, a draft Release, or any non-404 API error refuses publication
   outright. One release-plz process per package in a fresh clone detached at
   the authorized head; recovery deletes the tag only from that clone and sets
   `git_tag_enable = false`, so release-plz creates the Release and the remote
   tag is never moved. The first failing exit status is kept and the
   inventory is written after the batch. The supported recovery is
   re-running publication on the same head; never `gh release create`.
6. **Dry run** (`release-dry-run`, `workflow_dispatch` from any branch) is the
   only branch-runnable calculation: read-only, no App credentials, and its
   failure stays red while `release-dry-run-{run_id}-{attempt}` keeps the
   diagnostics. Both jobs get release-plz and the `rust-toolchain.toml`
   toolchain through `.github/actions/setup-release-plz`, which builds 0.4.3
   from the upstream tag archive (SHA-256 pinned in the action) with the
   in-repo `release-plz-0.4.3-historical-manifest-path.patch` and
   `release-plz-0.4.3-draft-report.patch`, runs the patches' upstream unit
   tests, `cargo build --locked`, checks the version, and only then saves the
   binary with `actions/cache/save` (key: version, archive SHA, `hashFiles`
   of both patches, toolchain, runner OS/arch). No
   binstall, prebuilt, or unpatched fallback exists.
   The dry run (`release_path.py update`) calculates in one
   environment, `calculation_env`: a temporary `core.attributesFile` with the
   `.gitattributes` `*.ps1 text eol=crlf` rule, so release-plz's history walk
   back past the commit that added `.gitattributes` keeps `scripts/init.ps1`
   clean. Never call `release-plz update` directly from a job.
   Why the patch: git-only reconstruction looks every workspace package
   (eligible or not) up by its current name at its newest tag, and the
   `-v0.1.0` tags of the three packages renamed on 2026-10-03
   (`sniff-detection-cli`, `git-wt-cli`, `darkmatter-lsp`) point at
   `907cd6e`, where they are `sniff-cli`, `worktree-cli`, `dmls`. Published
   tags are never moved, so the patch falls back to the member with the same
   workspace-relative manifest path (current name first; neither is still an
   error), keys the result by the current name, and does the same in the
   `Cargo.lock` comparison. It touches only `next_ver.rs`,
   `registry_packages.rs`, `lock_compare.rs`, never publication;
   `the_release_tool_is_built_from_verified_source_with_the_in_repo_patch`
   holds that. Drop it by deleting the patch and the build steps once an
   upstream release resolves renamed packages.
   Tag-only recovery relies on 0.4.3's local-only `git tag -l` skip and
   separate tag/Release switches;
   `tag_only_recovery_relies_on_the_release_plz_version_it_was_verified_against`
   fails on a pin change until those are re-read upstream.
7. **Temporary allowlist**: `[workspace].release = false` with only
   `sniff-detection-cli`, `git-wt-cli`, and `evidence-client-cli` enabled,
   mirrored by `APPROVED_RELEASE_SET`; the configuration must enable exactly
   that set and a proposal may name only those packages. Widening it is a
   separate change after the first release is verified, editing both.
8. `publish = false` means no crate is published to crates.io. Git tags and
   GitHub Releases are the current package release channel.
   `build-integrations.yml` builds and attaches an archive only for the one
   integration (`arcam-amp-integration`, `eversolo-integration`,
   `sony-receiver-integration`) its exact `{package}-v{semver}` tag names,
   from that tag's commit; any other Release builds nothing.

Do not introduce a second version authority, publish from a feature branch, or
silently turn on crates.io. A new registry, installer generator, signing path,
or binary matrix is a separate design decision whose credentials, target
coverage, checksums, and rollback behavior must be explicit.

Installable binaries are built by `dist` from release-plz's tags in
`distribute-binaries.yml`: GitHub Release archives, the shell installer,
Homebrew, cargo-binstall, npm, and PyPI are implemented, though none is live
until the rollout ledger records it (`docs/distribution.md`). **Planned:** the
PowerShell installer, Windows binaries beyond `evidence-client-cli` (never for
`ci-planner-cli`, which ships no Windows asset by design), and
crates.io publication where a crate's name is free. The design and its open
questions are in `2026-10-03-binary-releases`.

## Verification boundaries

- Package tests use Nextest and canonical `just` recipes; load the
  `rust-testing` skill before changing their gates or tiers.
- OS evidence is environment-specific; load the `os` skill before changing
  platform matrices or claiming an environment cannot be exercised locally.
- CI and release workflow changes require their compact contract suites and
  `actionlint`; they do not justify running every package.
- Preserve the pinned toolchain. Required CI follows `rust-toolchain.toml`;
  floating stable and nightly belong only to their advisory workflows.

### Evidence transition and retirement

Canonical main declares `notes`, `paused`, or `r2`. Use the
[cutover guide](../../../evidence-client/docs/cutover.md) for bootstrap,
paused comparison and rollback. R2 ingestion, certification and publication
use protected workflows. Use the
[retirement guide](../../../evidence-client/docs/retirement.md) to bind each
retirement dispatch to a current pin and protected inventory. See
[manual recovery](../../../docs/cicd/evidence-ingestion.md) for the two
different main dispatch paths.
