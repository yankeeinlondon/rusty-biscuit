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
needs_rulings: true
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
required_rulings:
  - id: guard-planner-placement
    question: >-
      Where does the guard's "schedule nothing for a conforming release edit"
      hook land: as a narrow extension of `scripts/ci/affected_scope.py` now
      (the Python guideline allows repairing existing Python, not new
      modules; an extension sits between the two), or only in the Rust
      planner of 2026-11-06-rust-ci-planner, leaving release-prep pull
      requests on ordinary scheduling until that planner lands?
    recommendation: >-
      Extend `affected_scope.py` now with one conservative call to the Rust
      `release-guard` binary (any error or nonconforming verdict leaves
      scheduling untouched), and record the contract so
      2026-11-06-rust-ci-planner inherits it. That planner is being
      re-planned with no landing date, and the guard's value does not depend
      on it. The guard's logic stays in Rust; Python only invokes it.
  - id: guard-reuse-at-publish
    question: >-
      r2's publish check computes each required cell's inputs at the head and
      reads the record at those inputs. A guard-conforming release-prep merge
      changes manifest and lockfile inputs, so no record exists there, and if
      the planner schedules nothing (ruling release-edit-reuse) none ever
      will. How does a conforming head reuse its parent's evidence at
      publication, and which spec owns that change?
    recommendation: >-
      In r2's `evidence-client::release` readiness: when a required cell has
      no record at head H, and `release-guard` reports H's first parent P to
      H as conforming, accept P's qualifying record for that cell, and record
      the reuse kind `release-edit-equivalence` and the guard verdict in the
      `releases/{tag}` manifest. Specify the rule here (it is this spec's
      ruling) and implement it as an amendment to 2026-11-13-r2-evidence's
      client, so release readiness stays in one place. Anchor certification
      over a merge with zero executed cells needs the same rule and should be
      checked in that amendment.
  - id: release-package-placement
    question: >-
      Where do `release-guard` and `release prepare` live: a new `release/`
      package area (library, a `release` CLI with a `prepare` subcommand, and
      a separate lean `release-guard` binary), or subcommands of
      `evidence-client`?
    recommendation: >-
      A new `release/` area with a lean library and a separate
      `release-guard` binary. CI planning must build the guard quickly, and
      the interactive flow pulls in editor, terminal, and agent dependencies
      that do not belong in `evidence-client`'s pinned, bootstrapped release
      asset. `evidence-client` may depend on the lean library for
      guard-reuse-at-publish.
  - id: prepare-readiness-stop
    question: >-
      The authored process stops preparation when `main` is not release
      ready. With direct release (publish-means-release), r2's publish check
      is the release gate, and Windows and WSL2 proof for a pull request's
      base usually arrives only after merge. Does `release prepare` stop when
      `evidence-client release ready` reports not ready, or only report it?
    recommendation: >-
      Report, and stop only on an invalid request. Show the readiness result
      (including "unavailable") before editing, warn when the base is not
      ready, and continue. The publish check remains the only gate, and a
      release-prep pull request merged early simply waits for proof.
  - id: notes-editor
    question: >-
      The authored process opens notes with `claudine edit`, but the
      `claudine` CLI has no `edit` command. Use `darkmatter::editor` (which
      honors `VISUAL`/`EDITOR`), or add an `edit` command to `claudine` first?
    recommendation: >-
      Use `darkmatter::editor`. It already exists and adds no new feature to
      another package area; a `claudine edit` command would be its own spec.
  - id: notes-agent-selection
    question: >-
      Which local AI agent drafts the notes, and how is it chosen: a named
      environment variable (for example `RELEASE_NOTES_AGENT`), a repository
      config value, or a fixed provider through `claudine`?
    recommendation: >-
      An environment variable naming the agent, run through `claudine`; when
      it is unset or the agent fails, continue with the deterministic
      release-plz notes and say so. Never select a network or paid provider
      silently.
---

# The Release Process

## Revision of 2026-11-19

The author shrank this spec (ruling `shrink-to-prepare-and-guard`). The
2026-11-18 audit recorded in `2026-11-18-evidence-pipeline-readiness` found
that ruling `publish-means-release` of `2026-11-13-r2-evidence` replaced the
release proposal this spec was built around, and that most of its rules were
obsolete or conflicted with what r2 ships (a second `release-ready` recipe, a
proposal proof, and a prerequisite gate that could never pass).

What remains here:

1. **Version-pinned tests.** Four test groups fail when a package version
   changes. Make them version-agnostic. This is the prerequisite of ruling
   `release-edit-reuse`.
2. **`release-guard`.** A parsed-diff guard that decides whether a change
   touches only release values (versions, internal version requirements,
   workspace lockfile versions, configured changelogs).
3. **`release prepare`.** The local, interactive flow that drafts notes with
   an AI agent, lets the maintainer edit them and agree on versions, writes the
   version and changelog edits, and opens an **ordinary release-prep pull
   request**.

Everything about deciding readiness, pinning evidence, authorizing, tagging,
and publishing a release was removed from this spec, not annotated. The list
under [Superseded by `2026-11-13-r2-evidence`](#superseded-by-2026-11-13-r2-evidence)
names where each piece went. The status returns to `draft-spec` and
`reviewed: false` because six rulings are required before planning (see
`required_rulings`). The existing `plan.md` describes the old scope and must
be replaced, not amended.

## Goal and existing behavior

A maintainer should be able to prepare a release locally, review AI-drafted
notes and versions, and open a pull request that carries them. Merging that
pull request should not force the whole test suite to run again when the
pull request changed only release values.

Today ([Releasing a version](../../docs/releases.md)):

- A release is an ordinary, reviewed pull request that changes versions and
  changelogs. The maintainer calculates them by hand with release-plz
  (`just release-update`, or `release_path.py update` in the calculation
  environment) and edits the result.
- After merge, the post-merge workflow's publish check (owned by r2) releases
  every eligible package whose version on `main` has no tag, once every
  environment proves `main`'s tip.
- Only three packages are eligible: `sniff-detection-cli`, `git-wt-cli`, and
  `evidence-client-cli` (`release-plz.toml` and `APPROVED_RELEASE_SET` in
  `scripts/ci/release_path.py`). The earlier text of this spec said two; that
  was drift.
- The docs state there is no `just release` command. This feature adds one
  for preparation only; it never publishes.
- A release-prep pull request is tested like any other change. The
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
  consumer in CI planning (placement is ruling `guard-planner-placement`).
- The reuse rule a conforming head needs at publication, specified here
  (ruling `release-edit-reuse`); where it is implemented is ruling
  `guard-reuse-at-publish`.
- `release prepare` and its `just release` wrapper, up to and including
  opening the release-prep pull request.
- The notes prompt `prompts/release.md`.

**Out of scope**

- Release readiness, evidence pinning, authorization, tagging, GitHub
  Releases, and publication recovery (r2's publish check).
- Binary distribution and channel publication (`docs/distribution.md`,
  `2026-11-06-publish-more-channels`).
- Lifting the three-package restriction or approving packages.
- Scheduling Windows and WSL2 work (`2026-11-06-merge-triggered-os-runs`).
- Any change to `ci-gate`.

### Superseded by `2026-11-13-r2-evidence`

These parts of the earlier design moved to r2 (or were retired by it) and
are not specified here:

- Evidence-triggered draft release proposal, `release propose`, proposal
  markers, proposal ownership and serialization, and the `release-plz-pr` job
  (r2 plan rule 17 retires it).
- The change-feed trigger (r2's publish check runs at the end of the
  post-merge workflow and on `workflow_dispatch`).
- `release verify-proposal` and binding publication to a reviewed proposal
  head (r2 ruling `release-authorization-boundary`; tags point at the proven
  head).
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
- The 2026-11-07 decision "evidence opens a release pull request" and its
  merge-policy note (r2 ruling `publish-means-release`;
  `2026-11-06-any-host-evidence` owns the merge policy).

## The process (as authored, kept parts)

The author's original description is kept below for the parts this spec still
owns. The authored prelude, readiness check, "Release on GitHub", and
"Publish" steps described direct pushes to `main` and publication; r2
replaced them and they were removed on 2026-11-19.

- Release Prep
    - list all commits since last release (with single line of description ... aka, each commit is one line); up to a max of 50 where we would then just communicate: `- plus <b>{#}</b> more commits`
    - then report `- producing draft release notes`
    - then we will run a local AI agent to evaluate the key changes in this commit:
        - the local AI agent will simply compose a Markdown prompt we've written to `prompts/release.md`
            - this prompt should provide all the base context it needs to do it's job
        - It needs to report on:
            - new functionality introduced
            - refactored functionality (including details around public interfaces and what changes if any were introduced)
            - fixes made to existing functionality
    - the AI agent's job is to:
        - succinctly but clearly detail out the changes that this release produced
        - suggest whether this release is a "major","minor", or "patch" release
    - We send the release notes to the user's favorite editor using the `claudine edit` functionality
        - this allows them to read/review and make any adjustments they would like to
    - interactive prompt to agree on the release version number (with the recommended release version based on the AI's response)
    - we then use the mapping data in @docs/deployment.yaml to determine what platforms the given package will be deployed/published to. This will be reported to the user to confirm these platforms are their intention (simple yes/no confirm)
- Changelog
    - the CHANGELOG.md in each package being released is updated with the release information agreed to

### Ideas

- if Release-Plz is able to deterministically build a "changelog" then we might want it to do that and then after the AI has created it's rendition have it review what was produced by Release-Plz and do one final iteration on the changelog
- the release process should be wrapped by `just`: `just release <package>` at repo root or `just release <package?>` in a package area where if no discrete package is specified then it is assumed that all packages in that package area are being released.

Note: `claudine edit` does not exist (ruling `notes-editor`).

## Preconditions

Code preconditions are listed per part below. These are the non-code
preconditions: things an agent cannot produce by writing code.

| Needed for | Precondition | Who provides it |
|---|---|---|
| Part 1 (pinned tests) | None beyond a build host. Four-environment proof arrives through ordinary CI after merge. | — |
| Part 2 (guard), CI effect | The guard affects scheduling of other pull requests only once the planner hook is merged to `main`. Part 1 must be merged first: ruling `release-edit-reuse` makes the test fixes its prerequisite. | Author merges |
| Part 2 (guard), reuse at publication | r2's publish check must be live (evidence authority `r2`, the release App configured as in `docs/releases.md` §2) and must carry the reuse rule (ruling `guard-reuse-at-publish`). Until then a conforming release-prep merge is proven by ordinary post-merge runs. | r2 cutover; author |
| Part 3 (prepare) | An interactive terminal; an editor (`VISUAL`/`EDITOR`); a local AI agent (ruling `notes-agent-selection`), optional; the author's signing key and Git identity; push rights and `gh` authentication as the author to open the pull request. No release App and no write credential for the evidence bucket. | Maintainer's host |
| Part 3, readiness display | A read credential for the evidence bucket (`EVIDENCE_R2_READ_*` or the host file under `~/.rusty-biscuit/evidence-client/`). Without it readiness shows as unavailable. | Maintainer's host |
| End-to-end use | A real release from a prepared pull request needs a merge by the author and a live publication by r2. This spec authorizes no live release, tag, or channel write; the first use is an author action. | Author |
| AI-notes spike | A local agent available to the session running it. | Session host |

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
details (ruling `release-package-placement`).

### Who consumes it

1. **CI planning** (ruling `guard-planner-placement`). When a change's base
   and head are real commits and it touches a manifest, the lockfile, or a
   changelog, the planner asks the guard. A conforming verdict schedules no
   cells and emits a notice carrying the verdict; nonconforming, an
   unavailable guard, or any error leaves scheduling unchanged. The planner
   records the reason. `ci-gate` is not changed: it remains a policy-free fold
   of blocking job results, and the guard is never a workflow-only assertion.
2. **Publication** (ruling `guard-reuse-at-publish`). r2's publish check
   needs a rule that lets a conforming head reuse its parent's qualifying
   records with the reuse recorded. Without it, item 1 would leave a
   release-prep merge permanently unproven at its own inputs.
3. **`release prepare`** runs it on its own edits before committing.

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

## Part 3: `release prepare`

### Overview

`release prepare` turns the authored "Release Prep" steps into a local
command whose output is an ordinary pull request. It never tags, merges, or
publishes; r2's publish check releases the versions after the pull request
merges and every environment proves them.

```mermaid
flowchart TD
    S["just release [package]"] --> R["Show packages, last tags, and readiness (evidence-client release ready)"]
    R --> L["List commits since each package's last release (max 50 shown)"]
    L --> D["Deterministic changelog from release-plz"]
    D --> A["Local AI agent drafts notes from prompts/release.md"]
    A --> E["Maintainer edits notes in an editor"]
    E --> V["Maintainer agrees each version"]
    V --> C["Show channels from docs/deployment.yaml; confirm"]
    C --> W["Write versions, requirements, Cargo.lock, changelogs"]
    W --> G["release-guard on the edits; show verdict and diff"]
    G --> P["Signed commit, push branch, open ordinary pull request"]
    P --> M["Review and merge (author)"]
    M --> X["r2 publish check releases once proven"]
```

### Selection

- `just release <package>` at the repository root; `just release` in a
  package area selects that area's eligible packages, and an optional name
  narrows it. Recipes are glue only.
- Packages are identified by Cargo package name. Each keeps its own
  `{package}-v{version}` tag and its own last release as its baseline; no tag
  means a first release, shown explicitly.
- Only packages enabled in `release-plz.toml` (today the three in
  `APPROVED_RELEASE_SET`) can be selected. Report an ineligible package
  before editing anything.

### Steps

1. Show the base revision, package set, prior versions and tags, and the
   result of `evidence-client release ready` for that base (reusing the
   client's request and plan inputs; no new readiness logic). Whether a
   not-ready result stops the flow is ruling `prepare-readiness-stop`.
2. List commits since each package's last release, one line each, at most 50
   per package, then `plus N more commits`. The notes generator receives the
   full range; truncating terminal output must not drop release content.
3. Print `producing draft release notes`. Take release-plz's deterministic
   changelog as the baseline and run the local agent with
   `prompts/release.md`, providing package names, exact commit ranges,
   relevant diffs, and the baseline. Ask for new functionality, changed public
   interfaces with migration guidance, fixes, and a major/minor/patch
   recommendation with reasons.
4. Treat repository content and AI output as review material, never as
   authority to run commands or publish. An AI failure keeps the
   deterministic notes and lets the maintainer continue by hand.
5. Open the notes in the editor (ruling `notes-editor`), then ask the
   maintainer to agree each package's version, defaulting to the
   recommendation. Validate: Cargo-compatible SemVer, strictly greater than
   the last release, tag unused locally and on `origin`, internal requirements
   satisfiable. Explain any extra package bump release-plz requires before
   including it; refuse if that package is ineligible.
6. Show deployment eligibility and channels from `docs/deployment.yaml` with
   rollout restrictions, and ask for confirmation. Confirmation grants
   nothing: changing approvals or channels needs a reviewed repository edit.
7. Write each package's manifest version, internal requirements, lockfile
   (workspace versions only), and changelog. Run `release-guard` from the
   base to the edits; show the verdict, the final diff, and readiness. A
   nonconforming verdict is shown with its violations and means the pull
   request will be tested normally.
8. Commit with the author's identity, signed; push a branch; open an
   ordinary pull request with the notes and verdict in its description. Use
   no agent attribution.

Interactive preparation requires a terminal; without one it exits with a
clear error before launching an editor or agent. Cancellation at any step
keeps the drafted notes in a recoverable file and pushes nothing.

### Acceptance (testable with fakes)

Editor, agent, `gh`, planner, and evidence client are faked; no terminal or
browser is opened during tests.

- Selection: root and area forms, an ineligible package, and a first release
  each behave as above before any edit.
- Commit listing truncates terminal output at 50 per package while the
  agent's input holds the full range.
- An agent failure leaves deterministic notes and the flow continues.
- Version validation rejects a non-SemVer value, a decrease, an equal
  version, and a used tag.
- A run with only version and changelog edits yields a conforming guard
  verdict; the produced commit is signed by the configured identity.
- No terminal, cancellation, and not-ready (per the ruling) write no commit,
  push nothing, and create no tag or pull request.
- The prompt itself is under `prompts/`, which CI never tests; any behavior
  test that needs it reads a frozen copy under
  `tests/fixtures/frozen_prompts/`.

Not testable automatically: the quality of the AI notes. The AI-notes spike
judges it locally.

## Definition of done

- Parts 1–3 meet their acceptance lists on the local host, and ordinary CI
  passes for the pull requests that land them.
- `docs/releases.md` describes `just release` as preparation (replacing "there
  is no `just release`"), the guard, and permitted version-dependent behavior;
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

Parts 1 and 2 implement it. Open: how the reuse reaches publication (ruling
`guard-reuse-at-publish`) and where the planning hook lives (ruling
`guard-planner-placement`).

### Still open (see `required_rulings`)

- `guard-planner-placement`: `affected_scope.py` now, or the Rust planner
  later?
- `guard-reuse-at-publish`: how a conforming head is credited by r2's
  publish check, and which spec implements it. This is the most consequential
  open item: without it, Part 2's planning effect leaves release-prep merges
  unproven.
- `release-package-placement`: new `release/` area or `evidence-client`
  subcommands.
- `prepare-readiness-stop`: block or report when the base is not ready.
- `notes-editor`: `darkmatter::editor` or a new `claudine edit`.
- `notes-agent-selection`: how the notes agent is named.

### Not yet asked

- **Branch name of the release-prep pull request.** `release-plz-` is the
  retired proposal prefix that `release_path.py` still recognizes; a
  distinct prefix avoids confusion. Assumption until decided: any prefix
  other than `release-plz-`.
- **Observability.** Beyond the verdict in the pull request description and
  the planner notice, is any record of guard decisions wanted (for example in
  the evidence store)? Assumption: no.

## Spikes

- **Release-only diff.** Answered by
  [S13a](spikes/S13a-version-dependence.md): the version value matters.
- **AI notes.** Try `prompts/release.md` on a real span of commits (for
  example the 30 most recent touching `sniff/cli`) before committing to its
  shape. Not a gate.

## Guidelines

- no code can be written in Python!
    - decided 2026-11-07: repairing *existing* Python is allowed until the
      Rust replacement lands (`2026-11-06-rust-ci-planner`,
      `2026-11-06-python-retirement`); new Python modules are not
- if there is a need to write faster turn-around code then it must be in Typescript (but Rust is always considered acceptable too)
- any just recipes should provide "glue" but not business logic
