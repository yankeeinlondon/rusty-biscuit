# Evidence ingestion and post-merge execution

This page explains what happens to a CI run's test results after the run finishes, how a merge
to `main` is proved on every operating system, and how releases are published from that proof. It
assumes you know Git and have read [CI/CD](../topics/ci-cd.md); it explains the GitHub Actions
features it relies on as it goes.

The evidence these workflows read and write is described in
[the evidence client's overview](../../evidence-client/docs/overview.md). The switch between the
old and new evidence stores is described in
[the cutover guide](../../evidence-client/docs/cutover.md).

## What you can do with this page

- Find out why a merge's Windows or WSL2 cells ran, or did not.
- Tell whether a run's results were recorded, and recover them if they were not.
- Understand which jobs hold which credentials, and why a pull request can never reach the
  writer credential.
- Know where a release is published from and how to retry it.

## The evidence authority

One setting decides which evidence store CI trusts. Read it with:

```sh
python3 scripts/ci/evidence_client.py authority
```

It prints one of three words. When nothing is configured it prints `notes` without needing the
`evidence-client` binary.

| Authority | What CI reuses and plans from | What CI publishes |
|---|---|---|
| `notes` | Git notes (`refs/notes/ci-local/*`), the original path, unchanged | coverage certifications and observations, from `ci.yml` |
| `paused` | nothing; a nightly plans its environments in full | nothing; every run's artifacts are kept so they can be ingested later |
| `r2` | the evidence bucket, through `evidence-client` | ingestion, anchor certification, promotion, and releases |

Every workflow below reads the authority first with the bucket's **read-only** credential and
runs its `evidence-client` steps only under `r2`. An unreadable or unknown answer is treated as
`paused`.

## The flow of one merge

```mermaid
sequenceDiagram
    participant PR as Pull request run
    participant Ingest as evidence-ingest.yml
    participant Push as Post-merge run (push)
    participant Release as release-publication.yml
    PR->>PR: Linux + macOS cells, artifacts uploaded
    PR-->>Ingest: completed
    Ingest->>Ingest: ingest the pull request's evidence
    Note over Push: merge to main
    Push->>Push: validation admits main's tip
    Push->>Push: promote: copy merged pull requests' evidence into main
    Push->>Push: scope: read anchors, plan, verify
    Push->>Push: run what is missing (often Windows + WSL2 only)
    Push-->>Ingest: completed
    Ingest->>Ingest: ingest into main, then certify coverage anchors
    Ingest->>Release: call the one release job
```

### 1. Producers upload on every event

Each test job (`_package-ci.yml` `test`, `_wsl-ci.yml` `wsl`) records its finished cell as an
`observation-<package>-<gate>-<environment>` artifact on every event, pull requests included. The
step runs unless the job was cancelled (`!cancelled()`), uses `continue-on-error` so it can never
change the cell's result, and holds no credential: an artifact is plain data until a protected
reader checks it.

### 2. Ingestion runs after every run

`evidence-ingest.yml` starts through a `workflow_run` trigger: GitHub starts it when a
**Continuous integration** run completes, whatever the result. Its jobs:

```
authority -> ingest -> certify   (post-merge and nightly runs on main)
                    -> release   (post-merge and nightly runs on main)
```

- **`authority`** skips a run whose head repository is not this repository (a fork). A fork's
  artifacts stay in its run; its cells are run again by the post-merge run after the merge.
- **`ingest`** checks out the default branch with its full history, fetches the pull request's
  head (for a pull-request run) and `main`'s current tip into it as Git objects only (never
  checked out or run), then runs `evidence-client hosted ingest --run-id ID --attempt N --repo .`.
  The client reads the run's facts from GitHub (run, attempt, repository, pull request or
  `main`'s tip, head, plan, report digests) rather than from the event, and validates every
  artifact. Where it writes depends on the run:

  | Run | Written to | Extra condition |
  | --- | --- | --- |
  | same-repository `pull_request` | `prs/<n>/` | exactly one matching pull request |
  | `push`, `schedule`, or `workflow_dispatch` of `main` | `main/` | the run's head is `main`'s tip or one of its ancestors, verified in the checkout's objects |
  | anything else (a fork's run, a push to another branch) | nothing | refused with exit 1 |

  A failed run is ingested too: a failure is evidence. A refused run is reported as a notice
  rather than a failure. The `main/` write is what lets the Windows and WSL2 cells, which only
  post-merge and nightly runs execute and which no pull request proved, count on `main`.
- **`certify`** downloads the run's `ci-resolved-plan` artifact, reads the run's `ci-gate`
  conclusion from GitHub, and runs `evidence-client anchors certify`, which identifies the run
  from `GITHUB_RUN_ID`, `GITHUB_RUN_ATTEMPT`, and `GITHUB_EVENT_NAME`; the step rebinds those to
  the completed CI run, since Actions sets them to the ingestion run itself. Each environment's
  **coverage anchor** (the newest run that proved it) advances only where every planned cell has
  qualifying evidence on `main`. A missing gate result counts as a failure and certifies nothing.
- **`release`** calls `release-publication.yml` whatever certification concluded, because the
  release job reads the evidence itself and must be able to finish an interrupted publication.

For example, if run 812 for a merge to `main` passes every Linux and macOS cell but one Windows
cell fails, `ingest` verifies that the run's head is in `main`'s history and records all of them
under `main/`, including the failure. `certify` then advances the Linux and macOS anchors only
if the run's gate passed, and the next run plans the Windows cell again. Had run 812 been a push
to a branch other than `main`, or a fork's run, `ingest` would have written nothing of it.

### 3. The post-merge run proves all four environments

A push to `main` schedules every environment (`events` in `.github/ci/environments.json`). Under
`r2`, `ci.yml` does this in order:

1. **`validation`** admits the head. For a push or the nightly it reads `main`'s tip at the moment
   the run starts, not the commit that was pushed.
2. **`promote`** runs `evidence-client promote`, which copies the verified evidence of every pull
   request merged since the last promotion into `main` at that head. On the nightly it first runs
   `evidence-client hosted ingest --recent 20` to recover, among the newest 20 completed runs,
   the pull-request runs and `main` push, schedule, and dispatch runs whose ingestion never
   happened, after fetching every pull request head as Git objects only.
3. **`scope`** runs `evidence-client anchors read --event push` (or `schedule`), plans from those
   per-environment anchors, and runs `evidence-client verify` over the plan, so a cell the pull
   request already proved is reused and only the rest executes.
4. The area jobs execute what remains, usually the Windows and WSL2 cells.

Under `notes` the push instead drops the environments its pull request proved
(`--proven-event pull_request`), and under `paused` nothing is reused.

### 4. The post-merge queue

A **concurrency group** is a name GitHub uses to run one workflow run at a time. Pushes to `main`
and the nightly share the group `ci-post-merge` with cancellation off, so a running post-merge
run is never cancelled by the next merge. GitHub keeps at most one run waiting per group; when
another arrives, the waiting run is replaced. Nothing is lost: the newer run tests `main`'s tip,
which contains the replaced merge, and plans from the anchors, which still lie before it.

Pull requests keep their own group per branch and still cancel superseded runs.

### 5. The nightly is recovery

The 08:00 UTC schedule plans Windows and WSL2 from their anchors. A head that every post-merge run
already proved plans nothing. It catches what a post-merge run lost: a lost trigger, an
interrupted run, or an ingestion that failed.

## The one release job

`release-publication.yml` is the only workflow that creates tags or Releases. It runs on the
default branch only, under `r2` only, in the group `r2-release-publication` with cancellation off,
so a second request waits for an active publication. Its steps:

1. `evidence-client release reconcile` finishes any publication that stopped part-way.
2. `release_path.py request` lists the untagged eligible versions at `main`'s tip.
3. The planner resolves their release plan on all four environments
   (`affected_scope.py --release-packages-file`).
4. `release_path.py publish --evidence-client …` publishes only what
   `evidence-client release authorize` authorizes for that head.

To retry a release, re-run the job, or open **Actions → Release publication → Run workflow** on
`main`. [Releasing a version](../releases.md) is the operational guide.

## Evidence maintenance

`evidence-maintenance.yml` runs daily at 11:15 UTC and by dispatch, on the default branch only and
never on a pull request event. Under `r2` it runs `evidence-client retention certify
--pull-request N` for each pull request closed in the last seven days, then `evidence-client
retention sweep`. The rules are in [the retention guide](../../evidence-client/docs/retention.md).

## Credentials

| Credential | Where it is stored | Who holds it |
|---|---|---|
| `EVIDENCE_R2_READ_*` (read-only) | repository secrets | the authority steps, `scope`'s verification, and `distribute-binaries.yml`'s `preflight` and `upload` |
| `EVIDENCE_R2_ENDPOINT`, `_BUCKET`, `_ACCESS_KEY_ID`, `_SECRET_ACCESS_KEY` (writer) | the `evidence-operator` environment | `ci.yml` `promote`, `evidence-ingest.yml` `ingest` and `certify`, `release-publication.yml` `publish`, `evidence-maintenance.yml` `retention` |

A GitHub **environment** is a named set of secrets with its own rules. The `evidence-operator`
environment's deployment branch policy admits the default branch only, so a job running for a
pull request branch cannot obtain the writer credential even if the pull request edits a workflow.
Every writer job also checks out default-branch code without persisting Git credentials, and
`evidence-ingest.yml` uses no action a pull request could supply.

None of these jobs is part of `ci-gate`. A failure in ingestion, promotion, certification, or
publication fails its own run and never blocks a merge.

## Setup still required

These pieces must exist before the authority is set to `r2`:

- the pin file `.github/ci/evidence-client-pin.json`, which the composite action
  `.github/actions/setup-evidence-client` reads to install the pinned `evidence-client` binary on
  `PATH`. The action exists; the pin is generated from the client's first published release (see
  [installing the client in CI](../../evidence-client/docs/installation.md)), so until that
  release exists every step that uses the action fails visibly;
- the `evidence-operator` environment, with its branch policy and the four writer secrets, and the
  four `EVIDENCE_R2_READ_*` repository secrets, issued as
  [the operations guide](../../evidence-client/docs/operations.md) describes.

Until then the authority is `notes`, every `evidence-client` step is skipped, and CI behaves as
the Git-note path always has.
