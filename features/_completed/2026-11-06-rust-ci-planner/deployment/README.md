# Deployment rehearsal: Rust CI planner

This directory holds the two deployment changes of `2026-11-06-rust-ci-planner`
and their coordinated rollback as patches, the scripts that export and rehearse
them, and the production checklist. Handoff baseline: `f7cc37c24`. Target: the working tree (HEAD
`23da7df11`, where the Phase 5 and Phase 6 work is committed), `features/`
excluded.

| File | What it is |
| --- | --- |
| `export-patches.sh` | Builds the bootstrap, cutover, and rollback trees in temporary Git indexes and writes the patches |
| `bootstrap-hunks.patch` | Committed input: the bootstrap hunks of the five files outside the packages whose diff mixes bootstrap and cutover work |
| `bootstrap-holdback.patch` | Committed input: the package test content the bootstrap leaves out, written bootstrap → final and applied in reverse |
| `bootstrap.patch` | Output: baseline → bootstrap |
| `cutover.patch` | Output: bootstrap → cutover (the working tree) |
| `rollback-hunks.patch` | Committed input: what the rollback changes in the bootstrap's own files so the scope-receipt transport stays retired (`ci.yml`, the hook, their tests, and the comments and docs that described the receipt as live) |
| `rollback.patch` | Output: cutover → rollback, the **coordinated rollback** (see "Rollback") |
| `trees.env` | Output: the baseline, bootstrap, cutover, and rollback tree IDs that `rehearse.sh` checks |
| `rehearse.sh` | The bounded, self-cleaning fixture rehearsal (steps a–h below) |
| `rollback.stat`, `rollback.files` | Output of `export-patches.sh`: the rollback's file inventory (`--stat`, `--name-status` of `rollback.patch`) |

## How to run

```bash
bash features/2026-11-06-rust-ci-planner/deployment/export-patches.sh
bash features/2026-11-06-rust-ci-planner/deployment/rehearse.sh
# Keep the temporary directory and its logs.
KEEP=1 bash features/2026-11-06-rust-ci-planner/deployment/rehearse.sh
# Put the Cargo cache or the build copies elsewhere (all must be outside the repository).
REHEARSE_TARGET=/big/disk/rb-target REHEARSE_SRC=/big/disk/rb-src \
    REHEARSE_ROLLBACK_SRC=/big/disk/rb-rollback-src bash …/rehearse.sh
```

Both scripts can be rerun. Rerun the export after any change to the working
tree. The rehearsal checks the trees named in `trees.env`, so an export older
than the working tree fails at step e rather than passing silently.

Requirements: bash, Git 2.32 or later, Python 3.11 or later (for `tomllib`),
`cargo` with `cargo-nextest` and `clippy`, `jq`, `xz` support in Python's
`tarfile`, and PyPI access for the pinned distribution venv
(`scripts/distribution/pinned-python.sh`).

### Where it builds, and how long it takes

All Rust in the rehearsal is compiled from the **bootstrap tree** (steps b2–f)
or the **rollback tree** (step g), never from the main checkout, and never into
the main checkout's `target/`:

- `REHEARSE_TARGET` (default `~/.cache/rb-rehearse-target`) is the
  `CARGO_TARGET_DIR`. It persists, so registry crates compile once.
- `REHEARSE_SRC` (default `~/.cache/rb-rehearse-src`) is the build copy: the
  bootstrap tree extracted at one fixed path. Cargo keys workspace crates by
  their absolute path, so a fresh `mktemp` copy per run would rebuild every
  workspace crate every time. The copy is reused while its tracked files are
  still exactly `BOOTSTRAP_TREE` (ignored test output such as `target/`
  fixtures and `__pycache__` does not count), and re-extracted otherwise, which
  gives every file a new mtime so Cargo rebuilds the workspace crates.
- `REHEARSE_ROLLBACK_SRC` (default `~/.cache/rb-rehearse-rollback-src`) is the
  same kind of build copy for `ROLLBACK_TREE`, where step g builds and tests the
  rolled-back hook and workflow contracts.

Measured on macOS (Apple silicon), 2026-11-26, full runs with every step passing:

| Part | Cold (empty target, new build copy) | Warm (rerun, same bootstrap tree) |
| --- | --- | --- |
| export | about 2 s | about 2 s |
| step b2 Rust (4-package nextest, replay, clippy, `repo-deps` check and L1, workflow contracts) | 151 s | about 60 s |
| step b2 Python suites (`test_affected_scope.py` alone: about 260 s, 741 tests) | 319 s | 327 s |
| step g rollback (scope-step tests about 48 s, then `repo-deps` and `test-toolkit` clippy, `repo-deps` L1, workflow contracts from the rollback build copy) | not measured separately (first build of the rollback copy) | 35 s for the Rust part |
| whole rehearsal | 633 s (before step g gained its build) | 574 s (2026-11-26, with step g) |

"Cold" here means an empty `REHEARSE_TARGET` and a new build copy. This host
compiles through a global `rustc-wrapper = "kache"`, whose store was warm, so a
host without a compiler cache should expect the Rust part to take several
minutes longer (an earlier build without reusable outputs took about 2 minutes
for the four packages' tests alone). The Python planner suite dominates and does
not cache: its `RealWorkspaceTestInputTests` scan the real workspace once per
declared input. One standalone run of it, beside other builds, took over 25
minutes. A new export with a different bootstrap tree costs one re-extraction
(the workspace crates rebuild), not a cold registry build.

### What `export-patches.sh` does

1. It reads the ordinary index's entries (`git ls-files --stage`) and its file hash, and never writes to it.
2. Bootstrap index: `read-tree f7cc37c24`, then `git add` of the whole-file and whole-directory bootstrap paths (including `ci-planner/` and `evidence-client/`, deletions included), then `git apply --cached bootstrap-hunks.patch`, then `git apply --cached -R bootstrap-holdback.patch`. The holdback may name only package test files.
3. It checks that every line `bootstrap-hunks.patch` adds exists in that file's target state (the working tree, or HEAD for a file the cutover deletes). This stops the bootstrap from carrying a change that the cutover reverts.
4. Cutover index: it starts from a copy of the ordinary index (only to reuse the stat cache), runs `git add -A` on everything outside `features/`, and resets `features/` to the baseline.
5. It checks that `ci-planner/` and `evidence-client/` differ between the bootstrap and cutover trees in exactly the held-back files, so the released source is final in the bootstrap.
6. Rollback index: `read-tree` of the bootstrap tree, then `git apply --cached rollback-hunks.patch`. The hunks may touch neither package directory nor `features/`.
7. It writes the three patches (`--binary --full-index --no-renames`, with prefix config pinned), `rollback.stat`, `rollback.files`, and `trees.env`, then lists any untracked files the export carries.
8. It fails if the ordinary index's entries changed. A changed index file with identical entries is only a NOTE, because another process refreshed its stat data.

New blob and tree objects go into the repository's object store. No ref, index,
or working-tree file is written.

### What `rehearse.sh` does

The rehearsal works in a `mktemp -d` copy made with `git archive f7cc37c24 | tar -x` and `git init`. It is not a
worktree. Git commands in the copy run with no global or system configuration and no hooks. Each step prints
PASS or FAIL, and the first failure stops the run (the temporary directory is then kept for its logs). FINDING
lines report facts that the script has checked and that a reviewer must decide on. They never fail the run.

| Step | What it proves |
| --- | --- |
| setup | The archived copy's tree equals the baseline tree |
| a | `bootstrap.patch` passes `--check` and applies, and the tree equals `BOOTSTRAP_TREE` |
| b | Every planner caller still runs `affected_scope.py`. The scope note is still fetched and verified (`ci.yml`) and recorded and published (hook), all through `local_evidence.py`; `evidence-client/lib/src/scope.rs` is gone and nothing live calls the client's removed `scope-record`/`scope-verify`. No workflow or recipe installs or runs the Rust planner. The sweep requires a plan-aware client. The registrations are present (`release-plz.toml`, `APPROVED_RELEASE_SET`, `rollout.json`, `deployment.yaml`, `distribution.py`, `toolchain.rs`, the five suite registries) |
| b2 | **Bootstrap build and test**, in the build copy: `cargo nextest run` of `ci-planner`, `ci-planner-cli`, `evidence-client`, `evidence-client-cli` (every test passes); the Rust corpus replay (`just reference-replay`'s command); `cargo clippy --all-targets -D warnings` over the four packages; `cargo check -p repo-deps --all-targets` and `repo-deps`'s L1 tests without the slow set; `tools/test-toolkit`'s `ci_workflow_contracts`. Then, in the fixture copy: `test_affected_scope.py` (whole suite), `test_setup_ci_planner.py` (whole suite), `test_release_path.py`, `test_distribution.py` and `test_inspect.py` (pinned venv), the 51 release-path driver cases, and the 19-case Python corpus replay against a `ci-build` built from the bootstrap |
| c | Builds `ci-planner-cli` and `evidence-client-cli` from the bootstrap build copy and checks the planner has `select`, `apply`, `context`, `resolve`, `project`, `compatibility`. Makes a mock Release with four `.tar.xz` archives (the host's holds the bootstrap-built binary), provenance, the Release document, and the compatibility report. Generates the pin twice with the **bootstrap tree's own** `ci_planner_pin.py` (byte-identical) and checks it. Installs it through `install.py` from a `file://` base URL, then reinstalls (reused). Runs a smoke with `env -i` and a `PATH` that holds only failing `cargo`/`rustc`/`rustup`/`git`/`python3`/`python`/`ci-build` shims (`--version`, `compatibility --json` equal to the pin, `project --plan`), and no shim runs. Rejections: a same-size tampered archive (`digest mismatch`) and a pin naming another build's compatibility (`compatibility mismatch`). Each exits 1 with nothing exported and no install directory |
| d | The bootstrap-built `evidence-client compatibility` passes the bootstrap's own sweep guard (the `jq` expression read from its `evidence-maintenance.yml`). Protected sweep certificate: 8 `evidence-client` L1 tests on the `MemoryStore` fake, from the bootstrap source, listed below |
| e | `cutover.patch` applies, and the tree equals `CUTOVER_TREE`. Adding the mock pin adds exactly `A .github/ci/ci-planner-pin.json`, and the cutover tree's own generator reproduces the bootstrap-generated pin byte for byte. The six retired files are absent, and `ci.yml` and `release-publication.yml` install the pinned planner. Every `affected_scope.py` and `refs/notes/ci-local/scope` mention is classified as historical fixture, docs, comment, negative refspec, or test. Any `LIVE` mention fails the step |
| f | Conflict retry: 5 `evidence-client` L1 tests and 1 planner reader test, from the bootstrap source, listed below |
| g | **Coordinated rollback.** `rollback.patch` applies (after the pin is removed), and the tree equals `ROLLBACK_TREE`; `rollback.files` is its inventory, and the rollback differs from the bootstrap in exactly the files of `rollback-hunks.patch`. Every planner caller runs `affected_scope.py` again and nothing installs the Rust planner. The scope job's notes fetch is the cutover's byte for byte (notes authority only, `'^refs/notes/ci-local/scope'` excluded). No workflow, recipe, hook, or tool fetches, verifies, records, or publishes a scope receipt (the step e classifier, plus a hook-source check). Evidence is qualified by the evidence client under `r2` and by `local_evidence.py verify` only under `notes`. Then, with a **matching historical receipt** attached to the head, the rollback's own scope-step tests run the scope job's real steps against the real Python planner: the receipt binds the request's base, head, tree, event, and generation (as the hook recorded it, and with a pre-retirement projection), the retired `scope-verify` accepts it, and still scope is calculated afresh, no step consults or records a receipt, and no note is written. The same two tests against the bootstrap's `ci.yml` fail with `local (refs/notes/ci-local/scope @ …)`, which shows the receipt would have been adopted. Then the whole `WorkflowScopeStepTests` class, and from the rollback build copy: clippy `-D warnings` over `repo-deps` and `test-toolkit`, `repo-deps` L1 (slow set excluded; it includes the hook tests that no mode records or publishes a receipt and that real-Git pushes leave no scope ref locally or on the remote), and `ci_workflow_contracts` (including `no_workflow_reads_or_publishes_the_retired_scope_receipt`) |
| h | The temporary directory is removed on exit (the build copy and Cargo cache persist) |

The `evidence-client` CLI cannot target a local store: `config::check_endpoint`
accepts only an `https://` origin. So steps d and f run the narrowest
existing library tests on the L1 fake, which drive the same
`certify_retention` and `PlanPublication` code the protected jobs run.

- Step d (`evidence-client --test l1`): `retention_plans::{plans_cited_only_by_digest_are_kept,
  a_plan_supersession_survives_in_the_stored_sweep_and_certificate,
  a_selection_is_kept_until_its_lookup_is_gone_for_two_sweeps,
  a_lookup_written_during_the_sweep_keeps_the_selection, a_partial_listing_of_plans_deletes_nothing,
  an_unreadable_lookup_protects_every_plan_and_nothing_else, conflict_markers_are_never_deleted,
  a_clean_store_is_certified_with_nothing_withheld_and_every_plan_counted}`. The last asserts that a sweep
  over a published selection and lookup records `plans.withheld == []` and counts every plan object.
- Step f: `plan_publication::publication::{a_conflicting_selection_keeps_the_original_lookup_and_records_one_immutable_marker,
  bytes_are_stored_before_the_lookup_and_a_repeat_is_the_same_publication,
  a_concurrent_producer_of_the_same_selection_is_an_idempotent_success}`,
  `plan_publication::inbox_ingestion::{a_durable_conflict_is_acknowledged_and_its_marker_survives_the_branch,
  an_untrusted_or_unbound_submission_is_never_a_candidate_or_a_conflict}`, and on the reader side
  `ci-planner --test l1 admission::…::a_conflict_marker_disables_reuse`.

### Portability

The scripts use portable bash and POSIX tools: no `sed -i`, no `readlink -f`,
`sed -E` instead of `\|`, `awk` `index()` instead of hex escapes, and no `grep -q` reading a pipe under
`pipefail`. `CDPATH` is unset. Both pass `shellcheck -S warning`. The full
rehearsal ran on macOS (BSD userland). An earlier `export-patches.sh` (before
the package directories and the holdback were added) also ran in a
`debian:bookworm-slim` container with GNU tools; the current version was not
rerun there. The full rehearsal was not run on Linux.

## Change boundaries

The production sequence releases `ci-planner-cli` and a plan-aware
`evidence-client-cli` from the bootstrap tree, pins those assets, and only then
lands the cutover. So the bootstrap carries the **final shipped source of both
released packages**, while every workflow, hook, and recipe still runs the
Python planner and the scope note stays live.

### Bootstrap (184 files, tree `68f48aa524…`)

`bootstrap.patch`: 184 files, 24091 insertions, 2148 deletions.

| Area | Files | Content |
| --- | --- | --- |
| `ci-planner/**` | 63 | Final library, CLI, build script, tests, fixtures, justfile, README and `docs/`, less the holdback below. Its `lib/src` (including the embedded suite registry), `Cargo.toml` and `build.rs` are byte-identical to the cutover's, so the implementation digest is the cutover's |
| `evidence-client/**` | 102 | Final library (plan transport, publication, retention over `plans/`; `scope.rs` deleted), CLI (`scope-record`/`scope-verify` removed), tests, fixtures, README and `docs/` (`plan-transport.md` added, `scope.md` deleted) |
| `.github/actions/setup-ci-planner/`, `scripts/ci/ci_planner_pin.py` | 3 | Setup action and pin tools |
| Release registration | 6 | `release-plz.toml`, `.github/distribution/rollout.json`, `docs/deployment.yaml`, `scripts/ci/distribution.py`, `scripts/distribution/build.sh`; `APPROVED_RELEASE_SET` in `scripts/ci/release_path.py` (hunk) |
| Suite registration of `test_setup_ci_planner.py` | 3 | Hunks in `scripts/Cargo.toml`, `scripts/ci/affected_scope.py`, `scripts/ci/test_affected_scope.py` |
| Tests of the above | 6 | `scripts/ci/{test_setup_ci_planner,test_distribution,test_release_path}.py`, `scripts/distribution/test_inspect.py`, the release-path `driver.py`, the allowlist contract hunk in `tools/test-toolkit/tests/ci_workflow_contracts.rs` |
| Sweep guard | 1 | `.github/workflows/evidence-maintenance.yml` (its whole diff) |

Not carried: `Cargo.lock` and the root `Cargo.toml` (see coupling below),
`biscuit-hash` and `sniff` (unchanged since the baseline), and every other
workspace file.

Documentation rule: the two package directories ride the bootstrap whole, docs
included, so the released packages' docs describe the released code (the
baseline's `evidence-client/docs/scope.md` would describe a removed module).
Package docs that describe consumers (for example `ci-planner/docs/installation.md`
on `ci.yml`) are therefore one change ahead of the workflows. All Markdown
outside the two packages rides the cutover; the export refuses a Markdown path
in its whole-file list.

`bootstrap-hunks.patch` now covers only the five files outside the packages
(`scripts/Cargo.toml`, `scripts/ci/affected_scope.py`, `scripts/ci/release_path.py`,
`scripts/ci/test_affected_scope.py`, `tools/test-toolkit/tests/ci_workflow_contracts.rs`).
Its former `ci-planner/` hunks are superseded by the whole package.

### The holdback (`bootstrap-holdback.patch`)

The final suite registry, embedded in the planner (`tables/suite_registry.json`,
covered by the implementation digest), registers the cutover's Python suites
and no longer registers `test_affected_scope.py` or `test_build_key.py`. Four
ci-planner tests compare that registry, or the planner's policy, with the
**live checkout**, which in the bootstrap is still the Python planner's
workspace:

- `policy::suites_every_registered_python_suite_names_a_shipped_file` (the bootstrap lacks
  `test_ci_planner_launcher.py`, `test_companion_suites.py`, `test_diff_scope.py`);
- `policy::corpus_every_registered_owner_is_a_workspace_member_and_claims_its_suites` and both real-workspace
  tests in `workspace_audit.rs` (`repo-deps` still declares `test_affected_scope.py`, which the registry does not know).

These tests ride the cutover with the workspace switch they audit. The
holdback removes the two `policy.rs` tests with the `SuiteOwnershipCorpusTests`
helpers only they use, `mod workspace_audit;` from `lib/tests/l1/main.rs`,
and the whole of `workspace_audit.rs` (a port of the Python suite classes
`ArchiveInventoryClosureTests` and `RealWorkspaceTestInputTests`, which keep
running in the bootstrap's `test_affected_scope.py`). No shipped source is held
back; the export enforces both.

### Cutover (120 files, tree `1447db1a57…`)

Everything else in the working tree outside `features/`: every consumer switch
(workflows, `just/ci-local.just`, the hook, seed, cross-check, release path),
the deletion of the Python planner and the scope-note glue, the migrated Python
suites, `Cargo.lock` and `scripts/Cargo.toml`'s `ci-planner` dependency, the
held-back ci-planner tests, and all documentation outside the two packages. The
real `.github/ci/ci-planner-pin.json` is not in the patch. Production step 2
generates it, and it lands with this change.

Rollback (`rollback.patch`, cutover → rollback, tree `935d47af6e…`): 119
files, 27143 insertions and 7430 deletions; 6 re-added, 14 removed, 99
modified. See `rollback.stat`
and `rollback.files`. It is not `git apply -R cutover.patch`; see "Rollback".

## Coupling decisions

Each was determined by building and testing the bootstrap tree (step b2), not
by reading alone.

1. **`repo-deps` against the final libraries.** The baseline `scripts/` uses
   `evidence-client` (`recording`, `migration`, `activation`, `qualification`,
   `run_records`, and others) but never `evidence_client::scope` or
   `ci_planner`. `cargo check -p repo-deps --all-targets` and its 1160 L1 tests
   (slow set excluded) pass unchanged. **Decision: carry nothing from
   `scripts/`** beyond the registration hunk. `Cargo.lock` stays at the
   baseline: its only change in the working tree adds `ci-planner` and
   `biscuit-file` to `repo-deps`, which is cutover work. Alternatives not
   needed: carrying the `ci-push` planner hunks, or keeping a removed API.
2. **Removed `scope` subcommands and `evidence_client::scope`.** Every live
   bootstrap path records and verifies scope receipts through
   `scripts/ci/local_evidence.py scope-record|scope-verify` (Python), never the
   client: `ci.yml`, the hook (`scripts/ci-push/review.rs` runs `local_evidence.py`),
   and their tests. The client's notes migration only moved `Revisions` into
   `migration::notes`. **Confirmed: nothing to keep.** Step b asserts it.
3. **The suite registry.** Embedded and digest-covered, so it must be final.
   **Decision: hold back the four checkout-agreement tests** (above).
   Alternatives rejected: a bootstrap-specific registry (a different
   implementation digest from the cutover, so the pinned asset would not match
   the cutover's checkout); switching `repo-deps`' companion suites to the
   final list in the bootstrap (it would stop scheduling `test_affected_scope.py`
   and `test_build_key.py` while the Python planner is live, and the Python
   planner's own registry would then refuse the new names); leaving the tests
   red (the bootstrap's `ci-planner` L1 cell would fail `ci-gate`).
4. **Maintenance and ingestion workflows.** The cutover changes two:
   - `evidence-maintenance.yml`: one step that runs `evidence-client compatibility`
     and refuses the sweep unless the client advertises `plan_context` 1,
     `plan_supersession_page` 1, and `sweep_manifest` ≥ 3. It depends on the
     evidence client alone. **Moved into the bootstrap**, so the step-2 sweep
     cannot certify with a client that would not classify `plans/`. The
     existing workflow contract (`!cancelled() && steps.setup.outcome == 'success'`)
     still holds. Step d shows the bootstrap-built client passes it.
   - `evidence-ingest.yml`: a step that reports the shared selection handoff
     from the scope job's pristine selection artifacts. Those exist only once
     the Rust planner runs in CI. **Left in the cutover.**
   - `evidence-client-bootstrap.yml` changes only its planner call to
     `ci-planner.sh`. **Left in the cutover**; the bootstrap keeps the Python call.
5. **Generations the bootstrap's Python reads.** The final client keeps the
   resolved-plan generations (10, 11 when active) and writes
   `retention_certificate` 2 and `sweep_manifest` 3. No bootstrap Python or
   workflow parses those R2 documents (the `tools/evidence-store` tables of the
   same name are the separate service). `test_schema.py` (its drift check reads
   `evidence-client/lib/src/contracts.rs`), `test_evidence_client.py`,
   `test_setup_evidence_client.py`, and `test_local_evidence.py` pass in the
   bootstrap.
6. **`tools/evidence-store` parity fixtures** change in the cutover because the
   Python `hosted_observations` identities change there. The evidence client's
   own parity tests pass on the baseline fixtures, so they stay in the cutover.

## Rollback

The plan's coordinated rollback **keeps R2 verification and uses fresh
Python-calculated scope without scope-note reuse or publication**.
`rollback.patch` is that change. Applied to the cutover, it gives
`ROLLBACK_TREE`: the bootstrap tree plus `rollback-hunks.patch`. So every
planner caller the cutover switched runs `scripts/ci/affected_scope.py` again,
while the scope-receipt transport the cutover retired stays retired.

```mermaid
flowchart LR
    Cutover[cutover tree] -->|"rollback.patch"| Rollback[rollback tree]
    Bootstrap[bootstrap tree] -->|"rollback-hunks.patch"| Rollback
    Cutover -.->|"git apply -R cutover.patch<br/>(not the rollback: restores scope-note selection)"| Bootstrap
```

A plain `git apply -R cutover.patch` is **not** the rollback. It returns the
bootstrap exactly, and the bootstrap's `ci.yml` fetches
`refs/notes/ci-local/scope` under `r2` and adopts a matching receipt as a pull
request's plan, and its hook records and publishes receipts again. Receipts
the hook published before the cutover stay on origin, so that reverse would
put historical scope back into selection.

What the rollback keeps from each side:

| Site | Bootstrap (`git apply -R`) | Rollback (`rollback.patch`) |
| --- | --- | --- |
| Planner callers (`ci.yml`, `release-publication.yml`, `just/ci-local.just`, `release_path.py`, `seed.py`, `cross-check.sh`, the hook's `review.rs`) | Python planner | Python planner |
| Scope job's notes fetch | `r2`: fetches `refs/notes/ci-local/scope`; `notes`: every `refs/notes/ci-local/*` | the cutover's step: `notes` only, with the `'^refs/notes/ci-local/scope'` exclusion; nothing under `r2` |
| Ordinary pull-request scope | `local_evidence.py scope-verify` adopts a receipt that matches `{base, head, tree, event, generation}` | always calculated afresh; no step calls `scope-verify` |
| Hook | `record_scope` (`scope-record`) and `publish_scope` write and push a receipt in every mode and authority | neither exists; no mode records or publishes a receipt |
| Evidence qualification | evidence client under `r2`; notes verifier only under `notes` | unchanged |
| Released packages | final | final (the hunks may not touch them) |

`rollback-hunks.patch` changes only these files of the bootstrap:

- `.github/workflows/ci.yml`: the cutover's notes-fetch step, and the scope
  step without the receipt branch (selection always runs, and the toolchain is
  always set up before it);
- the hook (`scripts/ci-push/{evidence,host,mod,review}.rs`): no
  `ScopePublication`, `publish_scope`, `PushSession::publish_scope_note`,
  `record_scope`, `ScopeReceipt`, or `SCOPE_NOTES_REF`; `git.rs` keeps
  `attach_note`, which nothing but its own test calls, and its module comment
  says so;
- tests of that behavior: `scripts/ci-push/tests/{orchestration,parity}.rs`,
  `scripts/ci-push/integration/{parity,push,launcher,evidence_fixture,fixture}.rs`,
  `scripts/ci/test_ci_local.py` (`WorkflowScopeStepTests`), and
  `tools/test-toolkit/tests/ci_workflow_contracts.rs`
  (`no_workflow_reads_or_publishes_the_retired_scope_receipt`);
- the comments and docs that described adoption or publication:
  `scripts/ci/local_evidence.py`, `scripts/ci/schema.py`,
  `scripts/ci/affected_scope.py`, `scripts/ci/cell_contract.py`, and
  `.github/workflows/_package-ci.yml` (comments), the pre-push stub planner's
  comment, `.github/ci/README.md` (the post-merge note, the `scope` job row,
  "Local environment evidence", the validation receipt, the plan-version
  note), `docs/topics/ci-cd.md` (the hook's scope paragraph, modes, state
  table, flow diagram, generation outputs, the planned-change list),
  `.claude/skills/rust-devops/ci-cd.md`, `.github/ci/schemas/README.md` and
  `docs/cicd/schema-versions.md` (the receipt marked retired, read only as
  history), `docs/cicd/release-planning.md`, and `docs/dependencies.md`.

`local_evidence.py` keeps `record_scope`/`verify_scope` and their
subcommands. Nothing in the rollback calls them; the scope-step tests use
`scope-verify` as the oracle that their historical receipt would have been
adopted, and `test_local_evidence.py` keeps covering them. Version-history
rows and docstrings that record how the receipt behaved while it was live are
left as history.

To change the rollback, edit a bootstrap-tree copy, write the bootstrap →
edited diff over `rollback-hunks.patch`, and rerun `export-patches.sh`.

## Findings from the rehearsal

1. **Resolved: the bootstrap now produces the asset the cutover pins.** The
   bootstrap-built planner has `context` and `resolve`, its corpus replay passes,
   `test_setup_ci_planner.py` passes in full (45 tests, including
   `DriftTests.test_the_checkout_advertises_readable_generations`), and the
   bootstrap tree's own `ci_planner_pin.py` pins it; the cutover tree's generator
   reproduces that pin byte for byte.
2. **The handoff baseline is not on `main`.** `origin/main` (`e94a4a2ea`) has no `ci-planner` package, and
   `f7cc37c24` is 127 commits past their merge-base. `bootstrap.patch` does not apply to `origin/main`
   (`release-plz.toml`, `rollout.json`, `distribution.py`, and the missing package files). Landing the
   bootstrap means first merging this branch up to the bootstrap. (Recorded 2026-11-25; not rechecked.)
3. **Resolved: the rollback keeps the scope-note transport retired.** The earlier rehearsal reversed
   `cutover.patch`, which restores scope-note selection. Step g now applies the dedicated `rollback.patch`
   (see "Rollback").
4. **Publication is not gated on the certificate in code.** The rule that automatic plan publication begins only
   after a plan-covering certificate is recorded holds only by order: selections are produced only after the
   cutover lands, and the sweep runs before it. No check reads the certificate. The sweep itself now refuses a
   client that is not plan-aware (coupling decision 4).
5. **The evidence-client pin must land before the cutover.** The plan has both pins land in the cutover
   (step 3). But `evidence-maintenance.yml` installs whatever `.github/ci/evidence-client-pin.json` main holds
   (the dispatch has no pin input), and without that pin the authority reader is skipped, the authority is
   `paused`, and no sweep runs. Neither main nor the working tree has the pin. So step 2 needs a **pin-only
   change on main** that adds the plan-aware evidence-client pin before the sweep; the cutover then adds only
   the planner pin. Every bootstrap workflow that uses `setup-evidence-client` then runs the final client,
   whose CLI is the baseline's less `scope-record`/`scope-verify` (which none of them call).
6. **Not rehearsed in the bootstrap copy:** the TypeScript suites and the other packages' tests (unchanged
   by the bootstrap apart from `tools/test-toolkit`, whose `ci_workflow_contracts` step b2 runs). The
   bootstrap's own CI runs them.
7. Fixed: `ci-planner/lib/tests/l1/decisions.rs` and `scripts/ci-push/tests/orchestration.rs` ended with a
   blank line, so `git apply` warned "new blank line at EOF". Phase 6 trimmed both files, so the patches now
   apply without the warning.

## Production checklist

This maps onto the plan's "Production acceptance sequence". Statuses were read on 2026-11-25 with read-only
`gh api` and `gh secret|variable list` calls. Only names were read, never values. They were not reread for this
revision.

| # | Prerequisite | Where | Status |
| --- | --- | --- | --- |
| 1 | R2 evidence authority | `python3 scripts/ci/evidence_client.py authority` | **`paused`**: main has no `.github/ci/evidence-authority.json` (HTTP 404 at `e94a4a2ea`). The branch's copy says `notes` |
| 1 | Protected `evidence-operator` environment | repository environments | Present; deployment branch policy `main` only; no required reviewers; admins can bypass |
| 1 | Writer credential (ingestion, sweep, release) | `evidence-operator` secrets | `EVIDENCE_R2_ACCESS_KEY_ID`, `EVIDENCE_R2_SECRET_ACCESS_KEY` present. **`EVIDENCE_R2_ENDPOINT`, `EVIDENCE_R2_BUCKET` missing** (12 workflow references) |
| 1 | Read credential (scope job) | repository secrets | **`EVIDENCE_R2_READ_{ENDPOINT,BUCKET,ACCESS_KEY_ID,SECRET_ACCESS_KEY}` missing** (22 references) |
| 1 | Release App | `release-publication.yml` `publish` job (`environment: evidence-operator`) | **`RELEASE_APP_ID` (variable), `RELEASE_APP_BOT_LOGIN` (variable), `RELEASE_APP_PRIVATE_KEY` (secret) missing**, in the environment and at repository level |
| 1 | Bootstrap merged to main with the Python planner and scope note live | `bootstrap.patch`; this rehearsal, steps a–b2 | Boundary corrected and rehearsed (final packages, holdback, sweep guard). **Blocked by finding 2**: main must first be brought up to the baseline |
| 1 | Four-environment L1 evidence for `ci-planner`, `ci-planner-cli`, `evidence-client`, `evidence-client-cli` at the release tree | post-merge lane, `just ci-seed` | Not started (needs the authority and the merge). Rehearsed on macOS only (step b2) |
| 1 | Release cut from the bootstrap tree | `evidence-client-cli`: first release through `evidence-client-bootstrap.yml` (Git-note proof), later ones through `release-publication.yml`; `ci-planner-cli` through `release-publication.yml` | Not started |
| 2 | Asset floors | `.github/distribution/build-images.json` (`max_glibc` 2.35, `macos.deployment_target` 15.0, runners `macos-15`, `macos-15-intel`, `ubuntu-22.04`, `ubuntu-22.04-arm`); `dist-workspace.toml` `[dist.min-glibc-version]` 2.35; `scripts/ci/distribution.py` `MIN_GLIBC` | Configured, unchanged since the baseline. Not exercised here: the mock asset is a local macOS debug build of the bootstrap tree |
| 2 | Planner pin from real provenance | `python3 -I scripts/ci/ci_planner_pin.py generate … --out .github/ci/ci-planner-pin.json`, then `check` (the bootstrap's own tool) | Rehearsed with mock provenance of a bootstrap-built binary (step c) |
| 2 | **Plan-aware evidence-client pin on main, before the sweep** | `python3 -I scripts/ci/evidence_client_pin.py generate --provenance … --compatibility … --release … --commit … --archives … --out .github/ci/evidence-client-pin.json`, then `check`; landed as a pin-only change on main (finding 5) | Not started; no pin exists on main or in the working tree. The bootstrap-built client passes the sweep guard (step d) |
| 2 | Toolchain-free smoke of the published planner asset | step c's shim `PATH` | Rehearsed on the mock asset |
| 2 | Protected sweep certificate with complete `plans/` coverage (`plans.withheld` empty), recorded before publication | dispatch `evidence-maintenance.yml` on main with `expected-main`; it needs the r2 authority, both writer secrets, and the evidence-client pin above; its guard refuses a client that is not plan-aware | Rehearsed on the L1 fake (step d), including the clean-store certificate test |
| 3 | Cutover with the planner pin, all consumers and scope transport in one change | `cutover.patch` + `.github/ci/ci-planner-pin.json` | Rehearsed (step e). The first trusted main run, an ordinary PR plan, and a scope-only submission through admission are live-only checks |
| 3 | Failed install or recalculation fails scope before dispatch | `install.py` refusals; `prebuilt_smoke::a_failed_recalculation_emits_nothing_and_fails` | Rehearsed (step c; the latter runs in step b2's `ci-planner-cli` suite) |
| 3 | Coordinated rollback: Python planner, R2 qualification kept, no scope-note fetch, adoption, or publication | `git apply rollback.patch` on the cutover, plus deleting `.github/ci/ci-planner-pin.json`; never `git apply -R cutover.patch` | Rehearsed (step g), with a matching historical receipt present |
