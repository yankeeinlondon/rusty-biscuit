---
kind: feature
name: release-process
date: 2026-10-27
status: draft-spec
depends-on:
  - 2026-11-06-release-path-repair
  - 2026-10-28-publish
  - 2026-11-13-r2-evidence
next_spec: 2026-11-06-publish-more-channels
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
needs_rulings: false
rulings:
  - id: release-gaps
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      No. A release needs a real qualifying pass for every required unit; an approved capability gap satisfies merge readiness only.
  - id: release-evidence-scope
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      The selected packages plus the consumers the planner reports as affected by them; not the whole workspace.
  - id: release-edit-reuse
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      The narrow equivalence rule: a release edit that the parsed diff guard proves changes only release files reuses its parent's evidence and is not tested again. Fixing the four version-pinned test groups is a prerequisite of that rule.
  - id: shrink-to-prepare-and-guard
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      This spec shrinks to three deliverables: (a) making the four
      version-pinned test groups version-agnostic (the earlier plan's Wave 1
      test fixes), (b) the `release-guard` parsed-diff guard, and (c) the
      local `release prepare` flow (commit list, AI release notes, editor,
      version agreement, version and changelog edits), retargeted to open an
      ordinary release-prep pull request. Dropped from this spec: the
      evidence-triggered draft release proposal, the change-feed trigger,
      `propose`, proposal markers and ownership, `verify-proposal`, release
      pins uploaded through `gh release upload`, `select publish`, and the
      readiness gate that checks `retention certify --release-pins`. Release
      readiness, pinning, authorization, and publication belong to
      2026-11-13-r2-evidence (ruling publish-means-release, publish check,
      pins at `releases/{tag}`). This supersedes the body decision of
      2026-11-07 ("evidence opens a release pull request"). Rulings
      release-gaps and release-evidence-scope stand unchanged; their
      enforcement now lives in r2's publish check. Ruling release-edit-reuse
      stands and remains owned here.
  - id: restore-draft-release-pr
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Amends shrink-to-prepare-and-guard. The evidence-triggered draft Release
      PR is back in scope (ruling release-pr-approval of
      2026-11-13-r2-evidence): when every OS passes at main's current commit,
      the post-merge workflow opens a draft Release PR; the author accepts it
      to publish, with no retest; a newer merge closes it. This spec owns the
      Release PR's content (versions, changelog, release notes) and the
      release-guard check that it changes only that generated release content;
      editing any other source code or configuration file requires the normal
      test cycle. release prepare remains for releases the author starts by
      hand. Resolves required ruling guard-reuse-at-publish.
  - id: guard-planner-placement
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The planner hook lands now in scripts/ci/affected_scope.py: one
      conservative call to the Rust release-guard binary, used by both
      pull-request and post-merge planning, so a conforming Release PR
      (and the commit created by accepting it) schedules no tests. Any
      error or nonconforming verdict leaves scheduling untouched. The
      guard's logic stays in Rust; Python only invokes it.
      2026-11-06-rust-ci-planner inherits the same contract.
  - id: prepare-readiness-stop
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Moot under one release mechanism (ruling single-release-
      mechanism): release prepare only works on an open draft Release
      PR, which exists only once every OS has passed, so there is no
      not-ready base to stop on.
  - id: single-release-mechanism
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The automatic draft Release PR is the only way package versions change
      for a release. When every OS passes at main's current commit, CI opens
      the draft Release PR with the deterministic changelog and recommended
      versions. release prepare (just release) does not open its own pull
      request: it works on the open draft Release PR, checking it out so the
      author can redraft notes with a local agent, edit them, and agree or
      change each version, then pushing those edits to the Release PR, where
      release-guard confirms they are release-only so nothing is retested.
      The author then accepts the Release PR to publish. Amends
      restore-draft-release-pr and shrink-to-prepare-and-guard.
  - id: release-package-placement
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      A new release/ package area: a lean library, a separate lean
      release-guard binary that CI planning builds from source, and a
      release CLI with the interactive prepare subcommand. Nothing is
      added to evidence-client; evidence-client may depend on the lean
      library to check the guard verdict when a Release PR is accepted.
  - id: notes-editor
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Moot: release prepare is removed (ruling remove-release-prepare).
  - id: notes-agent-selection
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Moot: release prepare is removed (ruling remove-release-prepare).
      Whether CI drafts AI release notes when it opens the draft Release
      PR is a separate, not yet decided question.
  - id: remove-release-prepare
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      There is no release prepare command, no just release recipe, and no
      release CLI. The author changes an open draft Release PR directly (on
      GitHub, or by pushing to its branch); release-guard confirms the edits
      are release-only so nothing is retested. The release/ package area
      holds only the lean library and the release-guard binary. Amends
      single-release-mechanism and release-package-placement.
  - id: ci-ai-release-notes
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      When CI opens the draft Release PR, an AI step drafts the release notes
      from the commits and diffs since each package's last tag, using
      prompts/release.md (new functionality, changed public interfaces with
      migration guidance, fixes, and a suggested patch/minor/major bump), and
      writes them into the Release PR. If the step fails or its key is
      absent, the Release PR opens with release-plz's deterministic notes and
      says so; a release is never blocked by it. The AI output is review
      material only; release-guard still governs the Release PR's edits.
  - id: ci-notes-provider
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The CI release-notes step uses the Z.ai API with the model
      glm-5.3-flash. Its key is the repository secret ZAI_API_KEY,
      available only to the job that opens the draft Release PR; a
      missing key, a rejected model ID, or any provider error falls back
      to release-plz's deterministic notes (ruling ci-ai-release-notes).
---

# The Release Process

## Revision of 2026-11-19

The author shrank this spec (ruling `shrink-to-prepare-and-guard`). The
2026-11-18 audit recorded in `2026-11-18-evidence-pipeline-readiness` found
that ruling `publish-means-release` of `2026-11-13-r2-evidence` replaced the
release proposal this spec was built around, and that most of its rules were
obsolete or conflicted with what r2 ships (a second `release-ready` recipe, a
proposal proof, and a prerequisite gate that could never pass).

Later the same day the author restored the release proposal (ruling
`restore-draft-release-pr`, amending `shrink-to-prepare-and-guard`). Ruling
`publish-means-release` had been recorded without the author's decision; r2's
ruling `release-pr-approval` supersedes it. When every OS passes at main's
current commit, the post-merge workflow opens a **draft Release PR**; the
author accepts it to publish, with no retest; a newer merge closes it. The
proposal markers, ownership, `verify-proposal`, and pin-upload machinery of
the earlier design stay dropped; see [The draft Release PR](#the-draft-release-pr).

- **Single release mechanism (ruling `single-release-mechanism`, 2026-11-19).**
  The draft Release PR is the only way package versions change for a
  release. `release prepare` no longer opens its own pull request and no
  longer serves releases "started by hand": it checks out the open draft
  Release PR, lets the author redraft notes and agree versions, and pushes
  those edits to the Release PR's branch. With no open Release PR it says so
  and exits. Ruling `prepare-readiness-stop` is moot as a result.
- **No `release prepare` (ruling `remove-release-prepare`, 2026-11-19).**
  Amends `single-release-mechanism` and `release-package-placement`. There is
  no `release prepare` command, no `just release` recipe, and no `release`
  CLI. The author changes an open draft Release PR directly, on GitHub or by
  pushing to its branch; `release-guard` confirms the edits are release-only
  so nothing is retested; the author accepts the Release PR to publish. The
  `release/` package area holds only a lean library and the `release-guard`
  binary. The former Part 3 (`release prepare`), its local notes agent,
  editor, use of `prompts/release.md`, commit listing, and channel
  confirmation were removed, together with the authored "Release Prep" steps
  and "Ideas" they implemented. Rulings `notes-editor` and
  `notes-agent-selection` are moot. Whether CI drafts AI release notes when
  it opens the Release PR is not decided (see [Not yet asked](#not-yet-asked)).

What remains here:

1. **Version-pinned tests.** Four test groups fail when a package version
   changes. Make them version-agnostic. This is the prerequisite of ruling
   `release-edit-reuse`.
2. **`release-guard`.** A parsed-diff guard that decides whether a change
   touches only release values (versions, internal version requirements,
   workspace lockfile versions, configured changelogs).
3. **The draft Release PR's content** (versions, changelog, release notes)
   and the `release-guard` check that the Release PR, including any edits the
   author makes to it directly, changes only that generated release content
   (rulings `restore-draft-release-pr`, `remove-release-prepare`).

Everything about deciding readiness, pinning evidence, authorizing, tagging,
and publishing a release was removed from this spec, not annotated. The list
under [Superseded by `2026-11-13-r2-evidence`](#superseded-by-2026-11-13-r2-evidence)
names where each piece went. The status returns to `draft-spec` and
`reviewed: false` because rulings are required before planning (see
`required_rulings`; `guard-reuse-at-publish` is resolved by
`restore-draft-release-pr`). The existing `plan.md` describes the old scope and must
be replaced, not amended.

## Goal and existing behavior

Once every OS passes at main's current commit, the post-merge workflow opens
a draft Release PR carrying release-plz's deterministic changelog and
recommended versions; it is the only way package versions change for a
release (ruling `single-release-mechanism`). The author should be able to
edit that Release PR's versions, changelog, and release notes directly, on
GitHub or by pushing to its branch, without triggering a retest when
`release-guard` shows the edits are release-only (ruling
`remove-release-prepare`). Accepting the Release PR should publish without a
retest when the guard shows it changed only release values.

Today ([Releasing a version](../../docs/releases.md)):

- A release is an ordinary, reviewed pull request that changes versions and
  changelogs. The maintainer calculates them by hand with release-plz
  (`just release-update`, or `release_path.py update` in the calculation
  environment) and edits the result.
- After merge, the post-merge workflow's publish check (owned by r2) releases
  every eligible package whose version on `main` has no tag, once every
  environment proves `main`'s tip. Ruling `release-pr-approval` replaces this
  direct release: the publish check opens a draft Release PR, and nothing is
  published until the author accepts it.
- Only three packages are eligible: `sniff-detection-cli`, `git-wt-cli`, and
  `evidence-client-cli` (`release-plz.toml` and `APPROVED_RELEASE_SET` in
  `scripts/ci/release_path.py`). The earlier text of this spec said two; that
  was drift.
- The docs state there is no `just release` command. That stays true: this
  feature adds no `just release` recipe and no `release` CLI (ruling
  `remove-release-prepare`).
- Today a pull request that changes versions is tested like any other change. The
  version-dependence investigation
  ([S13a](spikes/S13a-version-dependence.md)) found four test groups that fail
  on a bare version bump, so ordinary testing is currently also *necessary*.

This feature keeps release-plz for version calculation and deterministic
changelogs. It introduces no crates.io publication.

## Scope

**In scope**

- The four version-pinned test groups and a check that keeps them
  version-agnostic.
- `release-guard`: its decision procedure, its verdict document, and its one
  consumer in CI planning (a call from `scripts/ci/affected_scope.py`, ruling
  `guard-planner-placement`).
- The reuse rule a conforming head needs at publication, specified here
  (ruling `release-edit-reuse`). Ruling `restore-draft-release-pr` resolves
  `guard-reuse-at-publish`: an accepted Release PR reuses the evidence of the
  commit it was built from when `release-guard` shows it changes only
  generated release content.
- The draft Release PR's content (versions, changelog, release notes) and the
  `release-guard` check on it, including on edits the author makes to the
  Release PR directly; see [The draft Release PR](#the-draft-release-pr).
- The `release/` package area, holding only a lean library and the
  `release-guard` binary (rulings `release-package-placement`,
  `remove-release-prepare`).

**Out of scope**

- A local release-preparation command, a `just release` recipe, a `release`
  CLI, a local notes agent, and an editor flow (ruling
  `remove-release-prepare`).
- AI-drafted release notes in CI (not decided; see
  [Not yet asked](#not-yet-asked)).
- Release readiness, opening and closing the draft Release PR, evidence
  pinning, authorization, tagging, GitHub Releases, and publication recovery
  (r2's publish check).
- Binary distribution and channel publication (`docs/distribution.md`,
  `2026-11-06-publish-more-channels`).
- Lifting the three-package restriction or approving packages.
- Scheduling Windows and WSL2 work (`2026-11-06-merge-triggered-os-runs`).
- Any change to `ci-gate`.

### Superseded by `2026-11-13-r2-evidence`

These parts of the earlier design moved to r2 (or were retired by it) and
are not specified here:

- `release propose`, proposal markers, and proposal ownership and
  serialization. The evidence-triggered draft Release PR itself is **not**
  superseded: ruling `restore-draft-release-pr` brought it back into scope
  (see [The draft Release PR](#the-draft-release-pr)). r2 opens and closes it;
  this spec owns its content.
- The change-feed trigger (r2's publish check runs at the end of the
  post-merge workflow and on `workflow_dispatch`).
- `release verify-proposal` (r2 ruling `release-authorization-boundary`; the
  tags point at the accepted Release PR commit, credited with the evidence of
  the commit it was built from).
- Release-pin manifests uploaded with `gh release upload` and
  `retention certify --release-pins` (r2 pins at `releases/{tag}` before any
  side effect).
- `select publish` and the publication job's readiness revalidation (r2 plan
  rule 18, `evidence-client::release`).
- A root `just release-ready` recipe. Readiness is
  `evidence-client release ready` (exposed as `release-ready` in
  `evidence-client/justfile`); nothing here adds another.
- Enforcement of rulings `release-gaps` and `release-evidence-scope` (r2's
  publish check cites both).
- The merge-policy note of the 2026-11-07 decision "evidence opens a release
  pull request" (`2026-11-06-any-host-evidence` owns the merge policy, now
  ruling `merge-evidence-policy-release-pr`). The decision itself stands
  again: r2 ruling `release-pr-approval` superseded `publish-means-release`,
  which had replaced it.

## The draft Release PR

Ruling `restore-draft-release-pr` (with r2's `release-pr-approval`) brings the
evidence-triggered release proposal back. Ruling `single-release-mechanism`
makes it the only way package versions change for a release. Ruling
`remove-release-prepare` makes direct editing the only way the author changes
it: on GitHub, or by pushing to its branch. The edit loop is: the author
edits the Release PR → `release-guard`'s verdict is reported as a check →
the author accepts.

```mermaid
flowchart TD
    M[Merge into main] --> P[Post-merge run proves Windows and WSL2]
    P --> C{Every release-scope cell passes<br/>on all four OSes at main's current commit?}
    C -->|no| F[Fix forward; no Release PR]
    C -->|yes| D[r2 opens a draft Release PR:<br/>versions, changelog, release notes]
    D -->|newer merge into main| X[Release PR closed;<br/>a new one opens when the newer commit passes]
    D -->|author edits versions, changelog, or notes<br/>on GitHub or by pushing to the branch| G{release-guard check}
    G -->|conforming: nothing retested| D
    G -->|nonconforming: other source or configuration| T[Normal test cycle]
    D -->|author accepts| Pub[Publication starts with no further testing]
```

- **Content (owned here).** For each package that changed: its version bump
  (with internal requirements and workspace lockfile versions), its changelog
  entry, and release notes. CI opens the Release PR with release-plz's
  deterministic changelog and recommended versions only; the author may
  redraft notes and change versions by editing the Release PR directly.
  Whether CI should also draft notes with an AI agent is not decided, and
  this spec adds no AI step to CI.
- **Close on newer merge (owned by r2).** When another commit merges into
  main, any open draft Release PR is closed. A new one opens only when the
  newer commit passes on all four environments.
- **Accept to publish (owned by r2).** Nothing is published until the author
  accepts the Release PR. Accepting starts publication with no further
  testing: the commit it creates reuses the evidence of the commit the
  Release PR was built from.
- **Edits.** The author may edit the generated release content (versions,
  changelog, release notes) without a retest, directly on GitHub or by
  pushing to the Release PR's branch (ruling `remove-release-prepare`). An
  edit to any other source code or configuration file requires the normal
  test cycle.
- **The check (owned here).** `release-guard` (Part 2) compares the commit
  the Release PR was built from with the Release PR's head, after every
  edit, and decides whether it changes only generated release content. Its
  verdict is reported on the Release PR as a check. A conforming verdict is
  what lets acceptance reuse evidence; a nonconforming one sends the change
  through the normal test cycle.

Validation: guard fixtures for a generated Release PR, the same Release PR
with an edited changelog or notes (conforming), and with an edited source or
configuration file (nonconforming); r2's tests cover opening, closing on a
newer merge, and publishing on acceptance.

## The process (as authored, kept parts)

The author's original description is kept below for the parts this spec still
owns. The authored prelude, readiness check, "Release on GitHub", and
"Publish" steps described direct pushes to `main` and publication; r2
replaced them and they were removed on 2026-11-19. The authored "Release
Prep" steps and "Ideas" (a local command that listed commits, drafted notes
with a local agent, opened them in an editor, agreed versions, and confirmed
channels) were removed the same day by ruling `remove-release-prepare`.

- Changelog
    - the CHANGELOG.md in each package being released is updated with the release information agreed to

## Preconditions

Code preconditions are listed per part below. These are the non-code
preconditions: things an agent cannot produce by writing code.

| Needed for | Precondition | Who provides it |
|---|---|---|
| Part 1 (pinned tests) | None beyond a build host. Four-environment proof arrives through ordinary CI after merge. | — |
| Part 2 (guard), CI effect | The guard affects scheduling of other pull requests only once the planner hook is merged to `main`. Part 1 must be merged first: ruling `release-edit-reuse` makes the test fixes its prerequisite. | Author merges |
| Part 2 (guard), reuse at publication | r2's publish check must be live (evidence authority `r2`, the release App configured as in `docs/releases.md` §2) and must carry the reuse rule (ruling `restore-draft-release-pr`, which resolves `guard-reuse-at-publish`), including opening, closing, and accepting the draft Release PR. Until then no accepted Release PR can reuse evidence. | r2 cutover; author |
| End-to-end use | A real release needs the author to accept a draft Release PR and a live publication by r2. This spec authorizes no live release, tag, or channel write; the first use is an author action. | Author |

## Part 1: version-pinned tests

S13a found these tests fail after a version bump with no other change:

| Package | Test | What pins the version |
|---|---|---|
| `queue-cli` | `queue/cli/tests/cli_integration.rs` `cli_shows_version`, `cli_short_version_works` | literal `queue 0.1.0` / `0.1.0` |
| `unchained-ai-cli` | `unchained-ai/cli/tests/cli.rs` `test_version` | literal `0.1.0` |
| `sniff-detection-cli` | `sniff/cli/tests/l1/snapshots.rs` `help_output_snapshot` | snapshot holds `sniff 0.1.0` |
| `tree-hugger-cli` (bump of the `tree-hugger` library) | `tree-hugger/cli/tests/symbols/golden.rs` golden tests | goldens hold `extractor_version` `0.1.0+rev.55` |

**Requirement.** Each group passes unchanged after any SemVer-valid version
change of the package whose version it reports. Version-dependent behavior
that is *intended* to change (tree-hugger cache identity, generated-file
headers, protocol identification) keeps its tests; only literal pins of the
current version are removed. The `+rev.N` suffix in tree-hugger goldens stays
pinned so a revision change remains visible.

**Keeping it that way.** Add a check that bumps the versions of these
packages (and `tree-hugger`) in a scratch copy and runs the four groups. It
must not run on every change (CI test-scope discipline); an L2 test or a
local recipe is enough. The tier is a planning choice.

**Acceptance (testable).**

- `cargo nextest run -p queue-cli -p unchained-ai-cli -p sniff-detection-cli -p tree-hugger-cli`
  passes at the current versions.
- The bump check passes with each of those packages and `tree-hugger` set to
  a higher version.
- A search of the four files for a literal version string finds none outside
  the intended `+rev.N` pin.

S13a names about a dozen further packages whose *shipped output* changes with
a version (not test failures). Those do not block ruling `release-edit-reuse`
but must be listed in the docs as permitted version-dependent behavior.

## Part 2: `release-guard`

### What it decides

The final release edit is a new tree. Evidence for its parent cannot prove it
merely because only manifest and changelog paths changed: manifests can
change dependencies, features, build scripts, and targets, and `Cargo.lock`
can change resolved third-party code.

`release-guard` compares two committed revisions (a base and a head) on
**parsed values**, never a filename allowlist alone, and returns
*conforming* only when the head differs from the base solely by:

- a release-eligible package's `package.version`, as a literal that is
  strictly greater under SemVer;
- the `version` requirement of internal (path) dependencies on those
  packages, where the new requirement matches the new version;
- the matching workspace-member versions in `Cargo.lock`;
- edits to, or the first creation of, the configured changelog of a bumped
  package.

Anything else is *nonconforming*: registry version, checksum, or source
changes; altered dependency resolution; features, targets, build settings;
`version.workspace` changes; the root manifest; renames, mode changes,
deletions; and unrelated paths. Format-only manifest edits (whitespace,
comments) are conforming because parsed values are equal. Every rejection
names the path and a stable violation code.

The guard reads Git objects only and mutates no checkout. It prints a
versioned verdict document and exits `0` conforming, `1` nonconforming, `2`
error. The violation code list, document fields, and placement are planning
details; the code lives in a new `release/` package area that holds only a
lean library and the `release-guard` binary (rulings
`release-package-placement`, `remove-release-prepare`).

### Who consumes it

1. **CI planning** (ruling `guard-planner-placement`: a call from
   `scripts/ci/affected_scope.py`, for pull-request and post-merge planning
   alike). When a change's base
   and head are real commits and it touches a manifest, the lockfile, or a
   changelog, the planner asks the guard. A conforming verdict schedules no
   cells and emits a notice carrying the verdict; nonconforming, an
   unavailable guard, or any error leaves scheduling unchanged. The planner
   records the reason. `ci-gate` is not changed: it remains a policy-free fold
   of blocking job results, and the guard is never a workflow-only assertion.
2. **Publication** (ruling `restore-draft-release-pr`, which resolves
   `guard-reuse-at-publish`). r2's publish check lets a conforming head reuse
   its parent's qualifying records with the reuse recorded: an accepted
   draft Release PR whose changes the guard shows are only generated release
   content publishes with no further testing, reusing the evidence of the
   commit it was built from. A nonconforming Release PR goes through the
   normal test cycle. Without this rule, item 1 would leave an accepted
   Release PR permanently unproven at its own inputs.
3. **An edited Release PR** (ruling `remove-release-prepare`). When the
   author edits the open Release PR directly, on GitHub or by pushing to its
   branch, the guard's base is the commit the Release PR was built from and
   its head is the Release PR's new head. The verdict is reported on the
   Release PR as a check; a conforming verdict means nothing is retested.

A nonconforming edit is not refused anywhere: it returns to ordinary
validation and human review. Manifests and the lockfile are never excluded
from evidence identity. A released package is proven again on its next
change; the guard creates no lasting equivalence.

### Acceptance (testable)

- One fixture per violation code, each with exactly one edit, returns that
  code and exit `1`.
- A real-shaped bump of `sniff-detection-cli` (version, changelog, lockfile
  entry) is conforming; so are a format-only manifest edit, an internal
  requirement update, and a first changelog; a `version.workspace` bump, an
  unchanged version with another edit, and a version decrease are not.
- A planner smoke run (`just ci-local --plan`) over a commit that only bumps
  an eligible package's version and changelog shows zero executing cells; the
  same commit with one dependency added schedules normally.
- A workflow contract test asserts `ci-gate` has no release-specific
  condition.
- Fixtures are portable: no path-separator or CRLF assumptions (normalize
  `\r\n` before parsing TOML).

## Definition of done

- Parts 1 and 2 meet their acceptance lists on the local host, and ordinary
  CI passes for the pull requests that land them.
- `docs/releases.md` describes editing the draft Release PR directly (it
  still states there is no `just release`), the guard and its check on the
  Release PR, and permitted version-dependent behavior;
  the area's `docs/` pages, the CI topic pages that describe planning, and the
  `rust-devops` skill are updated in the same changes.
- Every required ruling is settled before the part it affects is planned.
- No live release, tag, GitHub Release, or channel write occurs as part of
  this feature.

## Open questions

### Can an approved capability gap satisfy release readiness?

**Ruled 2026-11-12 (`release-gaps`):** No. A release needs a real qualifying pass for every required unit; an approved capability gap satisfies merge readiness only.

Enforced by r2's publish check; nothing here implements it.

### How much evidence does a per-package release require?

**Ruled 2026-11-12 (`release-evidence-scope`):** The selected packages plus the consumers the planner reports as affected by them; not the whole workspace.

Enforced by r2's publish check. It matters here because S13a found a
`tree-hugger` bump breaking `tree-hugger-cli` goldens: the guard's reuse rule
must cover consumers the planner reports, not only the bumped package.

### How should version-changing release edits reuse evidence?

**Ruled 2026-11-12 (`release-edit-reuse`):** The narrow equivalence rule: a release edit that the parsed diff guard proves changes only release files reuses its parent's evidence and is not tested again. Fixing the four version-pinned test groups is a prerequisite of that rule.

Parts 1 and 2 implement it. How the reuse reaches publication is resolved by
ruling `restore-draft-release-pr` (see [The draft Release PR](#the-draft-release-pr)).
The planning hook lives in `scripts/ci/affected_scope.py` now (ruling
`guard-planner-placement`).

### Still open (see `required_rulings`)

`guard-reuse-at-publish` is no longer open: ruling `restore-draft-release-pr`
resolves it. `prepare-readiness-stop`, `notes-editor`, and
`notes-agent-selection` are moot: there is no `release prepare` (ruling
`remove-release-prepare`). CI drafts the notes (ruling `ci-ai-release-notes`) with Z.ai's
`glm-5.3-flash`, keyed by the secret `ZAI_API_KEY` (ruling
`ci-notes-provider`). No required ruling is open.

### Not yet asked

- **Branch name of the draft Release PR.** `release-plz-` is the proposal
  prefix that `release_path.py` still recognizes, and the restored draft
  Release PR may use it again. r2 opens the branch, and anything that
  identifies the Release PR by its branch (for example when choosing the
  guard's base) must agree with it. Assumption until decided: `release-plz-`.
- **Release notes in the draft Release PR.** Where the notes live (the
  changelog, the pull request description, or a file). If the notes are a
  file, `release-guard` must count it as generated release content.
- **Observability.** Beyond the verdict in the pull request description and
  the planner notice, is any record of guard decisions wanted (for example in
  the evidence store)? Assumption: no.

## Spikes

- **Release-only diff.** Answered by
  [S13a](spikes/S13a-version-dependence.md): the version value matters.

## Guidelines

- no code can be written in Python!
    - decided 2026-11-07: repairing *existing* Python is allowed until the
      Rust replacement lands (`2026-11-06-rust-ci-planner`,
      `2026-11-06-python-retirement`); new Python modules are not
- if there is a need to write faster turn-around code then it must be in Typescript (but Rust is always considered acceptable too)
- any just recipes should provide "glue" but not business logic
