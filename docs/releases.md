# Releasing a version

This guide explains how to release a package in Rusty Biscuit: the one-time setup the release
automation needs, how to cut a release, how to recover when publication fails, and how to test the
release calculation from a branch. It also covers editing release notes, choosing version numbers,
and handling packages that depend on each other. You need permission to merge pull requests in this
repository; the one-time setup needs the repository owner. The ordinary release process uses
GitHub's website; the optional command examples assume you are in the repository root.

A **package** is a Rust project with its own `Cargo.toml`, name, and version. A library and its
command-line application are usually separate packages. For example, `biscuit-hash` is the
library and `biscuit-hash-cli` builds the `bh` command. Their versions can differ.

GitHub Actions runs the repository's automated steps, grouped into named **workflows**, each made
of **jobs**. This guide uses the names you will see in GitHub's Actions tab: the **Release
publication** workflow holds the one job that creates tags and Releases, **Authorize and publish
releases**, and the **Release-plz** workflow holds the read-only **Release Dry Run**.

Today, releasing creates a Git tag (a name marking a specific source revision) and a GitHub
Release page containing release notes and access to the source. It does **not** publish to
crates.io, npm, or PyPI. A separate workflow attaches prebuilt binaries, installers, and Homebrew
formulas for approved command-line packages, and can publish them to npm and PyPI (see
[Binary distribution](#binary-distribution)). Only
`evidence-client-cli` and `ci-planner-cli` are approved, for GitHub Release archives alone, and
neither has been released yet; no package enables npm or PyPI, and the distribution rollout ledger records no verified
release, so binaries and both registries remain **planned** for users. The only binaries built today are
the archives for three home-automation integrations (see
[Integration archives](#7-integration-archives)).

> **Current state.** Only `sniff-detection-cli`, `git-wt-cli`, `evidence-client-cli`, and
> `ci-planner-cli` are eligible for release ([why](#the-temporary-four-package-restriction)). Publication acts only on
> an authorization from the evidence client (see
> [How publication is authorized](#how-publication-is-authorized)), and it runs only once the
> repository's evidence authority is `r2` (the evidence bucket). Until then the release job reads
> the authority, prints a notice, and publishes nothing. The one exception is
> `evidence-client-cli-v0.1.0`, the client's own first release, which a one-time manual workflow
> publishes from Git-note evidence before that cutover (see
> [Bootstrapping the evidence client](distribution.md#bootstrapping-the-evidence-client)).

## 1. How a release flows

The release App opens a draft pull request from a tested commit on main,
called **H**. Release-plz supplies the version edits and initial changelogs.
You can edit the generated sections and package versions before merging
the draft. The accepted merge commit, called **A**, is the revision that
the package tags and GitHub Releases point to. A release guard checks that
the approved edits leave the code, external dependencies, and test inputs
covered by the evidence for H.

```mermaid
flowchart TD
    H["Main at H"] --> E["Qualify required evidence on all four environments"]
    E -->|"ready"| D["Release App opens one draft from H"]
    D --> R["Review versions and changelogs"]
    R --> A["Merge the draft at A"]
    A --> V["Verify the proposal and guard comparison"]
    V --> P["Pin H evidence and authorize A"]
    P --> T["Tag A, publish the Release, and record the result"]
```

A few GitHub terms used throughout:

- **`workflow_run` trigger.** One workflow can start when another finishes. The **Evidence
  ingestion** workflow (`evidence-ingest.yml`) starts each time the **Continuous integration**
  workflow (`ci.yml`, called `ci` below) completes. For a post-merge run on `main` (a push, or a
  dispatched re-check) it calls the release job once that run's results are recorded. GitHub runs a `workflow_run` job from
  the copy of the workflow file on `main`, not from the commit being judged, so edits to that job
  take effect only once merged. [Evidence ingestion](cicd/evidence-ingestion.md) explains it.
- **Concurrency group.** A name that makes GitHub run one job at a time. The release job uses the
  group `r2-release-publication` without cancellation, so a second request waits for an active
  publication instead of interrupting it.
- **GitHub App installation token.** A GitHub App is an identity a repository owner creates and
  installs on chosen repositories with chosen permissions. A workflow holding the App's private key
  can exchange it for an installation token: a credential that lasts at most an hour, works only
  on the repositories the App is installed on, and carries only the permissions requested. The
  release job mints one immediately before the step that writes and GitHub revokes it when the
  job ends. Every other step uses the workflow's own token, which can only read.

Merging ordinary code does not publish a release, and there is no repository command such as
`just release` that replaces this process.

## 2. Set up the release App

This is a one-time task for the repository owner. Until it is done, the release job stops with a
configuration error once it has a candidate to publish.

### Why an App instead of the workflow's own token

GitHub does not start new workflow runs for Releases created with a workflow's built-in token, so a
Release published that way would never start the integration build or binary distribution.
Changes made with an App's token do start workflows.

### Create and install the App

1. Create a GitHub App owned by the repository owner (**Settings → Developer settings → GitHub
   Apps → New GitHub App**). It needs no webhook; untick **Active** under **Webhook**. Choose
   **Only on this account** for where it can be installed.
2. Grant exactly these **repository permissions** and nothing else:

   | Permission | Access | Why |
   |---|---|---|
   | Contents | Read and write | create tags and Releases |
   | Pull requests | Read and write | open and maintain the draft Release PR, and let release-plz link the pull requests named in release notes |
   | Metadata | Read-only | required by GitHub for every App |

3. After creating it, note the **App ID** on its **General** page (a number, not the Client ID) and
   generate a **private key**, which downloads a `.pem` file.
4. Install the App (**Install App** in the App's settings) and choose **Only select repositories →
   rusty-biscuit**. The jobs request a token for this one repository only, but installing it more
   widely would still let the key reach other repositories.
5. Find the App's bot login. It is the App's slug (the name in its URL,
   `github.com/apps/<slug>`) followed by `[bot]`, for example `my-app[bot]`.

### Store the configuration in the repository

In **Settings → Secrets and variables → Actions**, add:

| Name | Kind | Value |
|---|---|---|
| `RELEASE_APP_ID` | variable | the App ID |
| `RELEASE_APP_PRIVATE_KEY` | secret | the whole contents of the `.pem` file |
| `RELEASE_APP_BOT_LOGIN` | variable | the exact bot login, including `[bot]` |

With the GitHub CLI, the same setup looks like this (example values):

```sh
gh variable set RELEASE_APP_ID --body 123456
gh variable set RELEASE_APP_BOT_LOGIN --body 'my-app[bot]'
gh secret set RELEASE_APP_PRIVATE_KEY < ~/Downloads/my-app.private-key.pem
# The jobs look the bot up by this login; it must answer with a numeric id.
gh api '/users/my-app%5Bbot%5D' --jq .id
```

Delete the downloaded `.pem` file once the secret is stored.

Leave the repository's existing pull-request settings and branch protections as they are. The App
pushes only its own `release-plz-*` branch and opens the draft Release PR from it; it never pushes
to `main`, so it needs no bypass of the `main` ruleset. The setting **Allow GitHub Actions to create
and approve pull requests** governs only the workflow's own token, so it can stay off. The App
never approves or merges the draft; the author does.

### Configuration errors and what they mean

The release job checks the configuration before any credential is minted. There is never a
fallback to the workflow's own token. The job's annotation (titled `release path`) prints one of:

| Message | Fix |
|---|---|
| `release App: not configured: repository variable RELEASE_APP_ID, repository secret RELEASE_APP_PRIVATE_KEY, repository variable RELEASE_APP_BOT_LOGIN (see docs/releases.md)` | Add every item the message lists; it names only the missing ones. |
| `RELEASE_APP_BOT_LOGIN: repository variable is not set; set it to the release App's bot login, including the [bot] suffix (see docs/releases.md)` | Shown by publication, which runs release-plz as the bot. Add the variable. |
| `RELEASE_APP_BOT_LOGIN: must be the App's bot login ending in [bot], found 'my-app'` | Set the full login, `my-app[bot]`. |
| `GET users/my-app[bot]: unexpected HTTP 404` | The login does not exist; check the slug. |

Only a run with something to publish reaches these checks. A run with no untagged eligible version
is a successful no-op whatever the configuration.

## 3. Cut a release

For example, suppose changes to `git-wt-cli` (the `wt` command) and `sniff-detection-cli` are ready
to release:

1. Merge the code changes into `main` through ordinary pull requests.
2. Wait for the **Release publication** job to open a draft for the passing
   main tip. It opens one only when every required cell at main's current
   commit H qualifies on all four environments; until then it opens nothing
   and tries again on the next run. The draft's branch is
   `release-plz-<H>-<run id>-<run attempt>` (the prefix comes from
   `release-plz.toml`, which the job checks). The job summary shows the
   package and environment readiness.
3. Review the draft's package versions, changelogs, internal dependency
   requirements, and `Cargo.lock`. You may edit the new changelog section, or
   change a version, either in GitHub's editor or by pushing to the draft's
   branch. A version change edits the manifest, the changelog heading, the
   internal requirements on that package, and `Cargo.lock` together (see
   [Choose the version](#5-choose-the-version)). A package addition to the
   proposed set or a source edit needs an ordinary pull request.
4. Mark the draft ready and merge it after CI completes. Marking it ready
   authorizes nothing; merging it is the acceptance, and its merge commit is
   **A**. The **Release guard** check shows whether the review changes
   qualify to reuse evidence from the tested base. The release job rechecks
   that decision and writes the tags at A.
5. Check the job inventory and the repository's **Releases** page for the
   tags and final notes. For recovery, open **Actions → Release publication
   → Run workflow** on main and enter main's current full commit SHA as
   `expected-main`; the job refuses to start when it is not main's tip.

If `git-wt-cli`'s approved version is `0.2.0`, its tag is `git-wt-cli-v0.2.0`. The command users run
is still named `wt`.

### How publication is authorized

The job admits one operation at a time. It resumes an authorized batch
that already has a matching tag, evaluates the accepted Release PR at the
current tip, or calculates a draft at an ordinary tip. Each draft has an
immutable provenance record keyed by pull request number.

Admission first looks for a started batch to resume. Otherwise it asks
`evidence-client release comparison` what main's tip is, and the trusted
planner runs the guard over it:

| Admission outcome | Example reason | What the job does |
|---|---|---|
| a started batch exists | | `recover`: resumes that batch (see below) |
| `ordinary` | an ordinary merge | `draft`: maintains the draft Release PR only; publishes nothing |
| `conforming` | `verified` | `publish`: authorizes and tags A |
| `rejected` | `guard-rejected`, or `changelog-input` (a changelog that shipped code embeds or a test reads) | refused: the job fails with the reason, nothing is published |
| `unavailable` | `record-missing`, `association-mismatch` | refused: the job fails with the reason, nothing is published |

For a new publication, the job verifies the GitHub merge association with
`evidence-client release comparison` (the merged pull request must be the
App's recorded draft and its merge commit must be A) and runs the guard over
H and A. The guard's package names and versions must be exactly the selected
ones, and every tag must be new; a tag of that name that already points at
another commit refuses the release. Readiness is requalified from the
canonical named-package plan at H. Passing results must cover all four
environments and every required cell, including applicable consumer checks.
The guard verdict, record digests, and full revision keys are durable before
authorization: the stored release manifest (version 2) records the pull
request, H, and the guard verdict as its `approval`, and pins H's evidence.
If the index changes before the first tag, the job requalifies the evidence
and can select a new immutable attempt. Only then does it tag A.

Publication checks the whole tag inventory before writing and rechecks the
previous tag's ancestry immediately before each candidate. Each Release's
body is the changelog section under the new version's heading at A, read
by the guard; older entries are not included, and the pull request's
description is never read. The job records the actual tag and Release after
each package.

After the first authorized tag exists, a rerun resumes the stored batch
even if main has advanced. It re-runs the guard from the stored approval's
H to A, and it keeps A as the tag target and A's changelog sections as the
notes. [Release readiness](../evidence-client/docs/release.md) describes the
client's documents and its comparison in detail.

### How the draft is kept current

Every run at an ordinary tip maintains the draft Release PR. The rules keep
at most one draft per H, never discard your edits to a current draft, and
never leave a draft based on a commit that is no longer main's tip.

```mermaid
flowchart TD
    S["Run at an ordinary tip H"] --> M{"Main still at H?"}
    M -->|"no"| W["Write nothing; the next run calculates afresh"]
    M -->|"yes"| C["Close App drafts that are stale or have no record"]
    C --> K{"A draft for H already recorded?"}
    K -->|"yes"| P["Keep it and the author's edits"]
    K -->|"no"| R{"Every required cell at H qualifies?"}
    R -->|"no"| N["Open nothing yet"]
    R -->|"yes"| O["Open the draft, then write its proposal record"]
    O --> A{"Main still at H?"}
    A -->|"yes"| D["Draft is current"]
    A -->|"no"| X["Close the draft just opened"]
```

- **Main moves before the draft is opened.** Main is checked before the
  calculation, before draft maintenance, and immediately before the draft is
  opened. If main moved while release notes were being drafted, the job
  writes nothing.
- **Main moves while the draft is opened.** Main is checked again after the
  draft is open and its proposal record is written. If it moved, the job
  closes the draft it just opened; this run opened and recorded it, so its
  provenance is known. The next run at the new tip calculates afresh.
- **A rerun at the same H** keeps the already recorded draft and preserves
  the author's edits.
- **A newer ordinary merge** makes the draft stale; the next run closes it
  and, once the new tip qualifies, opens a replacement.
- **The record write fails** (a store or credential error). The draft stays
  open without a record. Its **Release guard** check reads `unavailable`
  (`record-missing`), and it can never be published. A rerun of the same H
  (a new run attempt, so a new branch name) closes that incomplete draft and
  opens and records a replacement.

### The Release guard check

**Release guard** is a check that CI adds to a Release PR, and to the push
that lands it on `main`. It is green only when the Release PR is the App's
own draft and its review edits stay within what the guard allows: the edits
may change package versions, changelogs, internal version requirements, and
`Cargo.lock`, and nothing that would invalidate the evidence for H. An
ordinary pull request or push never shows it (the job is skipped, which
`ci-gate` counts as a pass).

```mermaid
flowchart TD
    E["Pull request or push"] --> F{"Authored by the release App?"}
    F -->|"no"| S["Release guard skipped"]
    F -->|"yes, or the lookup failed"| B["Build the comparison tools from current main"]
    B --> C["evidence-client release comparison"]
    C -->|"ordinary"| S
    C -->|"verified or unavailable"| P["Trusted planner runs the guard and writes the plan"]
    P --> G{"Plan for this head conforms?"}
    G -->|"yes"| OK["Release guard passes"]
    G -->|"no, or no plan"| X["Release guard fails"]
```

How CI decides:

1. **Prefilter.** The `scope` job checks whether the pull request's author is
   the configured bot login (`RELEASE_APP_BOT_LOGIN`) from this repository.
   For a push it asks GitHub which pull requests contain the commit. A match,
   or a failed lookup, means the event might be a Release PR.
2. **Trusted tools.** The job clones current `main` into a separate directory
   and builds `release-guard` and `evidence-client` there. Nothing built from
   the pull request's own code takes part in the decision.
3. **Comparison.** `evidence-client release comparison --event pull_request|push
   --head SHA [--pr NUMBER] --repo DIR --output json` checks the live pull
   request, current `main`, and the draft's provenance record in the
   evidence bucket (read-only). It prints one document whose `outcome` is
   `ordinary` (not an App Release PR), `verified`, or `unavailable` with a
   `reason` such as `record-missing`, `stale-base`, or `tree-mismatch`. If the
   client itself fails, CI records `unavailable` with `comparison-unavailable`
   and carries on planning.
4. **Projection.** The planner from `main` runs the guard over H and the head
   and writes the result into the plan as `release_comparison`, with outcome
   `conforming`, `rejected`, or `unavailable`. A conforming result trims only
   the work the release edit causes; earlier changes still owe their tests
   ([Planning from H to A](cicd/release-planning.md#reviewed-releases-planning-from-h-to-a)).
5. **Check.** The `release-guard` job downloads that run's plan artifact and
   nothing else. It runs even when the `scope` job failed.

The check fails when:

- the plan artifact is absent, for example because the `scope` job failed;
- the plan has no `release_comparison`;
- the plan, or its comparison, names a head other than the one CI validated;
- the outcome is `rejected` or `unavailable`;
- a `conforming` outcome is incomplete (no pull request, base, guard verdict,
  or package, or the guard verdict lists violations).

The job summary shows what the planner decided. For a rejected edit it looks
like this:

```text
| Field        | Value          |
| ---          | ---            |
| outcome      | rejected       |
| reason       | guard-rejected |
| pull request | #42            |
| base         | 1f3c…          |
| head         | 9ab0…          |

| Path                    | Code | Detail                         |
| ---                     | ---  | ---                            |
| worktree/cli/src/lib.rs | …    | the guard's description of it  |
```

A conforming result lists each package as `name | from | to` instead. Text
taken from the pull request is escaped before it is written to the summary.

To fix a failing check, read the violations, push corrected edits to the
draft branch, and wait for CI to run again. A `stale-base` reason means
`main` moved after the draft was opened; the release job closes that draft
and opens a new one once the new tip qualifies. A `record-missing` reason
means the draft's proposal record was never written; see
[How the draft is kept current](#how-the-draft-is-kept-current).

### The temporary four-package restriction

Only `sniff-detection-cli`, `git-wt-cli`, `evidence-client-cli`, and `ci-planner-cli` are eligible
right now. `release-plz.toml` sets `release = false` for the workspace and `release = true` for
those four packages. This limits how many permanent tags the first release through this path can create,
while the path has never yet succeeded end to end.

While the restriction holds:

- `release_path.py` refuses a `release-plz.toml` that enables any other set of packages;
- the dry run's calculation report lists any other package it would change as unexpected; leave
  those edits out of the release pull request.

Restoring workspace-wide eligibility is a separate, later change, made only after the first
release's tags and GitHub Releases have been verified.

### What if nothing is published?

Open **Actions → Release publication** (or the **Evidence ingestion** run that followed the merge's
**Continuous integration** run) and inspect **Authorize and publish releases**:

- **A notice that the evidence authority is `notes` or `paused`.** Publication runs on the R2 path
  only; nothing is authorized or published until the authority is `r2`.
- **The job did not run.** The `ci` run was for a pull request or another branch, or came from a
  fork. Only post-merge runs on `main`, or a manual dispatch on `main`, reach it.
- **`nothing to release` in the summary.** The release calculation selected no eligible packages.
- **A `release admission` error** such as `changelog-input` or `record-missing`. Main's tip is a
  Release PR that was rejected or could not be verified, so nothing is published from it (see
  the [admission outcomes](#how-publication-is-authorized)).
- **An authorization outcome other than `authorized`**, such as `not-ready` or `main-advanced`. CI
  has not yet proved that head on every environment, or `main` moved on. The next post-merge run
  tries again at the new tip.
- **A configuration error.** See [the table above](#configuration-errors-and-what-they-mean).
- **A failed publication step.** See [Recover a failed publication](#9-recover-a-failed-publication).

### Binary distribution

Publishing a Release also starts the **Distribute binaries** workflow. For a package that
[`docs/deployment.yaml`](deployment.yaml) approves, it builds the tagged commit for macOS and Linux
(and, for `evidence-client-cli` only, Windows) and attaches the archives, a shell installer, and
checksums to the Release this guide created; for any other package it does nothing. It first
checks that the Release was published through an evidence-client authorization; for
`evidence-client-cli-v0.1.0` alone, it checks the bootstrap run's certificate instead. The Release therefore briefly has notes but no binaries. Approval
must already be in the tested base, so merge distribution configuration through an ordinary pull request first.

When the package's `npm` or `uv` channel is on, the same run then publishes the release to npm or
PyPI, but only after the Release assets are complete and installable, and only for a stable
version. Each registry is published and recovered on its own, so a registry failure never changes
the Release. A registry is turned on in `docs/deployment.yaml` like any other channel, and the
[initial registry rollout](distribution.md#the-initial-registry-rollout) fixes the order: `bh`,
then `bf`, then any other package.

[Distributing prebuilt binaries](distribution.md) explains approval, the rollout ledger, npm and
PyPI publication, what to do when a distribution run fails, and how users install the results.

## 4. Edit the changelog

A `CHANGELOG.md` explains what changed for a package's users. Release-plz is configured to
generate entries when it calculates a release, using the commits since the package's previous
release. The files become part of `main` when the release pull request is merged. They are not automatically
written into every developer's checkout after every commit.

Commit messages provide a starting point. For example:

```text
fix(biscuit-hash): handle empty JSON objects
```

The configured template groups that message under **Bug Fixes**. Messages beginning with `feat`
go under **Features**; `docs`, `perf`, and `refactor` have their own sections too. You should
edit the generated text to explain the user-visible change. The Release's GitHub description
comes from the new version's section of the changelog at the accepted commit, so edit the file.
The draft pull request's description only mirrors those sections; editing the description
changes nothing that is published.

For example, a useful release entry would be:

```markdown
## [0.2.0] - 2026-10-26

### Bug Fixes

- Hashing an empty JSON object now succeeds instead of returning an error.
```

### Drafted release notes

When the release job opens a draft, it first tries to replace release-plz's generated list in
each new changelog section with prose an AI model drafts. The draft's description then says, for
each package, which notes it carries:

```text
- `git-wt-cli` `0.1.0` → `0.2.0`: AI-drafted notes, suggested minor bump (changelog)
- `sniff-detection-cli` `0.3.1` → `0.3.2`: release-plz notes (the provider timed out) (changelog)
```

The suggested bump is advice only. The versions are the ones in the manifests: release-plz's, or
yours if you [change them](#5-choose-the-version). Treat drafted notes like generated ones: read
them, and edit the changelog section before merging.

```mermaid
flowchart LR
    C["release-plz edit at H, guarded"] --> N["Notes step: one request per package"]
    N -->|"usable notes"| S["Notes spliced into the new section"]
    N -->|"any failure"| K["release-plz's section kept"]
    S --> G{"Every byte expected and guard passes?"}
    G -->|"yes"| O["Draft opens with drafted notes"]
    G -->|"no"| K
    K --> O2["Draft opens with release-plz notes and says why"]
```

What the notes step sends and accepts:

- **Input.** Only the trusted prompt `prompts/release.md` as committed at H, and, for each
  package, the committed changes and full messages of the commits release-plz counted for it,
  limited to that package's files. Nothing from a working tree, no environment value, and no
  binary content is sent. A package whose changes look like they contain a credential, or exceed
  256 KiB, keeps release-plz's notes without a request.
- **Provider.** Z.ai's `glm-5.3-flash`, one request per package with a 45-second limit and no
  retry. The key, the repository secret `ZAI_API_KEY`, is available only to that one step, which
  holds no other credential.
- **Output.** Markdown prose with optional level-three headings. A reply with a level-one or
  level-two heading, a link definition, raw HTML, or control characters is discarded for that
  package.

A missing key, an error, or an unusable reply never stops the draft: the affected package keeps
release-plz's deterministic notes and the description gives the reason. The other packages keep
theirs. If the spliced notes fail the byte check or the second guard run, every drafted package
falls back to release-plz's notes (`the drafted notes failed validation`).

### Where does each changelog belong?

The default is beside the package's `Cargo.toml`. A package can override that location in the
root `release-plz.toml`. That file currently has ten overrides; it is not a list limiting
changelog generation to ten packages.

| Package | Changelog location | Reason |
|---|---|---|
| `biscuit-hash` | `biscuit-hash/lib/CHANGELOG.md` | Default; the file is currently missing |
| `biscuit-hash-cli` | `biscuit-hash/cli/CHANGELOG.md` | Default; the file is currently missing |
| `sniff` | `sniff/lib/CHANGELOG.md` | Explicitly configured; file exists |
| `git-wt-cli` | `worktree/cli/CHANGELOG.md` | Explicitly configured; file is created by its first release calculation |
| `darkmatter` | `darkmatter/CHANGELOG.md` | Explicitly configured at the area root; file is currently missing |

There is no configured combined changelog for the whole repository. The root `Cargo.lock`
records dependency versions; it is not a substitute for release notes.

### Why are there only ten files today?

The checked-in history shows initial changelog files added with the release setup in January
2026, two Biscuit TUI changelogs added manually in April, and later manual edits to existing
files. That coverage has not expanded to all current packages. Some original paths also moved
or disappeared as the repository changed.

This is incomplete release history, not a deliberate rule that most packages should have no
changelog. Generation must succeed and its changes must be merged before those generated files
appear on `main`. A missing file alone does not identify why a particular package was omitted:
check the release pull request and the calculation's output. Do not assume the automation is
healthy because `changelog_update = true` appears in the configuration.

You can add an entry manually when explaining a change. For a future release, put it under
`## [Unreleased]`; reserve a dated version heading for the release being prepared. Review manual
and generated entries together in the release pull request to avoid duplicate notes.

## 5. Choose the version

**The tool proposes a number; the merged files determine the released version.** You can
edit the release pull request before merging it. Publication reads the versions and final notes at the accepted commit.

To see what the tool proposes, run the [dry run](#8-prove-the-calculation-from-a-branch) on your
branch: its **Release calculation result** lists each version change, and its artifact holds the
edits as `update.diff`. Use the dry run to preview what the next proposal can contain.

Semantic versioning uses `major.minor.patch`, such as `1.4.2`. For a stable `1.x` package, a fix
normally changes the patch number, a compatible feature the minor number, and a breaking change
the major number. For the repository's common `0.x` versions, a breaking change normally moves
to the next minor series, for example `0.1.4` to `0.2.0`.

The tool uses commit messages to suggest updates. With the current defaults, a `feat` message
does not necessarily advance a `0.x` package to the next minor series. Automatic API compatibility
checks are disabled here, so the suggested number does not prove that an update is compatible.

### Example: choose `0.2.0` instead of the calculated `0.1.1`

This example uses the `biscuit-hash` library because it has dependents; while the
[four-package restriction](#the-temporary-four-package-restriction) holds, apply the same steps to
`git-wt-cli` (`worktree/cli/Cargo.toml` and `worktree/cli/CHANGELOG.md`).

Check out the App draft's existing branch and edit the generated release:

1. Set `[package] version = "0.2.0"` in `biscuit-hash/lib/Cargo.toml`.
2. Change the new release heading in `biscuit-hash/lib/CHANGELOG.md` to `0.2.0` and explain any
   breaking changes and how callers should adapt.
3. Review packages that depend on this library. Update their declared version requirements
   where present and review the resulting `Cargo.lock` changes. Merge caller code changes
   through an ordinary pull request first.
4. Push edits to the draft branch and recheck its **Release guard** result before merging.

If you have release-plz installed, its
[`set-version` command](https://release-plz.dev/docs/usage/set-version) edits the package version
and its configured changelog together. Run this from the repository root on that same branch:

```sh
release-plz set-version biscuit-hash@0.2.0
```

This edits local files; it does not publish anything. Still inspect dependency requirements and
`Cargo.lock`. For several intentional version choices, list each package explicitly:

```sh
release-plz set-version biscuit-hash@0.2.0 biscuit-hash-cli@0.1.1
```

These are examples, not required next versions.
The versions, changelog files, and lockfile changes should all be visible in its **Files changed** tab.

If other changes reach main, review the replacement draft after it qualifies.

### What a version change changes on purpose

A version edit is the one change the guard lets you make without new test
evidence, yet some packages compile their version into what they produce.
These effects are intentional, and their tests compare against the package's
current version rather than a fixed number, so the evidence at H still holds
at A:

- **Version display.** `--version` output and help banners show the new
  number.
- **HTTP user agent.** Requests that identify the client include the package
  version, for example `biscuit-location`'s `geo/<version>` user agent.
- **Protocol identification.** Servers and drivers report their version to
  peers, for example the Darkmatter language server's server info, the
  Claudine rendezvous daemon's protocol responses, and the home-automation
  integrations' driver version.
- **Generated-file headers.** Files a generator writes, such as
  `unchained-ai`'s generated model lists, name the generator version.
- **tree-hugger's symbol cache.** The cache fingerprint includes the
  package version, so a version bump makes the cache miss once and rebuild.

## 6. Handle packages that depend on the changed package

There are two different jobs here: building packages together inside this checkout, and making
released packages usable without the checkout. The first works through local paths today; the
second still needs packaging work. Do not assume that a successful local build proves a package
can be released independently.

For example, the `bh` command depends on the `biscuit-hash` library:

```mermaid
flowchart LR
    CLI["biscuit-hash-cli: bh command"] -->|uses| Lib["biscuit-hash library"]
```

Its current dependency is declared in `biscuit-hash/cli/Cargo.toml` as:

```toml
biscuit-hash = { path = "../lib", features = ["xx_hash", "blake3", "argon2id"] }
```

Cargo builds the library from that directory. This declaration contains no version requirement,
so it does not express which separately released library versions the command supports.
If the library's API changes, the command must be adapted and tested with it.

### What release-plz can manage

For packages with versioned internal dependencies, release-plz can update those requirements,
include affected dependent packages in its calculation, and update the root lockfile. You
review that proposed set together. Packages have independent versions; there is no configured
single version number for the entire repository.

For example, a library could need `0.2.0` for a breaking Rust API change while the command needs
only `0.1.1` if its command-line behavior remains compatible. Releasing the library does not mean
every other package must also become `0.2.0`.

### What is still missing here

Many internal dependencies have only `path`, like the example above. Cargo requires a version
alongside that path when packaging such dependencies for a registry. The pinned release-plz no
longer packages the workspace to calculate versions, so the release calculation does not need
those versions; enabling crates.io publication later would.

For a library released at `0.2.0`, the versioned declaration would look like this:

```toml
biscuit-hash = { path = "../lib", version = "0.2.0", features = ["xx_hash", "blake3", "argon2id"] }
```

This is an example of the packaging change needed, **not the declaration currently in place**.
The path keeps local development working; the version describes the allowed released dependency.
See [Cargo's explanation of combining paths and versions](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#multiple-locations).

For an eventual crates.io release, the library must be available there before its command-line
package can use that published version. Some local package names also belong to unrelated projects
on crates.io, and optional dependencies or files outside a package can prevent publication.
Those problems must be resolved before enabling registry publication. The current workflow does
not perform that migration or publish the chain to a registry.

When reviewing a release now, check the changed library, the packages that use it, their version
requirements where present, their tests, and the lockfile together. Keep an incomplete or failing
release pull request in draft rather than treating a proposed version number as proof the chain is
ready.

## 7. Integration archives

The **Build UC Integrations** workflow starts whenever a GitHub Release is published. It builds
something only when the Release's tag is exactly `{package}-v{version}` for one of
`arcam-amp-integration`, `eversolo-integration`, or `sony-receiver-integration`, with a valid
semantic version (prerelease and build suffixes are allowed). Any other Release, including every
release of the two currently eligible packages, selects nothing and no build starts.

For a matching tag, for example `eversolo-integration-v0.3.0`, it checks out the commit that tag
names, cross-compiles that one package for `aarch64-unknown-linux-musl`, and uploads
`eversolo-integration-aarch64.tar.gz` (the binary, plus the package's `driver.json` when it has
one) to that same Release.

## 8. Prove the calculation from a branch

The **Release Dry Run** job runs the same release-plz version as the release job, computes the
next versions, and reports what it would change. It never publishes: it has no App credentials, its
token can only read, and it creates no branch, pull request, tag, or Release. Use it to calculate
the versions for a release pull request, or to check a branch's release configuration before
merging.

Unlike the release job, the dry run uses the workflow file from the branch you choose, so it also
tests edits to the dry-run job itself.

1. Push your branch.
2. Open **Actions → Release-plz → Run workflow**, choose the branch, and click **Run workflow**.
3. Open the run's **Release Dry Run** job. Its summary shows the diagnostics before and after the
   calculation and a **Release calculation result** listing each version change
   (`` `git-wt-cli`: 0.1.0 → 0.1.1 ``) and the files it edited or created. It then commits the
   calculation in the job's own checkout (nothing is pushed), runs the release guard over it, and
   shows the **Draft Release PR description** the release job would open with release-plz's
   notes. The dry run never drafts AI notes. The step fails when the calculation would be refused:
   an ineligible package, a changelog edit without a version bump, or a root-manifest change. When
   no package is selected, it reports that no draft would open.
4. Download the artifact `release-dry-run-{run id}-{attempt}` from the run's page for the details.

| File in the artifact | Contents |
|---|---|
| `before.json`, `after.json` | diagnostics: source commit, branch and upstream, tool and Git versions, effective Git settings, tracked and untracked changes |
| `git-trace.log` | every Git command release-plz ran |
| `update.stdout.log`, `update.stderr.log` | release-plz's own output; read the end of `update.stderr.log` first when the calculation fails |
| `update.diff` | the edits the calculation made to tracked files |
| `untracked.txt` | new files it created, such as a first changelog |
| `calculation.json` | version changes by package, unexpected packages, and edited files; written only when the calculation itself succeeded |
| `draft-content.json` | the guarded draft: each package's versions, changelog path, notes source, and exact section offsets, plus the description; written only when the guard accepts the calculation |

### Why the calculation adds a Git attributes file

To compare versions, release-plz checks out older commits in its own temporary copy of the
repository. `scripts/init.ps1` is older than `.gitattributes`, so a checkout made under the
`*.ps1 text eol=crlf` rule leaves a CRLF copy that, at a commit before the rule existed, no
longer matches the stored file. Git then refuses the next checkout ("Your local changes … would
be overwritten by checkout: scripts/init.ps1").

The dry run therefore runs release-plz through
`scripts/ci/release_path.py`, which gives that one process a temporary attributes file
(`core.attributesFile`, set through `GIT_CONFIG_COUNT`) holding the same `*.ps1` rule. At commits
that have `.gitattributes`, that file wins, so current trees are checked out exactly as before.
Your checkout, `.gitattributes`, and your Git configuration never change, and PowerShell users
see no difference. The file is written outside the checkout and removed afterwards, so the
clean-tree checks still see everything release-plz writes. Publication does not use it: it only
checks out the authorized head, which has `.gitattributes`.

A failed calculation keeps the job red; the diagnostics and the artifact are still produced. The
job also fails when the calculation bumps a package outside the
[eligible set](#the-temporary-four-package-restriction). A summary saying `no package version
changed` means the run succeeded but proves nothing about a release.

### Why the release tool is a patched build

Every release job runs release-plz 0.4.3 built from its upstream source with two patches from this repository. The historical manifest patch lets release-plz find a package that was **renamed** after its
last release.

To work out what changed since a package's last release, release-plz finds the package's newest
`{package}-v{version}` tag, rebuilds the workspace as it was at that tag's commit, and looks the
package up there. Unpatched, it looks only for the package's **current** name. It does this for
every workspace package, including packages that are not eligible for release.

Three packages were renamed on 2026-10-03 (`sniff-cli` to `sniff-detection-cli`, `worktree-cli` to
`git-wt-cli`, and `dmls` to `darkmatter-lsp`), and their `…-v0.1.0` tags point at an earlier commit
where only the old names exist:

```sh
git rev-list -n 1 git-wt-cli-v0.1.0                       # 907cd6e4…
git show 907cd6e4:worktree/cli/Cargo.toml | grep '^name'  # name = "worktree-cli"
```

An unpatched 0.4.3 therefore stops with `cannot find package "git-wt-cli" in workspace …`. A
published tag is never moved, so the tool is patched instead. When the current name is not in the
rebuilt workspace, the patched tool picks the package whose `Cargo.toml` is at the same path
relative to the workspace root (`worktree/cli/Cargo.toml` is `worktree-cli` at the tag and
`git-wt-cli` today). A match on the current name still comes first. If neither the name nor the
path matches, the calculation still fails; the package is never treated as released for the first
time. The `Cargo.lock` comparison finds the package the same way.

`.github/actions/setup-release-plz`, the one setup step both jobs use, makes the build
reproducible:

1. It downloads the source archive of the upstream tag `release-plz-v0.4.3` and refuses it unless
   its SHA-256 matches the one pinned in the action.
2. It applies the historical manifest patch and the draft-report patch with
   `git apply`. With `update --release-draft-report PATH`, the calculation also writes each
   selected package's versions, manifest and changelog paths, previous-release commits, and the
   commits it counted, limited to the package's files. A package being released for the first
   time is bumped past its current, never-released version only in this mode. Publication
   supplies the accepted notes through a local file.
3. It runs the patch's own unit tests, builds with `cargo build --locked` (the exact dependency
   versions upstream committed) on the toolchain in `rust-toolchain.toml`, and checks that the
   binary reports `release-plz 0.4.3`.
4. It saves the binary in the GitHub Actions cache. The cache key contains the version, the archive's
   SHA-256, the hash of both patch files, the toolchain, and the runner's operating system and
   architecture, so any change to an input builds again. Later runs restore the binary instead of
   building it; a binary is saved only after its tests and version check pass.

There is no fallback to a prebuilt or unpatched release-plz. When an upstream release finds renamed
packages on its own, delete the patch file, replace the build steps with a pinned install of that
release, and update the version in the action and its contract tests
(`tools/test-toolkit/tests/ci_workflow_contracts.rs`). Re-read the two behaviors described in
[Why `recovery` depends on the release-plz version](#why-recovery-depends-on-the-release-plz-version)
in the new version first. The patch changes only how a package's last release is found; it does
not touch publication.

## 9. Recover a failed publication

Tags are permanent: once published, a tag is never moved or deleted by the automation. Recovery is
therefore built around one rule. **Run publication again for the same head**, with the same
release request. Every run of the release job, once it has written that request and its plan, runs
`evidence-client release reconcile`, which records and classifies a publication that stopped
part-way at its own authorized head before anything new is authorized; a rerun of the job, or a manual dispatch of **Release publication**, is the
recovery. The evidence client remembers what it authorized for that head, so a rerun
releases exactly what was authorized, even if `main` has moved on. Do not push a new tag or create
the Release by hand with `gh release create`.

### Read the inventory

Publication records the state of every candidate package before it writes anything, and again
after. The job summary shows it as a table, and the file named by `--output` holds the JSON: the
authorization's outcome and reasons, the failures, the exit status, and every candidate. Each
report names the workflow run and the authorized head that every tag must point at.

| State | Meaning | What a rerun does |
|---|---|---|
| `new` | neither the tag nor the Release exists | creates both with release-plz |
| `recovery` | the tag exists at the right commit, its Release does not | creates only the Release with release-plz; the tag is not touched |
| `complete` | the tag is at the right commit and its Release is published | nothing, apart from recording the result with the evidence client |
| `ERROR: …` | a state the automation refuses to repair | stops; see below |

The evidence client's names for the first three states are `new`, `recover`, and `complete`; the
authorization must agree with the inventory for every package.

Packages are released one at a time. If the second package fails, the first stays released, its
result is already recorded, and the inventory shows it `complete`; the rerun skips it and
continues. A rerun of a fully complete publication writes nothing to GitHub. The job's exit status
is the first failing release-plz exit status, so a failure is never reported as some other error.

### States the automation refuses

Before any write, publication stops if any candidate is in one of these states:

- `tag … points at …, not the authorized head …; a published tag is never moved`. A tag of that
  name already exists elsewhere. That version cannot be released from this head; release a new
  version.
- `a Release exists for … but its tag does not`, or `an unexpected draft Release exists for …`.
  Something outside the automation created the Release. Find out how before changing it; once the
  stray Release is resolved, run publication again.
- `tag …: names …, but the release was authorized after …`, or `… is not an ancestor of …`. A
  previous release tag moved after the client checked it. Find out why before releasing again.
- Any GitHub API answer other than success or "not found" (for example a `403` or a timeout). It is
  never read as "absent". Run again once GitHub is reachable.

Publication reads these states with the App's token, which, unlike the workflow's read-only
token, can see draft Releases, so a draft Release is caught before any write.

### Why `recovery` depends on the release-plz version

Release-plz has no "create only the missing Release" command, so `recovery` relies on two
behaviors of the pinned version, 0.4.3, read from its source (the repository's patch does not
change either):

- It skips a package as already released when the package's tag exists **locally** (it runs
  `git tag -l`), before it looks at Releases. Publication therefore deletes that tag inside its
  own throwaway clone, never on GitHub.
- It turns tag creation and Release creation on and off separately. The generated configuration
  sets `git_tag_enable = false`, so release-plz creates the Release against the existing tag.

A contract test fails if the pin changes. Changing the version means rereading those two
behaviors in the new version's source before updating the test.

## Where to look next

The files below answer different questions; you do not need to understand all of them to review
a release pull request:

- [`release-plz.toml`](../release-plz.toml) controls package eligibility, changelog locations, and
  whether the tool creates tags or publishes to a registry.
- [`release-publication.yml`](../.github/workflows/release-publication.yml) is the one release job;
  [`evidence-ingest.yml`](../.github/workflows/evidence-ingest.yml) calls it after a `main` run;
  [`release-plz.yml`](../.github/workflows/release-plz.yml) holds the dry run;
  [`release_path.py`](../scripts/ci/release_path.py) makes the decisions those jobs act on, and
  `evidence-client release comparison` verifies a Release PR's provenance for them and for CI's
  [Release guard check](#the-release-guard-check).
- [`build-integrations.yml`](../.github/workflows/build-integrations.yml) builds the integration
  archives.
- [Distributing prebuilt binaries](distribution.md) covers the **Distribute binaries** workflow that
  attaches CLI binaries to a published Release.
- [CI/CD](topics/ci-cd.md) explains how the automated checks run before publication.
- [release-plz in CI](cicd/release-plz-ci.md) explains the tool in more detail. Its general examples
  include publishing capabilities that this repository has not enabled.
- The tool's [guide to editing a release pull request](https://release-plz.dev/docs/faq#can-i-edit-the-release-pr-before-merging-it)
  describes manual version and changelog changes.

## From the release base to the approved commit

```mermaid
flowchart LR
    H[H holds the tested release base] --> Proposal[Bot opens Release PR with the exact package set]
    Proposal --> Compare[Review and compare the candidate with H]
    Compare --> A[A is the accepted merge commit]
    A --> Auth[Protected job authorizes this release once]
    Auth --> Publish[Publish or resume the same release]
```

A stale proposal cannot authorize new content. The protected release path
checks the accepted head and uses the evidence pinned for the proposal.
See [release readiness](../evidence-client/docs/release.md).
