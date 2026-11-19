---
kind: feature
name: python-retirement
date: 2026-11-06
status: draft-spec
depends-on:
  - 2026-11-13-r2-evidence
  - 2026-11-06-rust-ci-planner
  - 2026-11-06-os-failure-reports
  - 2026-10-27-release-process
next_spec: 2026-10-26-change-detection
$schema:
  status: |-
    enum(
        draft-spec,
        finalized-spec,
        planned,
        implemented,
        review-findings,
        human-in-the-loop,
        completed,
        on-hold,
        abandoned
    ) -> an indicator of progress for this specification
  reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
  reviewed_by: string -> the agent and model used in the spec review
  reviewed_on: date -> the date the spec was reviewed
  review_iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented_by: string -> the agent who implemented the plan
reviewed: false
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-12
review_iterations: 0
implemented: false
needs_rulings: true
required_rulings:
  - id: evidence-client-feature-level
    question: >-
      Which `repo-deps` feature level may link `evidence-client`? It has no
      feature gating (only `test-fixtures`), and `2026-11-13-r2-evidence`
      placed it under `local-tools` only, keeping `build-tools` light.
    recommendation: >-
      Keep it out of `build-tools`. Hosted-cell tools built at `build-tools`
      that need evidence decisions call the pinned evidence-client CLI that
      r2 already provisions; only `local-tools` binaries link the library.
  - id: audit-job-discovery-owner
    question: >-
      Ruling `lost-runner-identity` keeps two name readers in Rust, one of them
      coverage-audit discovery in `reuse_validation.py::AUDIT_JOB`. Its
      intended porter (`2026-11-06-rust-evidence-client`) is abandoned and r2
      deletes `reuse_validation.py` without naming that reader. Who owns it?
    recommendation: >-
      `2026-11-13-r2-evidence` owns it as part of retiring
      `reuse_validation.py`. This spec only verifies at inventory time that a
      Rust reader exists with the ruling's semantics, and records a missing
      one as a blocker rather than porting it from deleted Python.
rulings:
  - id: lost-runner-identity
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      Keep both name readers in Rust, parsing only stored matrix values and checking them against the plan. This explicitly continues the `display-name-reader-scope` exception for those two readers; it works even when a runner is lost before uploading anything.
---

# Retire Python from repository automation

## Revision of 2026-11-19

`2026-11-18-evidence-pipeline-readiness` audited this spec against the branch
and against `2026-11-13-r2-evidence`, whose revision and rulings of
2026-11-19 change what is left to retire. This refresh does not change the
outcome; it changes the inventory and the conditions for starting:

- **r2 deletes part of the old list.** r2's Phase 8 deletes
  `local_evidence.py`, `observation_notes.py`, `hosted_observations.py`,
  `reuse_validation.py`, and `evidence_index.py`; its Phase 9 deletes
  `tools/evidence-store/` entirely, including `cli/capture-parity.ts`. None
  of these is ported or deleted here. r2 is now a `depends-on` prerequisite.
- **`2026-11-06-rust-evidence-client` is abandoned**, absorbed by r2.
  Statements below that relied on it now rely on r2.
- **`2026-10-27-release-process` is shrinking** to pinned-test fixes,
  `release-guard`, and a `release prepare` command that opens a pull request;
  its proposal flow is dropped. There is no `release/` crate on the branch.
- **Already landed:** `biscuit-hash` has its optional `sha256` feature
  (commit `9cb57087f`); nothing here adds it again.
- **Start conditions are now requirements** (see *Start conditions*): r2's
  Phase 8 complete and the Python planner gone. This spec never ports the
  planner.
- **Feature level of `evidence-client`** in `repo-deps` and the owner of
  coverage-audit job discovery are open (`required_rulings`).

## Why

The original inventory estimated about 21,000 lines of Python source and
34,000 lines of Python tests under `scripts/`. Those figures describe the
starting point, not the amount left after the prerequisite ports. This feature
removes the remaining interpreter requirement from repository development,
testing, CI, hooks, releases, and distribution.

**Reader's note:** the original list named mostly CI helpers, but active
release, distribution, schema-generation, and dependency-report commands also
use Python. They must be included to deliver the stated outcome. This is a
language migration; it does not authorize new release channels, different
test scope, or changes to evidence and merge policy.

The prerequisites `2026-11-13-r2-evidence`, `2026-11-06-rust-ci-planner`,
`2026-11-06-os-failure-reports`, and `2026-10-27-release-process` define the
behavior this migration inherits. Several are still drafts or unimplemented
at review time. Inventory their landed replacements before implementation;
do not port obsolete policy from today's Python or settle their outstanding
release decisions here. Work inherited through their dependency chains uses
the shared Rust evidence client and canonical planner, never a second store
reader or another scope calculation.

### Start conditions

These are requirements, checked and recorded before any port begins. If one
is not met, implementation stops and records which; it does not work around
the gap.

- `2026-11-13-r2-evidence` has completed its Phase 8: the five evidence
  modules it retires are gone from `scripts/ci/`, and `evidence-client/` is
  in the workspace.
- `scripts/ci/affected_scope.py` no longer exists, because
  `2026-11-06-rust-ci-planner` has ported the planner and the canonical Rust
  planner is the only scope calculation. The presence of a `ci-planner`
  directory alone is not enough.
- This spec never ports, re-implements, or wraps the planner, under any
  fallback. A remaining caller of the Python planner is a defect of the
  planner prerequisite, reported to it rather than fixed by a second port.

Validation: a file-existence check over the paths above, recorded in the
implementation log with the commit that removed each.

## Outcome

- Supported repository workflows, `just` recipes, hooks, and their tests run
  without a Python interpreter on macOS, Linux, native Windows, and WSL2.
- Python launchers, installation/version checks, and interpreter-specific
  environment settings disappear from those execution paths.
- Every retired behavior is either covered by its Rust replacement or
  explicitly removed with its callers and documentation.
- A Rust check prevents executable Python from returning to maintained
  automation, including inline programs outside `scripts/`.

## Scope

### Establish the remaining inventory

At implementation time, record every maintained Python entry point, its
callers, test coverage, and disposition in the implementation log: already
replaced by a prerequisite, no longer needed, or ported here with a named Rust
owner. Follow imports and subprocesses as well as filenames. Inspect workflows,
composite actions, hooks, all package-area Just recipes, shell/PowerShell
scripts, Rust process launchers, test drivers, and embedded Python programs.
The inventory is required scope discovery, not a performance spike.

The following is a starting list, not an exclusion of other active callers:

| Surface | Programs and behavior to account for |
|---|---|
| CI contracts and execution | `scripts/ci/{consolidation,completion,schema,cell_contract,companion_suites,runner_loss,publish_gaps,constraints,diff_scope,seed,test_inputs,workflow_reading}.py`; preserve producer completeness, governed gaps, execution constraints, and test-input selection. |
| Evidence and planning leftovers | Whatever r2 leaves: the `evidence_client.py` launcher if it survives r2's Phase 8, build-status helpers, fixture generators, and suite runners. Not `affected_scope.py` (see *Start conditions*) and not the five modules r2 deletes. Remove duplicate implementations instead of retaining Python fallbacks. |
| Release and distribution | `scripts/ci/{release_path,distribution,integration_release}.py`, `scripts/distribution/*.py`, and the interpreter provisioning in distribution shell scripts. `release_path.py` on the branch has the subcommands `diagnose`, `request`, `inventory`, `publish` (with `--request`), `bootstrap-check`, `bootstrap-publish`, `update`, and `calculation-report`; inventory the set that exists after the shrunk `2026-10-27-release-process` lands, including any callers its `release-guard` and `release prepare` add. Keep supported recovery and verification modes. |
| Development helpers | `scripts/kache-config-merge.py`, `scripts/shipped_schemas.py`, `scripts/dependency-report/collect.py`, and their recipes and tests. Preserve configuration edits, schema-generation refusal behavior, and report formats. |
| Embedded programs and tests | Python recipe bodies, workflow heredocs, hook fixture stubs, and test drivers such as `tools/test-toolkit/tests/fixtures/release_path/driver.py`. Retire Python-specific test guards and launcher fixtures with their callers. |

Out of this inventory because `2026-11-13-r2-evidence` deletes them:
`local_evidence.py`, `observation_notes.py`, `hosted_observations.py`,
`reuse_validation.py`, `evidence_index.py`, their Python tests, and all of
`tools/evidence-store/` (including `cli/capture-parity.ts`, which runs
Python). If any of them still exists when this work starts, the start
conditions are not met.

Paths in this table identify review-time implementations, not promised future
entry points. For example, the repo-deps package's
[`scripts/Cargo.toml`](../../scripts/Cargo.toml) currently declares Python
companion suites: non-Cargo test suites attached to a package's planned test
cell. Once their tests become ordinary Rust tests, remove their companion
registrations and count them only through nextest. Keep actual non-Rust
companions, including TypeScript suites, with their individual outcomes and
honest counts; a check without test counts must not acquire invented zeros.

### Rust ownership and bootstrap

Use the existing repo-deps package under `scripts/` for repository orchestration
unless a prerequisite has already established its owner. Share contract and
decision code through its library; keep shell and Just wrappers as argument
forwarding and setup. Preserve existing user-facing recipes. Internal Python
commands may become Rust subcommands when all callers move in the same change;
document any intentional user-visible command change.

Also merge `ci-rollup` and the other `scripts/*.rs` tools into the same
structure if that reduces the number of concepts. Any merge keeps the feature
levels in the repo-deps package's [`scripts/Cargo.toml`](../../scripts/Cargo.toml):
`ci-rollup` links no monorepo crate and `build-tools` stays lighter than
`local-tools`; record the result in the implementation log.

`evidence-client` has no feature gating beyond `test-fixtures`, so it cannot
be linked "lightly". `2026-11-13-r2-evidence` added it to `local-tools` only
and kept `build-tools` free of it. Whether a `build-tools` binary may link it
is an open author ruling (`evidence-client-feature-level`); until it is
decided, do not assume it.

For each new executable, state how a fresh developer checkout and each hosted
runner obtain it before first use. Extend existing Rust tool provisioning;
do not require the planner to run in order to build the planner's own helper.
The WSL2 guest must receive a Linux executable and perform guest-local
completion checks against its own reports. A Windows executable or a host-side
check cannot replace that behavior. A tool failure must stop the operation
with a useful error, never fall back to Python or skip proof.

Use `sniff` for discovery, `biscuit-hash` for hashing (its `sha256`
feature already exists), and in-process Git APIs
for programmatic repository reads. Use `biscuit-terminal` components for human
terminal output; preserve machine-readable stdout separately from diagnostics.

### Preserve contracts during the port

For every migrated entry point, record its arguments, output fields, exit
statuses, environment inputs, and filesystem/network effects before replacing
it. Preserve observable behavior unless a prerequisite intentionally supersedes
it. Include error cases, not just successful output.

- Consume the canonical resolved plan; the CI structure in `CLAUDE.md` is
  unchanged by this port.
- Keep producer-side expected-test and completion checks. Missing reports do
  not become skips or passes; check/lint completion and approved observed
  skips retain their existing meaning. Retry classification must not turn a
  real test failure into an infrastructure interruption.
- Preserve schema validation, rejection codes, unknown-version handling, and
  canonical hash/serialization rules. Language changes alone need no format
  bump. If a persisted format must change, update every reader/writer and
  `docs/cicd/schema-versions.md` together, with explicit old-evidence handling.
- Follow the release decisions that have landed and the current distribution
  contract in [`docs/distribution.md`](../../docs/distribution.md): approval
  and rollout checks, immutable uploads, credential separation, and verification
  versus publication modes survive the port. Tests must not publish a release,
  upload production assets, or change a Homebrew tap.
- Preserve user-owned files and failure behavior in configuration merging and
  schema generation. A failed generation must not publish a partially validated
  set of schema artifacts; use frozen failure fixtures to check the boundary.
- Update suite ownership and exact input mappings as Python suites disappear.
  Migration must neither strand tests outside the canonical recipes nor add a
  second scheduler or an unconditional full-workspace CI run.

Lost-runner attribution and historical audit discovery require the author
choice below. They cannot depend solely on an artifact uploaded by the runner
that might disappear before uploading it.

### Prevent Python from returning

Add a focused Rust contract check to the existing owning suite, not a new CI
job. It checks maintained automation for `.py` entry points, Python shebangs,
interpreter setup/launches (including `python`, `python3`, and Windows `py`),
and embedded Python bodies. Inspect the maintained automation directories and
all tracked Just recipe files, and include the Rust launcher/test surfaces
identified by the inventory. No interpreter is needed to run this check.

Do not reject the word “Python” throughout source code: language support,
program detection, examples, and inert fixture data are legitimate. Use
explicit inspected surfaces and narrowly documented inert-data exceptions;
do not blanket-exempt tests. Cover representative inline and indirect launch
forms with small check fixtures. This guards the known automation patterns;
review still checks new execution paths rather than treating text scanning as
a proof of every possible subprocess invocation.

After replacement, remove unused Python modules/tests, interpreter selectors
in `ci-push` and `ci-local`, pinned-Python provisioning, `PYTHONUTF8` settings,
and obsolete version/availability guards where no active consumer remains.
Update setup and troubleshooting docs alongside the changes. Do not remove a
Python detector from the Sniff product or Python language support from other
packages merely because repository automation stops using them.

## Phases and acceptance

### Phase 1: Account for every execution path

Check and record the start conditions first; stop if any is unmet. Then
complete the post-prerequisite inventory and ownership map, and resolve the
lost-runner identity question. Identify the current authoritative contracts
and document any behavior intentionally removed by the prerequisites. No live
release, all-workspace CI run, or timing experiment is needed to inventory code.

### Phase 2: Port and switch callers

Port cohesive groups with their callers and tests. Capture deterministic
fixtures from the old behavior before deleting it; compare semantic outputs,
exit codes, and effects, normalizing only genuinely variable fields such as
temporary roots. Do not run old and new mutating commands against production
state to compare them. Use temporary files and fake services for write paths.

Cover malformed plans/reports, missing tests, approved skips, governed gaps,
partial runner loss, retries, old audit discovery, interrupted writes, and
refused release/distribution actions. Use the repository test toolkit and
canonical Just/nextest recipes for the changed packages. Fixture reads must
follow the test-input conventions in
[`docs/cicd/test-inputs.md`](../../docs/cicd/test-inputs.md). Reuse suitable
passing evidence; execute missing required coverage through existing scope
rules rather than inventing migration-only CI cells.

### Phase 3: Remove the interpreter requirement

Run representative end-to-end commands through the actual wrappers in an
isolated environment with no Python launchers available. Include fresh-tool
bootstrap, planning, hook/local validation, producer completion, schema
generation, configuration merging, and release/distribution preview or
verification. Keep supported external tools available so that a missing Rust
or shell prerequisite cannot masquerade as successful Python retirement.
The guard and these smoke checks must themselves run without Python.

Cross-platform correctness follows the normal required tests and evidence on
macOS, Linux, native Windows, and WSL2; exercise Windows launcher removal and
WSL2 guest provisioning where those behaviors occur. This is functional
verification, not a benchmark matrix. No performance spike is required by
this spec; the planner prerequisite already owns its startup-cost question.

Implementation is ready for review when:

- Every inventory entry has a verified replacement or justified removal, and
  no supported workflow or its tests requires Python.
- The regression check passes and catches its representative forbidden forms.
- Migrated behavior preserves the authoritative contracts, and old Python
  companion entries no longer claim test coverage.
- Relevant `docs/` pages, overview READMEs, dependency documentation, and skills
  describe the Rust entry points, bootstrap, recovery, and new guard.
- The implementation log records verification, intentional departures, and
  any unavailable required evidence without claiming it passed.

## Not in scope

One-off analysis scripts kept under completed `features/` or `fixes/` directories, which
nothing runs. Their Python is historical record.

Python language support and optional user-selected Python tools in the products
are also outside scope. A fixture containing inert Python source may remain;
a fixture that executes Python to test repository automation must be replaced.
Existing TypeScript automation does not need to be rewritten. Finer-grained
change detection remains `2026-10-26-change-detection`.

## Open Questions

### Which identity source should survive a lost runner?

**Ruled 2026-11-12 (`lost-runner-identity`):** Keep both name readers in Rust, parsing only stored matrix values and checking them against the plan. This explicitly continues the `display-name-reader-scope` exception for those two readers; it works even when a runner is lost before uploading anything.

`2026-11-06-legible-ci-names` (ruling `display-name-reader-scope`) permits two
readers to derive identity from job display names and leaves their
replacement to their Rust port: lost-runner attribution in
[`scripts/ci/runner_loss.py`](../../scripts/ci/runner_loss.py), ported here,
and coverage-audit discovery (`reuse_validation.py::AUDIT_JOB`), which
`2026-11-06-rust-evidence-client` ports to Rust unchanged (its plan rule 14).
This spec decides the identity source for both. A lost runner uploads nothing,
and the GitHub jobs API exposes no matrix values or custom metadata; wrong
attribution can hide missing proof or retry a real defect as infrastructure.

1. **Keep both bounded name readers in Rust — recommended.** Parse only stored
   matrix values, keep every historical form, validate against the plan, and
   leave unknown jobs unverified; no new name reader. Works before a runner
   starts and needs no dispatch change, but continues the exception past the
   port and couples renames to compatibility tests.
2. **Record a job-to-cell association before the worker runs.** A trusted
   controller persists run, attempt, job ID, and cell; legacy readers stay
   for old runs. Frees display names, but needs a demonstrated way to obtain
   job IDs plus new permissions, state, and dispatch changes.
3. **Stop exact attribution without a surviving report.** Report unattributed
   infrastructure failure and outstanding coverage. No controller or name
   trust, but loses targeted retry and is a behavior change, not a port.

Record the author ruling here before implementation.

**Note (2026-11-19):** `2026-11-06-rust-evidence-client` is abandoned, and
`2026-11-13-r2-evidence` deletes `reuse_validation.py` without naming the
coverage-audit discovery reader. The ruling above stands; who carries the
second reader is the open ruling `audit-job-discovery-owner`.
