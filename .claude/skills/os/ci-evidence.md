# Per-OS Evidence and Execution Constraints

Part of the `os` skill; [SKILL.md](SKILL.md) is the index.

Load before pushing work whose OS coverage you want to reuse or restrict. The
reuse rule and execution-ban store are in the repo root `CLAUDE.md` ("Evidence
Reuse and Execution Constraints"); the full contract (receipts, push modes,
what the hook reviews, `scope-only`, `--no-verify`) is the `rust-devops`
skill's [ci-cd.md](../rust-devops/ci-cd.md). Read it before choosing a push
mode. This page covers only what differs per OS.

## Evidence counts for the environment it ran in

Which reader decides depends on the evidence authority
(`python3 scripts/ci/evidence_client.py authority`) and the activation
(`python3 scripts/ci/evidence_client.py activation`: `legacy`, `refused`, or
`active`). As of 2026-11-21 `main` has no authority file (so the authority
is `paused`) and no client pin, so the activation is `legacy` and nothing is
reused.

- **Under `notes`** the hook names its environment with `sniff os --json`
  (macOS, Linux, native Windows, or WSL2) and publishes per-`{package, gate}`
  observations under `refs/notes/ci-local/<environment>`. CI reads **every**
  environment's ref from the merge base to the outgoing head and combines
  them per cell. Observations accumulate; none overwrites another. So:
  - a macOS receipt from this push and an earlier `just cross-check --os wsl`
    receipt suppress their own cells together;
  - a WSL2 receipt for one package does not hide an earlier one for another;
  - a macOS receipt alone **never** suppresses WSL2 or Windows.
- **Once the activation is `active`** (authority `r2` and a pin on `main`
  advertising resolved-plan 15 and the attempt-proof generations), a pass
  counts for the environment its attempt proof shows it ran in, whichever
  host produced it: a developer machine, a rig, or a hosted runner. The
  verifier compares the proof's Sniff platform, execution mode, build
  settings, and coverage with the plan's contract for the cell's environment,
  never the producer's kind or name
  ([execution qualification](../../../evidence-client/docs/qualification.md#execution-qualification)).
  - `ubuntu-latest`, `macos-latest`, and `windows-latest` admit a native run
    or a verified archive of the planned build. A native Windows pass from a
    developer's own Windows machine or from `cross-check --mode native`
    satisfies `windows-latest`.
  - `wsl2-ubuntu` is archive-only: only a verified archive of the
    `ubuntu-latest` build, relocated into the guest, satisfies it. A native
    run on a WSL2 host (the hook there, `cross-check --os wsl --mode native`)
    never satisfies it: its capture is smoke, and the verifier refuses such a
    proof with `execution-mode`. It is never Linux or Windows proof either.
  - The verifier recognizes WSL2 only by the plan environment's `wsl2-` name
    prefix (`evidence-client/lib/src/qualification/plan/environment.rs`) and
    reads every other execution fact from the plan's environment records. A
    new WSL environment must keep that prefix.
  - The proof's compiler, flags, Cargo configuration, linker, and runner
    tools are what the producing host observed (`recording::observe`), and
    the compiler must be the plan's `rust_toolchain`. On an unconfigured
    host the linker is `link.exe` for MSVC and `cc` elsewhere, the spelling
    of the environment records. A host whose environment or Cargo home
    changes the build (`CARGO_TARGET_<TRIPLE>_LINKER`, `CARGO_PROFILE_*`, a
    `[target]` table in `~/.cargo/config.toml` or `%USERPROFILE%\.cargo`)
    withholds the settings, so that host's runs are never reusable; a
    `build.rustc-wrapper` such as `kache` does not. See
    [observing the execution](../../../evidence-client/docs/recording.md#observing-the-execution).
- A cell from an older head counts only while its gate-input identity (the
  tested package's build closure plus that gate's global inputs) is unchanged
  across the two trees.
- Two disagreeing results for one cell that cannot be ordered (no retry link,
  not a later attempt of the same hosted run, neither commit descends from
  the other) make the cell execute. A hosted rerun attempt's result outranks
  the earlier attempt's of the same run and commit.
- The first cross-environment exception is a narrowed test-input cell: an
  exact-tree run carrying the same filter satisfies it from any host, though
  the attempt must still meet the contract of the environment it ran on.
- The second exception is a lint: on a pull request a macOS or native-Windows
  lint satisfies Linux's for a package `just lint-portability` lists as
  eligible (10 and 9 of 86 on 2026-12-26; `biscuit-file`'s
  `cfg!(target_os = "macos")` alone refuses 25). WSL2 never supplies one. The
  record keeps its own environment, and the merge's push still lints on Linux,
  for a refused package as well.
- The hook records no browser proof, so browser cells always come from CI.
  Its `lint` and `check` commands and the cell's companion suites are
  recorded with the capture; a bound capture's private worktree has no
  `node_modules`, so `companion_suites.py --install-node` runs `pnpm install
  --frozen-lockfile` there once before a Node suite. Without pnpm, or with a
  failed install, the Node suites are recorded as failures and the cell
  stays unproved; the push is not blocked.

## Rig legs (`just cross-check`)

- **Mode.** Every leg runs the nextest archive by default. `--mode native`
  runs `just _expected_manifest` and `just _test` in the standing clone
  (PowerShell on native Windows) after `git clean -fdxq -e /target`, so no
  ignored leftover of an earlier run is an input; on WSL2 it is always smoke.
  `just ci-seed` under `r2` runs Windows legs native and WSL2 legs archive.
- **Capture.** Each captured leg builds the tested revision's own
  `evidence-client` on the host (one extra build per leg) and runs `capture
  begin` there twice, before and after the tests. The developer's host judges
  both sessions and finishes the capture, because the native Windows rig has
  no usable Python and the reports are judged locally. Both remote preludes
  (Unix and PowerShell) set `PYTHONDONTWRITEBYTECODE=1` for the whole run: a
  test that runs `scripts/ci/*.py` otherwise leaves `scripts/ci/__pycache__/`
  in the checkout, and the after capture reports `dirty-checkout` although
  every test passed (`test-toolkit` on the Linux rig, 2026-11-21).
- **Companions.** A Unix leg whose plan cell names companion suites runs
  them after the tier, in the checkout the tests read, through
  `companion_suites.py --install-node` (one `pnpm install --frozen-lockfile`
  first when a suite needs Node), and stages `companions/<package>-L1.json`
  with the reports; every capture declares the workspace's `node_modules`
  directories as outputs. Only the Linux leg has any today (the registry
  attaches suites to `ubuntu-latest`). The rig needs `python3`, and `node`
  and `pnpm` for a Node suite; without them the suite is recorded as a
  failure and the cell is recorded but not reusable. The native Windows leg
  runs none.
- **Publication** under `paused`/`r2` (`publish-receipt --kind rig`) needs
  all of: the captured tree is the outgoing head's, the head has a scope
  (`main` when `origin/main` reaches it, else the current branch the script
  passes as `--branch`; a detached unmerged head or a local `main` ahead of
  `origin/main` has none), the plan has the cell, the filter is none or the planner's
  `BISCUIT_TEST_NARROW`, features are the plan's, the leg is not native WSL2,
  the checkout was clean and unchanged, and an archive leg's archive
  verified. Otherwise it prints `cross-check: publishing no <environment>
  observation - <reason>`. Typical reasons:
  - `the remote tested tree … is not this head's tree`: the leg shipped an
    uncommitted throwaway tree, which is most rig runs;
  - `… has no verified scope …`: a detached checkout of an unmerged head;
    switch to its branch first. An unmerged branch leg is branch evidence
    its pull request reads, never `main`'s until it lands;
  - `ubuntu-latest is not a rig environment for a version-1 record`: with
    legacy writes only `wsl2-ubuntu` and `windows-latest` legs can be filed;
    the activation's `attempt-proof` writes lift that.
- Under `paused` a qualifying leg is kept as a local pending bundle (exit 4)
  and nothing is uploaded; under `notes` the legacy publisher files
  archive-mode `wsl2-ubuntu` and `windows-latest` legs only. The full rule
  list is [build-hosts.md](build-hosts.md#publication).
- A passing rig retry names the failure it retries (`retry_of`); a rerun
  without that link conflicts with the failure and the cell still executes.
  Under `r2` the leg carries the recorded predecessor into its own
  collection, so only a rig or hook predecessor whose reports are stored can
  be retried this way; a hosted failure is retried by re-running its job.
- `just ci-seed` proves post-merge CI's Windows and WSL2 cells ahead of it.

## Where the reports live

- A hook or rig observation's JUnit reports stay on the host that produced
  them, under `$BISCUIT_CI_EVIDENCE_DIR/<head sha>/<environment>/` (default
  root `~/.rusty-biscuit/ci-evidence`). Investigating a reused cell means
  asking that host.
- On that host, `just ci-evidence` maps the SHA directories to branches,
  subjects, results, and durations (`--json` adds paths). Never rename those
  directories: published receipts name them.
- A post-merge `hosted` observation's report is the producer run's
  `junit-<package>-<gate>-<environment>` artifact. Its pass counts only while
  that artifact is retrievable and matches; once it expires, the cell runs
  again. A pass in one environment survives a later unrelated failure, so a
  retry runs only what is unproven (`scripts/ci/hosted_observations.py`).

## Execution bans

- A request not to rerun passed tests is not a ban. Only an explicit
  instruction (for example, an environment down for maintenance) is; never
  infer a blanket WSL2 or Windows prohibition.
- Bans live in `<home>/.rusty-biscuit/ci-constraints/<repository>/`;
  `BISCUIT_CI_CONSTRAINTS_DIR` overrides that location.
- The store's `<home>` is Python's `Path.home()`, which is `USERPROFILE` on
  native Windows. A test that relocates it sets both `HOME` and `USERPROFILE`.
- If `just ci-local --plan` still schedules a banned cell, explain the gap
  before pushing; automatic jobs are not exempt.

## Post-merge anchors

Post-merge CI anchors each environment separately, to the newest scoped
post-merge attempt (a push or re-check) whose certification proved *that*
environment. `evidence-ingest.yml` certifies each environment on its own and
never from `ci-gate`, so a Windows failure does not hold back WSL2 or the
reverse; a failed shared Linux archive build blocks WSL2, which consumes it.
A cancelled attempt and the notes path advance nothing.

- History from when the former nightly ran WSL2 alone is never native Windows proof;
  without a qualifying anchor, Windows runs the full gated workspace.
- A legacy (pre-certification) anchor inherits no cell; a certified one
  inherits a cell only under an unchanged coverage contract, so a new backend
  or test feature in an existing gate is selected again.
- A failing `just cross-check <pkg> --os windows|wsl` published after a green
  post-merge run reopens that one cell (`reopened_cells`) until a linked passing retry.
- To answer "why did post-merge CI run everything", read the scope job's
  `coverage anchors` summary row: it gives a reason code per environment.
