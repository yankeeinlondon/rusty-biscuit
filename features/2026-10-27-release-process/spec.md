---
kind: feature
name: release-process
date: 2026-10-27
status: human-in-the-loop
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
reviewed: true
reviewed_by: codex/gpt-6.2-sol
reviewed_on: "2026-11-19"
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

  - id: notes-location
    decided_by: Claude (delegated by Ken Snyder)
    decided_on: 2026-11-19
    decision: >-
      Release notes live in each package's changelog section, which
      becomes the GitHub Release body; the pull request description only
      mirrors them, so an edit made only to the description is not
      published. release-guard already permits changelog edits.
  - id: release-branch-prefix
    decided_by: Claude (delegated by Ken Snyder)
    decided_on: 2026-11-19
    decision: >-
      The draft Release PR keeps the release-plz- branch prefix;
      release-guard decides by parsed content, not by branch name.
  - id: format-only-manifest-edit
    decided_by: Claude (delegated by Ken Snyder)
    decided_on: 2026-11-19
    decision: >-
      A manifest edit that changes only formatting and bumps no version
      is an ordinary change, not a release edit, and is scheduled
      normally.

  - id: proven-commit-record
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Store one immutable record per draft Release PR in the evidence
      store: the release job (evidence-operator) writes the repository,
      PR number, proven commit H, and release-plz package set with a
      conditional create-only write, so a retry cannot change them. The
      guard and publication read it with the read-only credential. A
      missing record plans normally and refuses publication; recovery is
      a rerun from the original trusted inputs, or closing the draft and
      recalculating from current main.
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
the earlier design stay dropped; see [What the author reviews](#what-the-author-reviews).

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
  `notes-agent-selection` are moot. CI drafts AI release notes when it opens
  the Release PR (rulings `ci-ai-release-notes`, `ci-notes-provider`; see
  [Draft release notes in CI](#draft-release-notes-in-ci)).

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

## Goal

When the current commit on `main` has qualifying results for the release on
Linux, macOS, native Windows, and WSL2, CI opens a draft release pull request
(Release PR). The author reviews and can edit the proposed versions and
changelogs directly in GitHub or by pushing to the branch. The author marks
the PR ready, then merges it through the usual branch protection. Marking it
ready alone authorizes nothing. The merged commit supplies the versions and
notes for publication and uses the test evidence of the commit it was built
from, after a check confirms that only release content changed.
[GitHub's draft pull request behavior](https://docs.github.com/en/pull-requests/reference/pull-requests#draft-pull-requests)

Today the maintainer calculates versions and changelogs locally, opens an
ordinary pull request, and waits for the resulting commit to qualify before
publication. This feature makes the CI-generated Release PR the sole path
for version changes made for a release. It also removes the redundant test
cycle for the generated release edit. Ordinary changes to code,
configuration, and external dependencies still follow the regular CI rules.
[Current release guide](../../docs/releases.md)

### Scope

This spec owns the four test fixes that make version-only reuse possible,
the Release PR's versions and changelogs (including CI-drafted release
notes), and the Rust `release-guard` library and binary in the new
`release/` package area. It also owns the planner's use of the guard and
the check shown on the Release PR.

The evidence-store feature (`2026-11-13-r2-evidence`) owns readiness, creating
and closing the Release PR, verifying acceptance, pinning evidence, tagging,
publishing, and recovery. A release requires real qualifying passes for
the selected packages and the consumers the canonical planner requires them
to cover. An approved capability gap can satisfy merge readiness only.
The planner compiles unchanged direct consumers in the owning Linux check
cell. It does not add a test cell for each consumer or require results for
the whole workspace. [Release evidence planning](../../docs/cicd/release-planning.md)

The workflow keeps the existing merge gate, the patched release-plz setup
and its calculation safeguards, and the temporary eligibility list of
`sniff-detection-cli`, `git-wt-cli`, and `evidence-client-cli`. Crates.io
publication stays disabled. The release path uses the [existing distribution
rules](../../docs/distribution.md). The author's decision to edit the PR
directly removes `release prepare`, the `release` CLI, and `just release`
from scope. The earlier [implementation plan](plan.md) predates these
decisions and requires replacement before implementation.

### Superseded by `2026-11-13-r2-evidence`

These parts of the earlier design moved to r2 (or were retired by it) and
are not specified here:

- `release propose`, proposal markers, and proposal ownership and
  serialization. The evidence-triggered draft Release PR itself is **not**
  superseded: ruling `restore-draft-release-pr` brought it back into scope
  (see [What the author reviews](#what-the-author-reviews)). r2 opens and closes it;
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

## What the author reviews

Call the proven commit from which the draft was generated **H**. Release-plz
calculates the package set and recommended versions at H. Use its existing
selection rules for enabled packages with changes since their last package
tag and enabled dependents that it requires to bump. If the calculation
returns no packages, there is no draft to open. If it returns an ineligible
package, stop and report the calculation error. Verify the calculated
changes with the guard before opening the draft. Retain the established
`release-plz-` branch prefix, using the same configuration as the creation
step so both sides agree. The prefix serves as a branch naming convention.
[Release configuration](../../release-plz.toml)

For each selected package, the draft has the version bump, associated
workspace lockfile and internal dependency requirement updates, and the new
release section in its configured changelog. Use the package-directory
`CHANGELOG.md` when release-plz has no path override. The new section holds
the release notes and is the source for the published GitHub Release body.
The PR description summarizes the packages, proposed versions, and notes
source. Editing the description alone does not change published notes.
[Editing the changelog](../../docs/releases.md#4-edit-the-changelog)

The author can revise the new changelog section or change a proposed version.
A version change must update that section's heading, any affected internal
requirements, and the workspace lockfile together. Publication checks that
the resulting package set matches the release-plz selection used to establish
readiness at H and that the selected versions remain eligible for new tags
under the existing publication rules. Changed package selection requires a
fresh calculation and readiness decision. Publication tags the accepted
commit **A**. The evidence manifest records both H and A, the guard verdict,
and the original proof at H.

### Draft release notes in CI

In the job that opens the draft, ask Z.ai's `glm-5.3-flash` to draft notes using
`ZAI_API_KEY`. Pass the committed changes and relevant commit messages for
each selected package from the same last-release boundary release-plz used
through H. Use the same history release-plz selected for a first release.
Do not send working-tree files, credentials, or unrelated history. Read
the prompt from the trusted checkout. Add `prompts/release.md` as part of
implementation because the file named in the author's decision is currently
missing. Ask for new functionality, public interface changes with migration
guidance, fixes, and a suggested patch, minor, or major bump.
[Z.ai model documentation](https://docs.z.ai/guides/vlm/glm-5.3-flash)

The workflow inserts the draft prose into the new changelog section while
preserving its version heading and the older entries. It shows the model's
suggested bump in the PR description for the author to consider. Only
release-plz and explicit author edits determine the actual version numbers.
Treat commit text and model output as data. The notes step gets only its
provider key, uses a bounded request to the configured API without tool
calls, and passes validated prose to the step that assembles the PR. Keep
the provider key and raw requests out of logs and artifacts. Keep the release
App and evidence-store write credentials out of the notes step.

If the key, input history, or prompt is unavailable, or the request times out,
fails, or yields unusable output, use release-plz's deterministic notes for the
affected package. Identify that fallback in the PR description. An unavailable
notes service never prevents the draft from opening. If `main` advances while
notes are being generated, the creation workflow checks again before opening
the draft and discards the stale proposal.

```mermaid
flowchart TD
    H["Current main commit H"] --> C{"Required release results qualify on all four environments?"}
    C -->|"Yes, and release-plz selects packages"| D["Open draft with versions and changelog notes"]
    C -->|"Missing results or no packages"| W["Wait for the next readiness check"]
    D --> G{"Guard passes on the latest PR commit?"}
    D -->|"Author edits release content"| E["Update draft versions or changelog"]
    E --> G
    G -->|"Code, configuration, or external dependency changed"| T["Put those changes in an ordinary PR"]
    G -->|"Yes"| M["Author marks ready and merges"]
    D -->|"Another PR merges first"| X["Close the stale Release PR"]
    T -->|"Ordinary PR merges"| X
    M --> V{"Accepted commit still matches the reviewed release from H?"}
    V -->|"Yes"| P["Verify and pin evidence from H, then publish at A"]
    V -->|"No"| S["Stop publication"]
```

## Make version assertions independent of the current version

A [version-dependence investigation](spikes/S13a-version-dependence.md)
reproduced the queue failures and identified three more groups from the code
and fixtures. Fix all four before enabling the planner exception.

| Package | Test and change |
|---|---|
| `queue-cli` | The [long and short version flag tests](../../queue/cli/tests/cli_integration.rs) should compare the reported version with the package's current version. |
| `unchained-ai-cli` | The [version flag test](../../unchained-ai/cli/tests/cli.rs) should compare the reported version with the package's current version. |
| `sniff-detection-cli` | The [help snapshot test](../../sniff/cli/tests/l1/snapshots.rs) should verify the help banner's version against the package's current version and normalize just that field for the snapshot. |
| `tree-hugger-cli` | The [structured-output golden tests](../../tree-hugger/cli/tests/symbols/golden.rs) should normalize only the package-version portion of the extractor version reported by the `tree-hugger` library. Keep the expected extractor revision so an extractor change still breaks the golden comparison. |

The normal tests should still catch an incorrect displayed version or an
unexpected extractor revision. Keep tests for intentional version-dependent
behavior, such as protocol identification, generated-file headers, and
tree-hugger's cache invalidation. The release guide should describe those
effects along with version display and the HTTP user agent that includes the
package version.

Verify the existing tests through the package recipes. Provide an opt-in
local recipe that makes a temporary copy, bumps the relevant manifests
(including the `tree-hugger` library), refreshes the associated internal
requirements and lockfile without updating external packages, and runs the
four groups through the existing nextest filters. The copy leaves the
author's checkout intact and the check adds no routine CI work. This is a
correctness check. The existing investigation already answers whether a
version bump can break the tests, so no further spike is required.

## What the release guard proves

The guard compares two committed Git trees. A manifest path alone cannot
prove a safe release edit because a manifest can change build features and
dependencies, and a lockfile can resolve different third-party code. Read
Git objects through the repository's standard Rust Git library, `gix`. Use
the trusted base tree's workspace and release configuration to identify
eligible manifests, workspace members, internal dependencies, and
changelogs. Work from Git tree paths, with identical results across platforms
and regardless of checkout line endings or uncommitted changes.

A conforming edit has at least one bumped eligible package. The guard
permits the following changes when their parsed values match the release.

- **Package versions.** An existing member manifest's literal
  `package.version` increases in SemVer precedence. The package retains the
  same name and identity apart from its version. A build-metadata-only edit
  does not increase precedence. Workspace version inheritance and the root
  manifest stay outside this release edit contract.
- **Internal requirements.** An existing requirement on a bumped workspace
  package may change if the dependency still resolves to the same local
  member and the requirement admits the new version. Check renamed, target,
  build, and dev dependencies where present. Path, package name, features,
  and other fields must remain equal. A requirement excluded by the new
  version must be updated. If the change would require a root manifest edit,
  the current guard contract cannot accept the proposal. Report that case so
  the author can address the prerequisite in an ordinary change.
- **Lockfile.** Each bumped workspace member has a matching version update.
  Compare the package identities and dependency edges after applying only
  those local version substitutions, including any version-qualified
  dependency references. All third-party versions, sources, checksums,
  dependency edges, and the lockfile format version must remain equal.
  Ambiguous identities or unresolved references cannot establish equivalence.
- **Changelogs.** Allow the configured changelog of each bumped package,
  including first creation as a regular file. Require a new release section
  matching its new version. Allow changes within that section and any
  version references the changelog format requires for that section.
  Preserve historical sections. If the planner knows the file is also
  embedded in shipped code or read by a test, keep the ordinary scheduling
  for that input under the [test inputs contract](../../docs/cicd/test-inputs.md).
  Such a release cannot use the no-retest path while that dependency exists.

Compare TOML values so whitespace and comments in an allowed member
manifest do not interfere with a valid bump. A format-only diff on its own
is an ordinary change. Refuse additions other than a first changelog,
deletions, renames, mode changes, symlinks, and paths outside the permitted
set. The guard reports violations by path and stable code. It returns a
versioned document with the base and head commit and tree IDs, the outcome,
and the package version changes it recognized. Exit status is `0` for
conforming, `1` for a rejected edit, and `2` for an error. An unreadable
object, unknown verdict format, or missing input provides no basis to skip
work or publish.

## How CI and publication use the verdict

1. **Identify the Release PR and its comparison.** Verify against GitHub's
   repository and PR records that the configured release App opened the
   same-repository PR targeting `main`. Use the workflow's trusted record
   to recover the original base H and selected packages. The storage
   decision is in [Open Questions](#open-questions). Pass H and the exact
   current PR head to the guard and require H to still be the base of the
   proposed merge. Branch
   names, labels, descriptions, and user-supplied verdicts cannot establish
   this association. On a push after acceptance, verify the merged PR
   association, use the exact accepted commit A, and verify that H was the
   integration base and A's tree equals the accepted PR head's tree. Apply
   the same comparison in CI and publication. A queued run may target a
   later tip, so that run must retain the ordinary plan for intervening
   changes.
2. **Plan CI once.** Put one conservative guard call in
   [the canonical planner](../../scripts/ci/affected_scope.py), for both
   pull-request and post-merge planning. Build the small Rust binary from
   trusted source and treat the candidate commits as Git objects. A
   conforming verdict for a verified Release PR or accepted release
   suppresses work caused solely by that release edit. Compare the
   planner's actual range or per-environment coverage anchor with H.
   An older anchor can still owe work for preceding changes. Preserve
   that work, any checks reopened by contradictory or missing coverage,
   and explicit full-workspace validation. Never use a local scope receipt
   to bypass this decision or accept a verdict it cannot bind to the same
   comparison and policy. Missing proof or guard errors leave ordinary
   scheduling in effect. Record the applied comparison in the one resolved
   plan so its consumers use the same outcome. Follow the
   [CI schema versioning rules](../../docs/cicd/schema-versions.md)
   if the plan contract changes. The Rust planner replacement inherits this
   contract.
3. **Report the PR check.** Show the guard verdict for the latest PR head
   and name the paths and reasons for failures. Reuse the canonical
   planner's decision for that exact comparison. When the Release PR
   contains code, configuration, or an external dependency change, the
   check fails. Move that change into an ordinary PR and restore the
   Release PR to generated content. A newer merge into `main` closes
   the old Release PR and a fresh one opens when the new commit qualifies.
   The Release PR gets no separate route to publication through testing.
   Ordinary planner fallback on an invalid or unrecognized comparison
   does not make it publishable. `ci-gate` remains a fold of existing
   blocking job results.
4. **Verify the accepted commit before publishing.** The trusted
   publication job verifies the PR association, compares H directly with
   A using the guard and the same input restrictions, and revalidates
   the qualifying evidence at H. It refuses to publish if the accepted
   commit fails these checks, even if it was merged. It pins the verdict
   and qualifying evidence before creating any tag or GitHub Release,
   following the evidence-store feature's authorization and recovery rules.

> **Reader's note.** The governing evidence-store decision on code changes
> in a Release PR appears in the frontmatter of `2026-11-13-r2-evidence`
> under `release-pr-edited-beyond-release-content`. The earlier draft
> implied that running tests on a Release PR could clear a failed guard.
> An ordinary PR gives the changed code its own review and evidence before
> CI proposes a release from it. Keeping any work owed from older coverage
> anchors also prevents an otherwise valid release diff from concealing an
> earlier change that still needs testing.

The exception applies to the specific H-to-A release. It does not change
the identity of manifests or the lockfile in ordinary evidence matching,
relabel evidence from H as a test run on A, or treat the draft's check as
a release authorization. Keep H's records as the original proof in the
release manifest. Later changes follow ordinary planning and qualification.

## Acceptance and rollout

- Verify the four version assertions at their normal and bumped versions
  on the local host. Land the test fixes before activating the scheduling
  exception. Ordinary CI supplies the repository's existing platform
  coverage.
- Use Git object fixtures for release-plz-shaped changes, first changelog
  creation, a valid version override, a version-qualified lockfile edge,
  and formatting within a valid bump. Cover each rejection with a focused
  fixture, including a mismatched heading, an older changelog rewrite, an
  external lockfile change, and an attempt to pass off a mode change or
  a branch name as evidence. Cover a known source or test input using the
  planner's existing input rules.
- Exercise the canonical planner and publication handoff with fixtures.
  An accepted release on a fully proven base schedules zero new
  cells. A mixed range or lagging anchor retains work owed from before
  the release. A stale base, changed accepted tree, non-release source
  edit, or missing guard verdict cannot obtain release evidence reuse.
  Verify that the PR check updates on new commits and ordinary PRs retain
  their existing scheduling and merge behavior.
- Use a fake notes provider to test the successful draft, a rejected or
  unusable response, and a missing key. Verify that each draft uses the
  expected changelog text and that a review edit reaches the published
  release body in a dry-run fixture. Verify stale proposal handling without
  sending an external request.
- Update the [release guide](../../docs/releases.md), the CI planning and
  publication docs, and the rust-devops skill with the change. The
  evidence-store implementation and configured release App are prerequisites
  for end-to-end use. Validate with fixtures and the existing dry-run path.
  A live release, tag, or distribution write requires a separate author action.

## Open Questions

### Where should CI record the exact proven commit behind the draft? (resolved by ruling `proven-commit-record`: evidence-store record)

The guard and publication job must recover H and the selected package set
after author edits, force-pushes, workflow retries, or a later merge. GitHub
can identify the App-created PR, but its branch and base ref can move. The
evidence-store spec records H in the release manifest after acceptance.
The PR check needs the original association before that manifest exists.
This decision affects both specs and is required before planning the
workflow handoff.

- **Store one immutable record per draft in the existing evidence store.**
  The release operator records the repository, PR number, H, and the
  release-plz package set. The planner reads it with its existing read-only
  access. This survives branch edits and separate workflow runs, and gives
  publication the same inputs the PR check used. It adds a record type and
  requires recovery if creating the PR succeeds but recording it fails.
- **Keep the association in a trusted workflow artifact.** Bind the artifact
  to the run that created the PR, and look it up through that run's GitHub
  identity. This avoids an evidence-store record. It makes the check depend
  on GitHub run discovery and artifact retention. An expired or unavailable
  artifact would require recreating the draft before it could publish.

**Recommendation.** Use the evidence-store record. The existing release
operator can write it, and the planner can check it without extra write
permissions. Use a conditional write so a retry cannot change H or the
package set. When the record is missing, plan normally and refuse
publication. The operator can repair a partial creation from its original
trusted inputs or close the incomplete draft and recalculate from current
`main`.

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

## Implementation guidelines

The existing Python planner may gain the guard call while the Rust planner
replacement is pending. Keep the decision logic in Rust and add no new
Python modules. Use Rust or TypeScript for new code and keep any Just recipes
as wrappers around the implementation.
