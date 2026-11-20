---
kind: feature
name: python-retirement
date: 2026-11-06
status: human-in-the-loop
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
reviewed: true
reviewed_by: codex/gpt-6.2-sol
reviewed_on: "2026-11-19"
review_iterations: 0
implemented: false
needs_rulings: false
rulings:
  - id: lost-runner-identity
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      Keep both name readers in Rust, parsing only stored matrix values and checking them against the plan. This explicitly continues the `display-name-reader-scope` exception for those two readers; it works even when a runner is lost before uploading anything.

  - id: evidence-client-feature-level
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      evidence-client stays out of build-tools; only local-tools
      binaries in repo-deps link the library. A tool built at build-
      tools (or bare) that needs an evidence decision calls the pinned
      evidence-client CLI that r2 already provisions.
  - id: audit-job-discovery-owner
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      2026-11-13-r2-evidence owns coverage-audit job discovery as part
      of deleting reuse_validation.py: before deletion it either ports
      legacy_audits_passed to Rust beside the existing count_audits
      (evidence-client anchors/certify.rs), or records that its anchor
      setup no longer needs the legacy WSL2 fallback and removes it
      deliberately. This spec only verifies at inventory time that a
      Rust reader with the lost-runner-identity semantics exists (or
      that its removal is recorded), and treats a missing one as a
      blocker.

  - id: installer-bootstrap
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      No separate installer. A shared shell step downloads the pinned
      tool archive (evidence-client, later the planner), verifies its
      SHA-256 against a digest committed in the repository with
      utilities already on every runner (sha256sum, or shasum -a 256 on
      macOS; Git Bash on native Windows; WSL2), unpacks it, and runs the
      tool's own self-check for version and compatibility. A mismatch
      stops the job. One trust step, on the binary actually used.

  - id: start-before-r2-phase-9
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The port may start once r2-evidence's Phase 8 and the other start
      conditions hold; it does not wait for r2's Phase 9. Completion
      (removing the last Python and enabling the guard that keeps it
      out) waits until Phase 9 has deleted tools/evidence-store, whose
      parity fixtures still name and run scripts/ci Python modules.
---

# Retire Python from repository automation

## Revision of 2026-11-19

`2026-11-18-evidence-pipeline-readiness` audited the prerequisites and
identified which Python callers they will retire before this port.

- **Evidence migration.** Phase 8 of `2026-11-13-r2-evidence` deletes
  `local_evidence.py`, `observation_notes.py`, `hosted_observations.py`,
  `reuse_validation.py`, and `evidence_index.py`; its Phase 9 deletes
  `tools/evidence-store/` entirely, including `cli/capture-parity.ts`. The
  migration also absorbs the earlier `2026-11-06-rust-evidence-client` work.
- **`2026-10-27-release-process` is shrinking** to pinned-test fixes,
  `release-guard`, and the draft Release PR opened by CI; `release prepare`
  and `just release` are removed (ruling `remove-release-prepare`). There is no `release/` crate on the branch.
- **Already landed:** `biscuit-hash` has its optional `sha256` feature
  (commit `9cb57087f`); nothing here adds it again.
- **Planner.** `2026-11-06-rust-ci-planner` owns the port and removes the
  Python planner before this work begins. See [Start conditions](#start-conditions).
- The author settled which tools may link the evidence client and assigned
  coverage-audit discovery to the evidence migration. The remaining decision
  is how to provision the installer for pinned CI tools on runners without a
  Rust toolchain. See [Open Questions](#open-questions).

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
  in the workspace. Confirm that the Rust coverage-anchor certifier retains
  the historical Windows Subsystem for Linux (WSL2) audit lookup, or that
  the evidence implementation log records its deliberate removal. This
  lookup can find the audit by its stored job name without a runner report.
- `scripts/ci/affected_scope.py` no longer exists, because
  `2026-11-06-rust-ci-planner` has ported the planner and the canonical Rust
  planner is the only scope calculation. The presence of a `ci-planner`
  directory alone is not enough.
- Confirm that the operating-system failure reports and release-process
  prerequisites have landed the behavior this port will preserve. Inventory
  any Python launchers those features still use against their Rust commands
  and published contracts.
- The port does not wait for r2's Phase 9, but completion does: the last
  Python is removed only after Phase 9 deletes `tools/evidence-store/`,
  whose parity fixtures still run `scripts/ci` modules (ruling
  `start-before-r2-phase-9`).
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
- A Rust contract test detects supported Python execution patterns in
  maintained automation, including inline programs outside `scripts/`.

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
| Trusted permission report | `scripts/ci/permission_scope.py` and the `permission-scope` job in `.github/workflows/ci.yml`. Preserve the base revision as the source of the checker, input rules, and report template. |
| Tool installation and launchers | The `setup-evidence-client`, `setup-release-plz`, and `setup-dist` composite actions, the WSL2 handoff, and native Windows helpers. Follow pinned binaries as well as source. The [rig completion check](../../evidence-client/cli/src/producers.rs) in `evidence-client-cli` currently invokes Python to decide whether a test run can be recorded as proof. |
| Evidence and planning leftovers | Whatever r2 leaves: the `evidence_client.py` launcher if it survives r2's Phase 8, build-status helpers, fixture generators, and suite runners. Not `affected_scope.py` (see *Start conditions*) and not the five modules r2 deletes. Remove duplicate implementations instead of retaining Python fallbacks. |
| Release and distribution | `scripts/ci/{release_path,distribution,integration_release}.py`, `scripts/distribution/*.py`, and the interpreter provisioning in distribution shell scripts. `release_path.py` on the branch has the subcommands `diagnose`, `request`, `inventory`, `publish` (with `--request`), `bootstrap-check`, `bootstrap-publish`, `update`, and `calculation-report`; inventory the set that exists after the shrunk `2026-10-27-release-process` lands, including any callers its `release-guard` adds. Keep supported recovery and verification modes. |
| Development helpers | `scripts/kache-config-merge.py`, `scripts/shipped_schemas.py`, `scripts/dependency-report/collect.py`, and their recipes and tests. Include package recipes such as the Sniff profiling helper that reads Cargo's target directory. Preserve configuration edits, schema-generation refusal behavior, and report formats. |
| Embedded programs and tests | Python recipe bodies, workflow heredocs, hook fixture stubs, evidence-client fixture capture recipes, and test drivers such as `tools/test-toolkit/tests/fixtures/release_path/driver.py`. Freeze outputs used solely for comparison and replace maintained fixture-generation commands that still need to run. Retire Python-specific test guards and launcher fixtures with their callers. |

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

Only `local-tools` binaries in repo-deps may link the evidence-client
library. A lightweight binary that needs an evidence decision calls the
pinned evidence-client CLI. The frontmatter records the author's decision
under `evidence-client-feature-level`.

For each new executable, state how a fresh developer checkout and each hosted
runner obtain it before first use. Extend existing Rust tool provisioning;
do not require the planner to run in order to build the planner's own helper.
The WSL2 guest must receive a Linux executable and perform guest-local
completion checks against its own reports. A Windows executable or a host-side
check cannot replace that behavior. A tool failure must stop the operation
with a useful error, never fall back to Python or skip proof.

The installer for pinned CI tools must run before the tool it installs is
available, including in jobs that currently need no Rust toolchain. Preserve
strict pin validation, the action checkout's default pin and explicit
override, target selection, size and SHA-256 checks before extraction,
archive member validation, version and compatibility checks before export,
and failure without exporting an executable. Verify the Linux helpers in
the WSL2 guest and the pinned distribution build and runtime images where
they execute. The installer delivery decision is in
[Open Questions](#open-questions).

Use one completion verifier for hosted producers and test rigs. If a pinned
evidence client still invokes `completion.py`, ship and verify a compatible
client and Rust verifier before removing the script, then switch all pins
and callers together. Review the handoff with the actual pinned binary and
the reports it reads. A missing verifier or unreadable report cannot produce
a passing completion record.

Use `sniff` for discovery where the tool's feature level permits it. Use
`biscuit-hash` for hashing, with its existing `sha256` feature where that
digest is required. Use in-process Git APIs for programmatic repository reads.
Keep human diagnostics separate from machine-readable stdout. Use
`biscuit-terminal` for human-facing rendering where the feature level permits
it so the merge gate can retain its dependency limits.

### Preserve contracts during the port

For every migrated entry point, record its arguments, output fields, exit
statuses, environment inputs, and filesystem/network effects before replacing
it. Preserve observable behavior unless a prerequisite intentionally supersedes
it. Include error cases, not just successful output.

- Consume the canonical resolved plan. Keep the CI contracts that are in
  force after the prerequisites land, including the policy-free merge gate
  and package-keyed proof. [CI and release workflow](../../docs/topics/ci-cd.md)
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
- Keep configuration and package inputs tied to the revisions required by
  distribution. In a current recovery run for an older tag, use the current
  workflow's Rust tooling with the exact tagged inputs and current policy
  where the contract requires both. Switch images and wrappers together so
  neither calls a Python helper from the tag. Preserve supported recovery
  and its original publication proof. [Distribution recovery](../../docs/distribution.md#8-when-a-run-fails-retry-and-recovery)
- Preserve user-owned files and failure behavior in configuration merging and
  schema generation. A failed generation must not publish a partially validated
  set of schema artifacts; use frozen failure fixtures to check the boundary.
- Update suite ownership and exact input mappings as Python suites disappear.
  Migration must neither strand tests outside the canonical recipes nor add a
  second scheduler or an unconditional full-workspace CI run.

### Trusted permission-change reporting

Land the Rust checker in a trusted base before switching the workflow to
require it. For a pull request, run the checker and render its report using
only the base revision's code, input rules, and template. Read the candidate
revision through Git objects. Keep the inexpensive scope decision ahead of
full comparison and rendering. A committed symbolic link or permission
reference can pull in a changed file outside the listed inputs, so retain
the conservative comparison in that case. Preserve the existing comparison
and error outcomes and the single updated comment or runner summary where
commenting is unavailable.

Verify the first push after the switch against the prior base and verify a
candidate that edits the checker itself. For a historical base that predates
the trusted checker entirely, keep the explicit uncompared report. A
missing or broken checker on a supported base is a job error.
[Permission-change report](../../docs/topics/ci-cd.md#permission-change-report)

**Reader's note.** Staging the checker on the base first lets the cutover
pull request receive the same permission review as later changes. Running
the proposed checker on that pull request would let it control the report
reviewers use to assess the change.

### Lost-runner attribution

The author decided to keep the two existing job-name readers within their
existing responsibilities. Port lost-runner attribution here. The evidence
migration owns historical coverage-audit discovery and records any
deliberate removal of its legacy WSL2 fallback. A lost runner can disappear
before uploading an artifact, so use the job-name fields derived from
stored matrix values and check their identity against the canonical plan.
Preserve supported historical spellings for the readers that remain.
Unknown or ambiguous jobs stay unattributed and cannot turn a test failure
into an infrastructure retry or supply missing proof.
[Job-name readers](../../docs/topics/ci-cd.md#the-only-code-that-reads-names)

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

Put the guard in the existing workflow contract suite in `test-toolkit`.
Use recognized repository reads for maintained automation directories and
recipe files, and declare any cross-package source inputs required by the
planner. Before calling the guard enforced, show that a workflow-only edit
and a new executable file in a watched automation directory select that
test through the ordinary planner. Record which dynamically discovered
paths still depend on review. Keep the test in the existing package plan.
[How changed files select tests](../../docs/cicd/test-inputs.md)

After replacement, remove unused Python modules/tests, interpreter selectors
in `ci-push` and `ci-local`, pinned-Python provisioning, `PYTHONUTF8` settings,
and obsolete version/availability guards where no active consumer remains.
Update setup and troubleshooting docs alongside the changes. Do not remove a
Python detector from the Sniff product or Python language support from other
packages merely because repository automation stops using them.

## Phases and acceptance

### Phase 1: Account for every execution path

Check and record the start conditions first; stop if any is unmet. Then
complete the post-prerequisite inventory and ownership map. Identify the
current authoritative contracts and document any behavior intentionally
removed by the prerequisites. Resolve the installer delivery question before
implementing that bootstrap path. No live release, all-workspace CI run, or
timing experiment is needed to inventory code.

### Phase 2: Port and switch callers

Port cohesive groups with their callers and tests. Capture deterministic
fixtures from the old behavior before deleting it; compare semantic outputs,
exit codes, and effects, normalizing only genuinely variable fields such as
temporary roots. Do not run old and new mutating commands against production
state to compare them. Use temporary files and fake services for write paths.
Stage the trusted checker and any separately pinned tools before switching
their callers. Update workflow contract tests, command documentation, and
companion registrations with each switch.

Cover malformed plans/reports, missing tests, approved skips, governed gaps,
partial runner loss, retries, interrupted writes, and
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
verification, with an older-tag recovery fixture. Clear tool caches for
bootstrap checks and keep required external tools available as appropriate
for each entry point. Require an expected positive result from each smoke
check and confirm that no Python process was attempted, even if the caller
can recover from a failed launch. The guard and these smoke checks must
themselves run without Python.

Cross-platform correctness follows the normal required tests and evidence on
macOS, Linux, native Windows, and WSL2; exercise Windows launcher removal and
WSL2 guest provisioning where those behaviors occur. This is functional
verification, not a benchmark matrix. No performance spike is required by
this spec; the planner prerequisite already owns its startup-cost question.

Implementation is ready for review when:

- Every inventory entry has a verified replacement or justified removal, and
  no supported workflow or its tests requires Python.
- The regression check passes and catches its representative forbidden forms.
- Current workflows recover supported older tags using Rust tooling, and
  the first permission-report runs across the cutover use the trusted
  checker with no Python invocation.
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

Historical workflow reruns use the original workflow revision. Use the
current recovery workflow to exercise Python-free recovery for an older
release tag.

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
second reader is `2026-11-13-r2-evidence` (ruling `audit-job-discovery-owner`);
this spec only verifies it at inventory time.

### How should runners verify and install pinned CI tools without Python or a Rust toolchain? (resolved by ruling `installer-bootstrap`: shell step with committed digest)

The current evidence-client installer runs in jobs that have no Rust
toolchain and verifies the client before putting it on the executable
search path. After Python goes away, a fresh runner needs another way
to obtain the verifier before it can use the pinned client or planner.
The choice affects what must be provisioned on runners and which process
is responsible for the trust of that first executable.
[Evidence client installation](../../evidence-client/docs/installation.md)

1. **Provision an independently pinned Rust installer in CI.**
   - **Pros.** Keeps strict verification in Rust and preserves workflows
     that can use pinned tools without compiling anything. A runner can
     verify the installer using an independently trusted digest and
     utilities it already has.
   - **Cons.** Requires an approved source for the installer assets,
     per-platform pins, and a documented update and recovery process.
     Each relevant environment needs a way to obtain and verify the
     first executable without using the tool being installed.
2. **Port the installation entry point to a pinned CI action runtime.**
   - **Pros.** Reuses a runtime already supplied by hosted Actions
     runners and avoids introducing a Rust installer distribution path.
   - **Cons.** Adds maintained code outside Rust and either requires that
     runtime in WSL2 and runtime images or needs another entry point there.
     It must reproduce strict pin, archive, and compatibility checks.
3. **Compile a small installer from source on demand.**
   - **Pros.** Binds the implementation directly to the workflow checkout
     and avoids maintaining a separate installer pin.
   - **Cons.** Adds toolchain setup and compilation to jobs and images that
     currently use prebuilt tools. It would change the planner's
     toolchain-free reuse contract unless built and delivered separately.

**Recommendation.** Independently pin the Rust installer for CI. It
preserves the current verification and no-toolchain paths with one
implementation. Approve the installer source and its pin owner before
switching callers. Use the existing pin-verification and recovery contracts
for the tools it installs.
