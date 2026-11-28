---
kind: fix
name: too-much-work
date: 2026-11-17
status: finalized-spec
depends-on:
- 2026-11-06-rust-ci-planner
next_spec: 2026-11-06-python-retirement
related:
- 2026-10-06-archive-guard-full-tree
- 2026-10-26-change-detection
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
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-19
review_iterations: 5
completed: true
implemented: true
needs_rulings: false
implemented_by: claude/opus
---

# Select CI work by the behavior a change can affect

The CI planner decides which automated checks a change requires. It records
one unit of work, called a **cell**, per package, operating-system environment,
and check category (**gate**, such as lint or L1 tests). **Companion suites**
are checks implemented outside Cargo that run as part of a package's cell.
An **archive** here is the compiled Rust test bundle transferred to a test
runner; even a short test can be expensive if its bundle needs a large build.
This fix aims to remove builds and checks unrelated to the changed behavior
while preserving proof that every required check actually ran.

## Pipeline placement (2026-11-19)

This fix changes selection policy, so it runs in the evidence pipeline
immediately after `2026-11-06-rust-ci-planner` and before
`2026-11-06-python-retirement`. The Rust port is behavior-preserving and
explicitly refuses policy changes, so this work cannot ride along with it;
changing the Python planner first would be ported and then discarded.
Implement the selection changes in the Rust planner. By then
`2026-10-06-archive-guard-full-tree` has landed, so the guard's selection
rules are the ones its Coordination section describes. This fix is
ownership-level selection (which gates a changed file justifies) and is
separate from the symbol-level automatic test selection that
`2026-10-26-change-detection` defers to its own spec. Script-only checks run
through companion-only lint and L1 cells (see Resolved Questions). References
to the Python planner below describe the reviewed starting behavior; implementation changes its Rust replacement,
not a second planner. Use the environment table effective after the
prerequisites land, rather than freezing today's event schedule here.

## Problem

A maintenance-script change can trigger Rust linting, broad infrastructure test
suites, and substantial compilation even when no Rust source changed. The
planner treats directory membership as evidence that all of a package's gates
are relevant. That produces a passing result at considerable cost without
directly testing the changed behavior.

The problem becomes more expensive as coverage extends across macOS, Linux,
native Windows, and WSL2. Each environment should prove the behavior that needs
platform evidence, rather than repeat unrelated work selected by directory
ownership. This is a scope-selection problem, separate from whether existing
passing evidence can be reused.

## Observed example

[PR #154](https://github.com/yankeeinlondon/rusty-biscuit/pull/154) changes
`scripts/sweep.sh`, its documentation, the Kache skill, and a `justfile` help
comment. The script adds an unconditional 200 GB target limit, retains a tighter
120 GB limit under disk pressure, and includes Kache's managed incremental
directories in the existing combined incremental budget. No Rust source changes.

The resolved pull-request plan selects:

| Changed input | Work selected | Why this is disproportionate |
| --- | --- | --- |
| `scripts/sweep.sh` | `repo-deps` Rust lint and its broad L1/companion suites | The shell script sits inside the Rust package's directory; the selected suites mostly exercise CI infrastructure rather than sweep policy. |
| `.claude/skills/kache/SKILL.md` | Two Darkmatter document-corpus tests | These read the edited document and provide relevant coverage, but require compiling a large Rust dependency graph. |
| `justfile` comment | Test-toolkit input tests; the local run executes 109 tests | A help-comment edit selects contracts covering substantially more than the edited text. The planner initially identifies ten test units; execution expands to 109 tests. |

Strict local validation takes **21m21s** and passes 15 gates, including the CI
Python companion suites, Rust linting, 919 `repo-deps` Rust tests, two Darkmatter
tests, and 109 test-toolkit tests. Hosted CI then builds a Linux archive and runs
the Linux `repo-deps` gates while reusing qualifying local evidence. These are
observations from this run, not a general timing baseline.

There is no checked-in regression test that exercises the changed sweep script.
Its new behavior was checked with temporary controlled fixtures. The existing
`tools/test-toolkit/tests/real_kache_worktree_restore.rs` does test real Kache
cache reuse between worktrees, but it belongs to the opt-in `test-real` suite
and is not selected for this PR. Kache setup/configuration contract tests are
different from that real-cache test and from sweep-policy tests.

## Intended outcome

Every selected gate should answer a concrete question about the changed behavior.
A shell-only maintenance change should run focused shell checks and its declared
behavior tests. It should not select Rust Clippy, unrelated Rust tests, or the
CI-planner companion suites solely because the script shares a directory with
`repo-deps`.

Documentation readers remain valid consumers. Narrow their work where possible;
do not remove meaningful schema or contract coverage merely to lower a count.
Likewise, changes to actual Rust source or CI-planner logic must retain the gates
that protect those surfaces.

## Scope and design decisions

This fix changes which work a file selects, not the meaning of a passing test,
which events schedule each environment, or who may publish evidence. It covers
maintenance-script ownership, focused sweep tests, and carrying narrowed
selection unchanged through execution. It does not introduce symbol-level
change analysis, a general comment parser, a new evidence store, or a migration
of all shell scripts into Rust.

### Declare the exception; keep conservative defaults

Use explicit input-to-check contracts in the Rust planner's existing suite
registry, with ownership claims in package CI metadata. Start with
`scripts/sweep.sh`; do not reclassify every shell or Python file. A contract
names the input paths, existing package owner, required check recipes,
applicable environments, and supporting fixture/runner inputs. It must be
possible to select the checks when the script, its tests, or its registration
changes. Keep one authoritative definition for each fact, and validate the
registry against package claims as existing companion registration does.

Only a registered maintenance input replaces directory-based broad selection.
Unregistered source retains existing ownership and gates. A script executed by
shipped Rust code, embedded into a product, or implementing the CI planner does
not qualify for this exception merely because it has a shell suffix. Preserve
real consumers in addition to its declared script checks. Do not allow a
registration to erase a discovered product dependency.

> **Reader's note — intentional policy change.** Today a shell script inside
> `scripts/` counts as `repo-deps` source. This fix deliberately replaces that
> broad ownership for declared maintenance inputs. Moving files would also
> change developer commands and installation paths without defining the checks
> they need; an explicit contract addresses selection directly. The default
> remains conservative so a newly added script does not silently go untested.

Match repository-relative paths deterministically. Include deleted paths and
both names of a rename in selection; a removed script must not disappear from
coverage simply because it is absent at the new revision. Preserve the
existing deleted/renamed test-input lookup. Validate duplicate or contradictory
registrations, unknown owners/suites/environments, and missing required inputs
before emitting a runnable plan. A deletion with a surviving contract must run
the declared checks or fail validation, never silently select nothing.

Combine requirements before constructing cells. A maintenance input alone
selects its declared checks; a mixed diff containing the owner's Rust source
also retains that source's ordinary gates. Each required suite runs once per
applicable environment, in one `{package, environment, gate}` cell. Source
changes keep their existing direct-dependent compilation rules; a script-only
contract creates no synthetic reverse-dependent work.

### Preserve test readers and explain wider selections

Keep the current [test-input contract](../../docs/cicd/test-inputs.md): document
readers select their exact known tests on Linux, and a path in a shared helper
can legitimately select its entire test binary. Keep shipped embeds,
transcluded documents, declared cross-package source inputs, and internal
prompt exclusions working. Do not infer that editing a comment is harmless to
a test that reads that comment as data.

For the `justfile` example, trace the selected identities through the plan,
expected-test listing, recipe, and observed reports. If the executor drops a
filter, fix that handoff. If a shared helper legitimately selects a whole
binary, put a repository-path read closer to the tests that actually consume
it where practical, while retaining every real caller. Do not replace binary
selection with module selection without proving all callers remain covered.
The final report explains any expansion that remains.

The two Darkmatter corpus tests remain required when they read an edited skill.
A narrowed test run still requires its package's test archive; this fix makes
no promise to eliminate that compilation. Reuse qualifying build artifacts and
evidence through the existing verifier. A cheaper validator may replace a
reader only after proving the same contract, not simply because it checks
Markdown syntax. Building a new documentation validation service is outside
this fix.

### Preserve platform coverage when broad work goes away

`sweep.sh` is a Bash implementation used on macOS, Linux, and WSL2. Native
Windows scheduled maintenance uses
[`windows-cargo-sweep.ps1`](../../scripts/windows-cargo-sweep.ps1), whose current
80 GB default is a different policy; this fix does not make it use the Bash
script's 200/120 GB caps. Running Bash under Git Bash proves that Bash path,
not the PowerShell maintenance path. Register each check only for the
implementation it exercises, then intersect that applicability with the
current event's scheduled environments. An environment present only to produce
an archive does not acquire execution cells.

The existing cross-host receipt exception for narrowed source-input tests
assumes the changed script also gets its owning package's full platform tests.
Once that broad selection is removed, a macOS run must not satisfy the script's
Linux execution. Require environment-specific proof for checks that execute a
changed maintenance script; do not identify those cells as ordinary
cross-host-reusable document-input cells. Keep the document-only exception.
Reuse qualifying proof within each environment, and run missing required
coverage under normal scheduling. A Bash-only edit does not select the
independent PowerShell policy simply to claim four-OS coverage.

## Proposed requirements

1. Distinguish package source from maintenance-script inputs. Express the
   script's real consumers and checks explicitly; do not introduce a blanket
   exclusion for shell or Python files, some of which implement CI itself.
2. Select lint tools by the changed language and contract. A shell-only change
   can justify shell syntax checks or an appropriate shell linter, but not Rust
   linting without an affected Rust consumer.
3. Add durable, focused sweep fixtures covering both target caps, the free-space
   boundary and unreadable-space fallback, the combined incremental budget,
   single-cache and empty-cache cases, and preservation of unrelated artifacts.
   The executable cases and safety boundaries are specified below.
   Simulate sizes and external commands; never allocate hundreds of gigabytes,
   invoke a host-wide sweep, or delete a developer's live build outputs.
4. Keep real Kache cache-hit tests separate. Run them when wrapper, configuration,
   restore, or compatibility behavior warrants them; changing eviction thresholds
   alone does not establish that need.
5. Preserve one canonical resolved plan and existing package/environment/gate
   identities. Local hooks and hosted jobs consume that plan; neither may
   independently rediscover scope. This fix must improve selection before
   evidence reuse, not disguise unnecessary cells as reused or skipped.
6. Prove behavior on all supported environments where it executes. Keep shared
   policy tests cheap and isolate platform-specific shell/filesystem checks.
   Apply the implementation and evidence rules above. Do not change event-based
   OS scheduling as a shortcut.

## Focused sweep coverage

Run the actual script against temporary directories, with stand-ins for costly
or host-affecting external commands. Assert recorded command arguments and
resulting files, not only exit success or copied policy logic. These are cheap
behavior checks; they do not need a real Kache store or cargo-sweep installation.

| Case | Required observation |
| --- | --- |
| Free space above, exactly at, and below the configured floor | The first two use the hard cap (200 GB by default); below uses the pressure cap (120 GB by default). |
| Malformed, empty, or failed free-space query | The pressure cap runs; an unavailable query does not terminate the script before the fallback. |
| Combined ordinary and Kache incremental caches | Their sum determines eviction; exactly at the budget preserves them, exceeding it removes both kinds under that target. |
| One cache kind, no cache, multiple target directories | Each target has its own combined budget; missing caches are harmless. |
| Overrides and invalid free-space-floor configuration | Supported overrides reach the command; invalid floor values fail before destructive work. |
| Other cleanup passes and unrelated artifacts | Installed-toolchain and age passes retain their arguments; unrelated files survive incremental cleanup. |

The unavailable-query case may require a small script correction: with
`set -euo pipefail`, a nonzero `df` in the current assignment can exit before
the fallback branch. Cover a failing process as well as successful output that
cannot be parsed. Treat any defect exposed by these focused fixtures as part
of this fix and record behavior changes in the implementation log and docs.

Give each fixture its own root, home/cache locations, orphan-scan location,
working directory, and controlled executable lookup. Intercept `cargo` and
`tmutil` so no test sweeps a real build tree or thins host snapshots. Keep
filesystem deletion real only inside fixture-owned trees; disable or isolate
the unrelated orphan pass, with a sentinel proving it cannot escape. Use small
files and simulated size/free-space outputs. Preserve support for the Bash
versions and filesystem tools the repository already supports. Do not add a
new interpreter dependency solely for these fixtures without accounting for
the Python-retirement successor.

## Plan, execution, and evidence integration

Script-only checks run through companion-only cells (see Resolved Questions).
The plan must fully identify the required work:

- Script checks use existing package/environment/gate identities and the
  existing area audit and merge gate. Syntax checking is lint work; behavioral
  fixtures are L1 work. Neither implies running Clippy or Cargo tests when
  the cell requires only non-Cargo suites.
- Derive archive builds, native prerequisites, tool installation, preflight,
  and dispatch from actual required suites. A script-only cell must not
  request its owner's large Rust archive merely to occupy an L1 identity.
  Shared orchestration tools such as the prebuilt Rust planner remain valid;
  report their cost separately from an owner's test build.
- Producers list expected behavior cases, collect machine-readable results,
  and publish the existing completion record. A missing or failed required
  suite fails its cell, including when there are no Cargo tests. Syntax checks
  report their outcome with an explicit reason for having no test count.
  Do not interpret absent Cargo reports as success for missing companions.
- Both local and hosted runners execute the work described by the same plan.
  Preserve suite filters through listing, execution, and completion. A recipe
  must not rediscover scope or infer extra suites from a package name.
- Bind evidence to script, fixture, runner, and registration inputs. Changes
  to any of these must prevent reusing proof of the old check contract. Update
  the planner's selection-policy identity and cached planning context so an
  old broad plan cannot be returned as a hit under the new rules. The
  prerequisite's evidence client remains the verifier; do not introduce a
  parallel qualification rule in the runner.
- Coverage anchors must see changed suite/applicability contracts as changed
  coverage, not inherit an older full-L1 pass that omitted the script checks.
  Preserve full-workspace and release-readiness modes: include applicable
  declared checks there as well as on ordinary diffs.
- Follow [schema version rules](../../docs/cicd/schema-versions.md) for any
  changed required plan or producer fields. Choose the next version from the
  landed prerequisites at implementation time; update all mirrors and
  fixtures together. A selection-policy change alone is not grounds to bump
  every receipt format or reject unrelated passing evidence.

## Acceptance criteria

- A sweep-only diff selects its focused checks and selects no unrelated
  `repo-deps` Rust lint, Rust test, or CI-planner companion work.
- Rust-source and CI-implementation counterexamples still select their required
  broad gates; scope tests demonstrate both inclusion and exclusion.
- A comment-only `justfile` diff selects only justified consumers. Any remaining
  expansion from a few selected units to a larger executable suite is explained
  by concrete expected and observed test identities.
- Mixed changes union the required checks without losing coverage or duplicating
  suites. Local and hosted planning agree.
- Before/after plans for the example change list cell counts, expected test
  identities/counts, and compilation requirements, before evidence reuse.
  Use a saved change inventory so the example remains reproducible after the
  original PR merges; do not require rerunning that historical PR.
- Record a quick timing sample on one host from normal focused validation,
  identifying the host and cache state. The existing 21m21s observation and
  removed cells already justify the direction; no separate performance spike,
  additional hosts, repetitions, or timing threshold is required. Planning
  and removed-build evidence establish the reduction without triggering a
  hosted full-scope run.
- Current CI documentation and repo skills describe the resulting ownership
  rules and how a developer registers a maintenance script's checks.

## Coordination with `2026-10-06-archive-guard-full-tree`

That fix changes what the archive-path guard scans once it is selected (always
the full eligible tree) and leaves its selection rules alone. This spec changes
selection. The responsibilities are independent, but the declared pipeline
order lands the guard simplification before the Rust planner and this fix.

- Narrowing when an ordinary `test-toolkit` lint cell exists will also reduce
  how often that cell carries the `archive-path-guard` companion. That is
  acceptable. The guard's explicit triggers must stay covered: an
  eligible-source change or a change to a guard-owned input (deletions
  included) still selects the guard, through the guard-only cell if no
  ordinary owner lint cell exists, whenever the event schedules
  `ubuntu-latest`.
- Selecting the guard does not count as disproportionate work because it scans
  the whole tree. That repository-wide scope answers the guard's question
  directly; this spec decides only whether a change selects it.
- Contract tests are deleted only when their contract disappears, as that fix
  does for the guard's cross-language scope tests, and never only to lower a
  count.

## Implementation phases

1. **Phase 1 — Pin selection and register ownership.** Preserve the example's
   change inventory, add fixture-level
   inclusion/exclusion cases to the Rust planner, register sweep inputs and
   checks, and update selection-policy identities. Keep unregistered source
   and CI-implementation counterexamples broad.
2. **Phase 2 — Wire focused execution and coverage.** Add the isolated sweep
   fixtures, fix defects they expose, and carry exact suite requirements
   through local execution, hosted execution, build provisioning, completion,
   and evidence qualification. Cover mixed changes, renames, deletions,
   missing reports, and a fixture/test-only edit. Exercise the normal runner
   with a small failing fixture to prove failure reaches the existing gate;
   do not launch a new full-workspace workflow to learn this.
3. **Phase 3 — Verify and document the resulting rules.** Check resolved plans
   and observed test identities for the example and counterexamples; record
   the one-host timing sample. Run relevant canonical package checks, reusing
   qualifying per-environment evidence and obtaining missing required proof.
   Update `docs/cicd/test-inputs.md`, `docs/topics/ci-cd.md`,
   `.github/ci/README.md`, affected schema documentation, and
   `.claude/skills/rust-devops/ci-cd.md`. Explain registration with a compact
   example and explain the changed script-evidence rule. Keep package READMEs
   as overviews. Hand the Python-retirement successor a documented inventory
   of any remaining non-Rust fixture runners. Do not move this spec to
   `_completed`; implementation ends ready for review.

## Resolved Questions

### How should script-only checks execute without compiling their owner's Rust archive?

**Ruling (2026-11-19): option 1, extend companion-only execution to the
required lint and L1 cells.** The checks run a shell script, so compiling an
unrelated Rust test archive adds no behavioral evidence; option 3 keeps the
compilation this fix exists to remove, and option 2 still pays a Rust build
for shell checks while adding a package. The coordinated integration work is
accepted on the condition that it meets the completion and per-environment
proof requirements in "Plan, execution, and evidence integration". Do not
substitute the dedicated-package route during implementation; a change of
route needs a revised spec.

Current companion suites are non-Cargo checks attached to a package cell.
The existing archive guard already has a lint cell that runs only companions,
but that does not establish a general companion-only L1 contract, per-platform
execution, or completion accounting for script fixtures; this ruling makes
that an explicit part of the fix. The options considered:

1. **Extend companion-only execution to the required lint and L1 cells
   (chosen).** Keep `repo-deps` as the script's owner, explicitly name
   selected suites in the plan, and generalize the existing companion-only
   execution route to omit Cargo builds where no Cargo suite is required.
   **Pros:** removes the unrelated Rust build directly, preserves script paths
   and package identities, and gives later maintenance scripts one reusable
   registration mechanism. **Cons:** requires coordinated plan, provisioning,
   local/hosted runner, completion, and environment-specific evidence changes;
   a lint-only precedent is insufficient proof that L1 already supports it.
2. **Use a small dedicated Rust package for maintenance checks.** Run the
   real-script fixtures through ordinary nextest tests with a small dependency
   set, and register the script's selection to that package.
   **Pros:** uses existing L1 reporting and archive portability machinery with
   less new execution behavior. **Cons:** adds a package and archive build,
   still pays Rust compilation for shell checks, and must explicitly replace
   broad directory ownership rather than merely add a second consumer.
3. **Keep focused tests inside the current owner's Rust suite.** Narrow the
   selected tests and suppress unrelated lint/companions, while retaining its
   existing test archive.
   **Pros:** smallest execution change and conventional test reporting.
   **Cons:** preserves the large compilation cost central to this fix; fewer
   executed tests alone do not achieve the intended build reduction.

## Open Questions

None.

This specification does not change the required coverage of the sweep-policy
PR already running. Its historical observations are supplied context, not
measurements repeated during this document-only review.
