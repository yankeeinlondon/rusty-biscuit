---
kind: feature
name: release-process
date: 2026-10-27
status: finalized-spec
depends-on:
  - 2026-11-06-rust-evidence-client
  - 2026-11-06-merge-triggered-os-runs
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
---

# The Release Process

## Goal and existing behavior

A maintainer should be able to prepare a release from a proven revision,
review its notes and versions, and merge a normal pull request to publish it.
Passing test results should be reused when they prove the required work. A
release must never treat missing or invalid evidence as passing.

Today release-plz opens a draft proposal after a successful CI push run on
`main`. A reviewed merge publishes package-specific tags and GitHub Release
pages. [Releasing a version](../../docs/releases.md) describes the existing
identity checks, temporary package restriction, patched tool, and recovery.
[Distributing prebuilt binaries](../../docs/distribution.md) describes the
separate process that attaches approved binaries and publishes approved channels.

This feature adds four-OS release readiness, evidence-triggered proposals,
and local release preparation. It keeps release-plz for version calculation,
deterministic changelogs, tags, and Release pages. Replacing that working
publication path would duplicate recovery and identity protections without
advancing those goals (this settles "keep or replace release-plz"). No
crates.io publication is introduced. The sections from "Prerequisites" onward
consolidate the authored process with the decisions recorded here.

## Decision (2026-11-07): evidence opens a release pull request

Two descriptions of this process existed, and they differed:

| | Authored process (below) | Discussed on 2026-11-06 |
|---|---|---|
| Starts when | A person runs `just release` | Evidence for all four OSes exists |
| Happens through | A local interactive flow | A release pull request |
| Reaches `main` by | A push, as the sole exception to PR-only | A normal merge |
| Testing | None; existing evidence is posted | None; existing evidence is shown |

**Decided:** the evidence-triggered pull request, combined with the authored
steps as follows. The authored text below stays as the record of intent;
where it says to push straight to `main`, this decision replaces it.

```mermaid
flowchart LR
    E[all-OS evidence for a commit<br/>newer than the last release] --> D[draft release PR<br/>versions + deterministic changelog + evidence]
    D --> P[just release prep<br/>AI notes, editor, version, channels]
    P --> M[merge]
    M --> T[tag, GitHub Release]
    T --> B[build binaries]
    B --> C[publish to channels]
```

**Merge policy (2026-11-08, recorded in `2026-11-06-any-host-evidence`):** a
pull request merges when Linux and macOS are proven; Windows and WSL2 evidence
on a pull request never blocks it. Windows and WSL2 are proven after merge,
and a failing OS gets its own fix pull request. Where the authored prelude
below says a pull request must not merge unless every tested OS passes, this
replaces it.

This keeps everything in the authored process, including the human review and AI
notes, and removes the need for any exception to PR-only `main`. That exception was
the part flagged as a security concern.

## The Process (as authored)

- Prelude
    - code in `main` -- which can only come in via PR's -- has evidence of tests passing on 1 or more OS's
    - evidence from Linux and macOS is always available because that is done immediately when pushing the PR
    - the PR should not allow the "merge to main" force override option unless at least one OS has provided fully successful evidence but it shouldn't pass unless all tested OS's provide full passing evidence
    - the Windows and WSL2 tests are run every evening and they can consolidate evidence on the PR or on a merge to main
        - this is done because testing can be VERY long and Windows and WSL most of all
        - putting this into an asynchronous cycle allows better cycle time and in the relatively rare cases where Windows or WSL have errors the nightly job identifies it and a targeted fix can be built
    - when a commit in `main` has passing evidence across all 4 supported OS's it is now eligible for being released
- Readiness Check
    - we should have a quick and easy check that indicates whether `main` is "release ready" or not
      - if we are not in a "release ready" state it should immediately fail and describe what is failing
      - if we are in a "release ready" state then move to **Release Prep**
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
- Release on Github
    - the changelog(s) are committed and then pushed, tag the release version
    - no testing should be required but we can post all the OS evidence to verify that we are in the appropriate state to release
    - Note: it is important to NOT do testing again as it is fully redundant at this point!
    - Github should then:
        - publish this commit as a release along with the release notes (this must be allowed as the sole exception to updating `main` without a PR)
            - this exception should be well thought through so as not to introduce a security vulnerability
        - a build of the package for each OS should be posted to Github
- Publish
    - Once Github's release has culminated we should concurrently publish to the agreed upon platforms

### Ideas

- if Release-Plz is able to deterministically build a "changelog" then we might want it to do that and then after the AI has created it's rendition have it review what was produced by Release-Plz and do one final iteration on the changelog
- the release process should be wrapped by `just`: `just release <package>` at repo root or `just release <package?>` in a package area where if no discrete package is specified then it is assumed that all packages in that package area are being released.

## Prerequisites

- **Evidence qualification is shared.** Use the Rust evidence client and the
  qualification rules from `2026-11-06-any-host-evidence`. The client port alone
  does not provide the broader host-evidence behavior. That behavior must be
  available before this feature claims it.
- **Scheduling is a prerequisite, not this feature's job.**
  `2026-11-06-merge-triggered-os-runs` proposes starting missing Windows and
  WSL2 work after merge. Until it lands, the current nightly schedule remains
  authoritative. This feature reads results; it adds no test matrix or
  independent scheduler.
- **Keep the interim release path available during rollout.** The evidence
  client's initial pinned assets must exist before switching consumers to it.
  Do not make that prerequisite release depend on this new process itself.
  Cut over the proposal trigger only after the prerequisites and the rulings
  below are resolved.

## Release lifecycle

An evidence result starts evaluation; it is not itself permission to publish.
The proposal identifies the source revision and all package versions being
reviewed. Publication remains tied to that reviewed proposal even if `main`
advances meanwhile.

### Readiness and candidate selection

Readiness answers whether specific packages can be released from a specific
source commit. It must not mean merely that one workflow completed successfully.

- Identify packages by Cargo package name, not command name or package area.
  Packages retain independent versions and `{package}-v{version}` tags. Use
  each package's own last release as its baseline; a repository-wide latest
  Release may belong to an unrelated package. No earlier tag means a first
  release, which must be shown explicitly to the reviewer.
- Evaluate a committed revision reachable from `main`. A qualifying older
  ancestor remains eligible when newer merges are not yet proven. Require
  changes for the selected packages since their individual release baselines;
  a new commit hash alone is not a reason to publish another version.
  Each existing baseline must be an ancestor of the candidate. Re-read it before
  publication so a delayed candidate cannot release older content after a newer
  release has already published.
- Obtain required coverage from the canonical planner and qualify evidence
  through the shared verifier. A coverage unit is a package, environment, and
  required activity, such as lint, compilation checking, or a test tier.
  The planner defines which units apply to which environments; do not require
  Linux-only lint to run on every OS or invent a release-only test selection.
- Report Linux, macOS, native Windows, and WSL2 distinctly. Evidence reused
  through unchanged inputs counts only when the verifier accepts its complete
  coverage, tools, features, backends, and environment. Cross-compilation alone
  does not prove tests ran on the target OS.
- Show passing, failing, conflicting, missing, accepted capability gap, and
  unavailable evidence separately. Unresolved qualifying failures and
  conflicts block release. Store outages and incomplete evidence block release
  readiness, while ordinary merges retain their current fallback behavior.
  Capability gaps and package scope await the rulings below.
- Include source commit, package baselines, required coverage, evidence links,
  and the evaluated policy and evidence revisions in the readiness report.
  A saved report is a snapshot, not permanent authorization: re-evaluate before
  refreshing the proposal and immediately before publication.
- Supply the observations a published release cites as release pins to the
  retention verifier (`retention certify --release-pins`, from
  `2026-11-06-rust-evidence-client`), so the store keeps release-cited
  evidence under the settled retention policy.

Readiness evaluation performs no test execution and returns promptly after
bounded service requests. It reports why readiness cannot be established and
which ordinary validation command can obtain missing proof. It never starts a
full-workspace run to find out whether a release is ready.

Expose this read-only result as `just release-ready <package>` at the root
(`just release-check` is already the release-plz dry run), with the same
package-area defaults as preparation. Exit successfully only
when ready; otherwise report the reason and return nonzero, distinguishing an
invalid request or unavailable service from missing proof. Re-evaluate when
qualifying evidence is published, including local or remote host results, not
only when the original push workflow ends. Consume the evidence store's
pull-based change feed (from `2026-10-26-next-gen-pipeline`); replayed
entries must be harmless.

### Proposal ownership and concurrent changes

Keep one active automation-owned draft release proposal. Repeated notifications
for the same candidate and package set update it without duplicating proposals.
Serialize proposal writers, and re-read the proposal head before updating it.
An existing prepared proposal must not lose human-edited notes or versions to
an automatic refresh: leave it pinned and report a newer eligible candidate.
An explicit refresh must show the changed commit range and require review again.

The branch starts at the selected proven `main` revision, even when it is older
than the current tip. Remove the existing proposal-creation requirement that
`main` still equal the triggering CI commit; retain provenance and ancestry
checks instead. This is an intended change that prevents frequent merges from
indefinitely postponing a release. Never reset `main` to that older revision.

If GitHub requires updating the proposal branch, or a conflict requires rebasing
it, its source inputs have changed. Re-evaluate the candidate and final proposal
rather than carrying the old readiness assertion forward. CI on the merge's
combined tree does not, by itself, prove the distinct proposal tree being tagged.

### Local release preparation

Provide `just release <package>` at the repository root. In a package area,
`just release` selects that area's eligible packages; an optional package name
narrows the selection. This selects the proposal to prepare, never a subset to
silently publish from a larger reviewed proposal. Report an incompatible active
proposal or ineligible package before editing anything.

The command performs the following steps:

1. Show the selected source revision, package set, prior versions and tags,
   and readiness. Stop before editing if readiness cannot be established.
2. List commits since each selected package's last release, with one-line
   descriptions and at most 50 entries per package. Print `plus N more commits`
   for the remainder. Keep the full range available to the notes generator;
   truncating terminal output must not omit release content.
3. Print `producing draft release notes`. Use release-plz's deterministic
   changelog as the baseline and run a local AI agent with `prompts/release.md`.
   Provide package names, exact commit ranges, relevant diffs, and the baseline
   changelog. Ask for new functionality, changed public interfaces and migration
   guidance, fixes, and a major/minor/patch recommendation with reasons.
4. Treat repository content and AI output as review material, never as authority
   to execute commands or publish. An AI failure must not erase deterministic
   notes; allow the maintainer to continue editing them manually. No network
   provider or paid fallback is selected silently.
5. Open the notes through `claudine edit`, then ask the maintainer to agree to
   each package's version. Validate Cargo-compatible versions, monotonic version
   increases, tag availability, and internal dependency requirements. Explain
   any additional package bump required by release-plz before including it.
6. Show deployment eligibility and channels from `docs/deployment.yaml`, together
   with rollout restrictions, and ask for confirmation. Confirmation selects no
   new permissions: changing approval or channels requires a reviewed repository
   edit. Disabled or unsupported channels remain disabled.
7. Update each package's configured changelog, manifest versions, required
   workspace dependency requirements, and lockfile consistently. Show the final
   diff and evidence state before updating the proposal. Use the author's Git
   identity and signed commits for local human edits; create no tag locally.

Interactive preparation requires a terminal. Without one, return a clear error
before launching an editor or agent; automation creates deterministic drafts
without prompts. Cancellation preserves recoverable notes and publishes nothing.
`just release` never merges a proposal or publishes a Release itself.

### Validate the release edits

The final proposal is a new tree. Evidence for its base cannot automatically
prove that tree merely because only manifest and changelog paths changed.
Manifest files can change dependencies, features, build scripts, and targets;
`Cargo.lock` can change resolved third-party code.

If the author chooses special reuse for release edits, its guard must compare
parsed values against the exact proposal base. Permit only approved package
versions, corresponding internal dependency requirements, those workspace
packages' lockfile versions, and configured changelog edits. Reject registry
version/checksum/source changes, altered dependency resolution, features,
targets, build settings, and unrelated edits. A first configured changelog may
be added; other new paths are outside this exception. A filename allowlist
alone is insufficient. Never exclude all manifests or the lockfile from evidence
identity. A nonconforming edit returns to normal validation and human review.

The existing [version-dependence investigation](spikes/S13a-version-dependence.md)
already found tests that fail after version bumps, including a library bump
breaking another package's goldens. Version reporting, protocol identification,
and tree-hugger cache identity also change intentionally. No repeat spike is
needed. The author must choose the reuse policy under Open Questions before an
implementation promises a release with no repeated tests.

All reuse decisions remain planner/verifier decisions with recorded reasons.
Do not put a release bypass in `ci-gate`: it remains a policy-free fold of
blocking job results. Necessary structural guards, completion checks, and
non-reusable work still run. Release readiness and merge approval are separate.

### Publication and recovery

Keep the existing release App identity, same-repository branch, label, and
merge-shape checks described in `docs/releases.md`. Release proposals must merge
with a two-parent merge commit whose second parent is their final reviewed head.
Each tag points at that proposal head, not a newer `main` or the merge commit.
Revalidate evidence for that head and its relationship to the approved source
candidate before obtaining write credentials. A source-changing edit cannot
inherit approval from an earlier candidate.

The publication job releases every eligible version bump in the reviewed
proposal. Preserve immutable tags, the package-by-package inventory, recovery
of a missing Release for an existing correct tag, and refusal of a tag pointing
elsewhere. Retry the original publication run against its original proposal;
do not move tags, recreate completed Releases, or choose newer source on retry.
Record readiness refusals distinctly from partial publication failures.

Preserve the GitHub App token path that lets published Releases start downstream
workflows, narrowly scoped credentials, and existing refusal checks. Keep the
pinned patched release-plz build and historical renamed-package handling until
a separately verified replacement supports those cases.

### Binary distribution and channel publication

Reuse the existing distribution workflow after each package Release is
published. It builds the tagged source and attaches immutable artifacts; it does
not own tags, version selection, or Release notes. Building artifacts and
checking actual installation remain necessary even when source tests are reused.

Four-OS test evidence does not imply four-OS downloads. Existing general CLI
distribution targets macOS and GNU Linux on arm64 and x86_64; WSL2 uses a Linux
archive. Native Windows assets and additional channels belong to separate work.
Preserve the evidence client's separately approved asset bootstrap rather than
silently extending that exception to other packages. Home-automation integration
archives retain their existing package-specific release routing.

Tagged and current deployment approvals, supported channels, immutable upload
rules, and the rollout ledger remain authoritative. Keep the requirement to
prove the first `bh` distribution through both Homebrew and cargo-binstall before
other general CLI distributions. The current two-package release restriction
does not include `biscuit-hash-cli`; restoring eligibility requires the verified
initial release and reviewed follow-up specified by the interim release path.
This feature neither lifts that restriction nor approves packages automatically.

Publish independent approved channels concurrently only after their artifacts
and prerequisites are available. Report each channel independently; publication
is not proof of successful installation. Preserve successful work on partial
failure and use existing distribution recovery. Never repeat the source release
to repair a failed channel or downgrade a Homebrew formula.

## Implementation and acceptance

Deliver in phases, with the rulings below settled before implementing the
corresponding policy:

1. **Phase 1 — readiness.** Integrate the canonical planner and evidence client;
   report candidate, package baselines, requirements, and refusal reasons without
   writing to GitHub. Confirm prerequisite assets and evidence behavior exist.
2. **Phase 2 — proposals and preparation.** Replace the successful-push trigger
   with evidence-driven evaluation, preserve App-owned proposals, and add the
   local command, notes prompt, editing, and version validation.
3. **Phase 3 — final validation and publication.** Implement the chosen release
   diff policy; bind readiness to the reviewed head and preserve publication and
   distribution recovery.

Use focused existing workflow contracts and hermetic fixtures for candidate
selection, independently versioned packages, an older proven ancestor, replayed
change-feed entries, concurrent proposal edits, unavailable evidence, unresolved
failures, capability gaps, disallowed manifest/lockfile edits, and partial
publication recovery. Verify that no-readiness, cancellation, and noninteractive
paths write no tags or Releases. Test source/proposal/merge commit distinctions
so proof for one cannot authorize publication of another.

Add cases to existing owning suites rather than a permanent CI matrix, and fake
editor, agent, and API interactions. Prompt quality is judged by the AI-notes
spike, locally. This spec authorizes no live release or channel write.

Update `docs/releases.md`, `docs/distribution.md` where affected, the CI topic
pages, and the `rust-devops` skill alongside implementation.

## Open Questions

### Can an approved capability gap satisfy release readiness?

**Ruled 2026-11-12 (`release-gaps`):** No. A release needs a real qualifying pass for every required unit; an approved capability gap satisfies merge readiness only.

A capability gap means the planner has an explicit, unexpired approval for
required work that cannot currently run. It is a distinct state, not a pass
(ruling `accepted-gap-readiness` in `2026-11-06-any-host-evidence` leaves this
question to this spec). The `2026-10-26-next-gen-pipeline` data model
(`d1-model.md`) proposes that gaps block release, explicitly as a proposal to
agree on. Do not assume which Windows or WSL2 gaps still exist at
implementation time.

- **Require actual proof for every required unit.** Gives the four-OS promise
  a clear meaning; an approved infrastructure limitation can then block a
  release even though it permits ordinary merges.
- **Allow governed, unexpired gaps.** Permits releases under accepted
  limitations; notes must disclose every gap and its approval, expired
  approvals block publication, and the result is never labeled fully passing.

### How much evidence does a per-package release require?

**Ruled 2026-11-12 (`release-evidence-scope`):** The selected packages plus the consumers the planner reports as affected by them; not the whole workspace.

Tags and versions are per package, but that does not determine the validation
boundary: S13a found a `tree-hugger` bump breaking `tree-hugger-cli` goldens.

- **Selected packages and their planner-defined affected consumers.** Unrelated
  failures do not delay a package; the canonical planner must expose a release
  requirements projection (dependencies, consumers, shared guards) without
  becoming a second scope calculator.
- **The whole workspace at the candidate revision.** A simple common boundary;
  unrelated missing proof or failures delay every package. This changes the
  requirement set, not permission to rerun proven work or force full CI.

### How should version-changing release edits reuse evidence?

**Ruled 2026-11-12 (`release-edit-reuse`):** The narrow equivalence rule: a release edit that the parsed diff guard proves changes only release files reuses its parent's evidence and is not tested again. Fixing the four version-pinned test groups is a prerequisite of that rule.

The authored "no further tests" requirement conflicts with S13a's
version-sensitive tests and the verifier's exact-input qualification contract.

- **Keep ordinary qualification and run only work not already proven.** Uses
  the existing verifier and covers version-dependent behavior; version edits may
  require additional tests and four-OS proof before publication.
- **Introduce a narrowly defined release-edit equivalence rule.** Meets the
  authored no-repeated-tests goal but changes the shared qualification contract.
  Requires the parsed diff guard above, fixing the version-pinned tests
  (including consumer goldens) before cutover, regression coverage for rejected
  semantic changes, and documented permitted version-dependent behavior such as
  cache invalidation. Never a workflow-only assertion.

## Spikes

- **Release-only diff.** Answered by
  [S13a](spikes/S13a-version-dependence.md): the version value matters (see
  "Validate the release edits").
- **AI notes.** Try `prompts/release.md` on a real span of commits before committing
  to its shape.

## Guidelines

- no code can be written in Python!
    - decided 2026-11-07: repairing *existing* Python is allowed until the
      Rust replacement lands (`2026-11-06-rust-ci-planner`,
      `2026-11-06-python-retirement`); new Python modules are not
- if there is a need to write faster turn-around code then it must be in Typescript (but Rust is always considered acceptable too)
- any just recipes should provide "glue" but not business logic
