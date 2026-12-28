# CI/CD in Rusty Biscuit

## Overview

Rusty Biscuit's CI/CD runs on **GitHub Actions** and is layered to match the [testing tier
taxonomy](../testing-strategy.md): fast feedback first, then full coverage, then
nightly/advisory work. [release-plz](https://release-plz.dev) calculates versions and changelogs and
creates version tags and GitHub releases. **Automated crates.io publishing is disabled. Prebuilt CLI binaries are
built and attached to a package's Release only once that package is approved, and no package is
approved yet.** See [Release Strategy](#release-strategy) for the release process and
[Binary distribution](../distribution.md) for the distribution workflow.

Package-area gates use the same `just` recipes developers run locally. Scope selection is handled
by the Rust planner `ci-planner` ([how it works](../../ci-planner/docs/overview.md)), which emits
**one canonical resolved plan**: the selected
package areas with a reason each, the packages contributing to each area, and one
`{package, environment, gate}` **cell** per unit of work carrying its execution, origin, state,
evidence, and governance. A changed source file selects its owning package; an unchanged reverse
dependency is reported by name and selected nowhere.

**Area groups; package identifies.** Every stored name — artifact, JUnit manifest record, baseline
entry, receipt cell — is keyed on `{package, environment, tier}`. Area is *derived* from each
member's manifest directory with the same rule as `sniff repo package-area` (no committed mapping
file; a drift contract compares the two wherever sniff is installed), and the only stored name
carrying it is the per-area result slice `ci-results-<slug>`. Nested areas such as
`claudine/rendezvous` are their own areas, never folded into a parent.

## Pipeline Layers

The pipeline has four conceptual layers. Each layer answers a different question.

| Layer                     | Question it answers                                               | Blocking?                      |
|---------------------------|-------------------------------------------------------------------|--------------------------------|
| **Local pre-push hook**   | Do source-changed packages pass L1/L2 on this host?                | Strict when the push starts CI |
| **Dependency-scoped CI**  | Do changed packages compile and test on the remaining runners?    | Yes                            |
| **Specialized contracts** | Does a package need runtime evidence beyond its ordinary cells?   | Through the owning package     |
| **Nightly / advisory**    | Did anything drift since yesterday?                               | No                             |

### Layer 1 — Local pre-push hook

For a push that updates a branch, `.githooks/pre-push` (a launcher for the Rust `ci-push` program;
see [How the hook runs](#how-the-hook-runs)) runs `just pre-push` before `git push`
completes. A tag-only or deletion-only push exits without running gates. `just pre-push` is
`just ci-local --l2`: lint, compile checks, and L1 plus every hostable non-focusing L2 suite for source-changed
packages. On a clean checkout the gates run FROM the reviewed plan described next (`just ci-local
--plan-in`, handed over as `BISCUIT_CI_PLAN_IN`): the planner never selects twice, and only this system's
lint, `check`, L1, and L2 cells run. A cell that qualifying prior passing evidence already covers is
skipped, and one whose newest prior evidence is a failure is rerun. A checkout that is dirty when the push
starts or just before the gates (or whose HEAD or status cannot then be read), or an
`RUSTY_BISCUIT_PRE_PUSH_AREAS` override, replans from the working tree for wider feedback and
publishes no validation outcomes. The commit's list of tests, described below, is stored either way.
A docs-only push gates nothing unless a test reads a changed document, in which
case it runs that test alone ([test inputs](../cicd/test-inputs.md)). A push that changes only a
registered maintenance script (for example `scripts/sweep.sh`) runs that script's Bash checks and no
Clippy, Cargo, or nextest ([maintenance checks](#maintenance-checks-from-a-changed-script-to-proof)): the hook runs the checks planned for this host's environment, lists the
ones planned for other environments as outstanding, and fails when a check fails or leaves no
result. CI's own Python suites run only where a planned cell attaches them. Before any gate, the hook reviews every branch update
the push carries, in order — each revision's COMMITTED tree (its own planner, manifests, and
policy, in a temporary worktree unless the checkout, re-read just before the tree is chosen, is
clean at that revision; a file kept out of `git status` with `git update-index --assume-unchanged`
or `--skip-worktree` makes it unclean too), never the working tree — applies
published evidence to it, prints it, and refuses on a recorded execution constraint scoped to that
update's remote branch (either name when the refspec renames) and remote only when a cell in the
prohibited environment would still execute; reused or absent cells satisfy it.
`just test-evidence` is the working-tree preview of that review; the two differ exactly when
the checkout is dirty.

After a successful review and before any gate, the hook stores each pushed commit's
[list of tests](#one-list-of-tests-per-commit), under the `r2` evidence authority only. The base is the one the CI event will compare with: the remote's
current `main` for a push to `main` (`github.event.before`); otherwise — `ci.yml` fires
`pull_request` for every target branch — the current remote tip of each open pull request's target
branch (listed with `gh pr list` on a GitHub remote; a missing, unauthenticated, or failing `gh`
blocks the push and names the command), each planned and checked in turn, or a provisional plan
against the remote's `main` when no pull request is open. A target branch the same push also
updates is reviewed in both states its run can see — the current tip and the incoming revision —
and a target the push deletes leaves the pull request no base, so that update is blocked. A pull
request opened from the web UI is
a trigger no hook reviews, which is why the provisional plan is constrained too.

The hook uses `sniff` to identify macOS, Linux, native Windows, or WSL2 and publishes a
**validation receipt** — schema version 2, carrying the
reviewed base (the first reviewed context's: a pull request's target tip, never a merge base
with `origin/main`), head, tree, and the reviewed plan's identity plus one record per
`{package, gate}` cell that this run executed with its
outcome, exit code, completion, test counts, duration, gate-input identity, backend proof, and
bounded failure detail. Those records come from the JUnit report each canonical tier recipe
already stages, so a receipt reports what the run *measured* rather than what it claimed. The
reports themselves are retained on the producing host under
`$BISCUIT_CI_EVIDENCE_DIR/<head sha>/<environment>/` (root default `~/.rusty-biscuit/ci-evidence`)
before the receipt is written; `host.report_dir` names that directory, and a copy that fails
publishes no receipt. The directories are named by commit SHA because the receipt, a git note on
that commit, points at its own; `just ci-evidence` (`evidence-client inspect`) lists them readably,
newest first, with each commit's branch, environments, cell count, result, total cell time and
subject. It reads only this host's directory, so it needs no bucket configuration, and it lists runs
that were never published and commits Git no longer has. It takes `--limit N`, `--json`, and
`--repo PATH`.

The receipt is not stored as-is. `scripts/ci/observation_notes.py` turns each of its cells into an
immutable **observation** (cited by report digest) and unions them into the **observation
collection** (schema version 3, or 4 when it also carries the lints the hook ran) on `refs/notes/ci-local/<environment>`, so the next package, a
retry, or another host at the same head adds to the note instead of replacing it. The union is
written locally first, then the remote ref is fetched, merged, and pushed without force, retrying a
lost race up to five times; a failure leaves the proof on the local ref and the covered cells
scheduled for CI. A retry of a cell links to the observation it replaces (`retry_of`), and the
verifier orders results only by that link and by commit ancestry, never by time: a later failure
beats an earlier pass, a later pass beats an earlier failure, and results nothing orders that
disagree make the cell execute. This is the hook's `notes` path; [The evidence
authority](#the-evidence-authority) describes the other two.

The link is set by whoever ran the retry, from what it knew when the retry started, never from the
order observations reach the note:

- a `cross-check.sh` rig leg asks `retry-predecessor` before it runs and names the cell's one
  unsuperseded observation, if there is exactly one (`observation_notes.py` under the `notes`
  authority, `evidence-client` under `r2`; under `paused` it names none). Under `r2` it names one
  only when its publication can carry the predecessor and its reports into the new collection,
  where the link must resolve, and names none for a filtered leg; otherwise the leg is recorded
  unlinked and clears nothing;
- a hosted re-run attempt names the earlier attempt of the same workflow run and cell;
- a hook receipt names nothing.

So a pass that ran first but was published after a newer failure is stored unlinked, the two
disagree, and the cell executes. The field contract is in
[`.github/ci/schemas/README.md`](../../.github/ci/schemas/README.md#observation-collection).

A **complete** run is evidence whether it passed or failed; `strict` and `warn` both publish one.
A gate that staged no report is recorded `partial` and refused for reuse, so a compile failure
cannot pass for a tested cell. An L2 cell is `partial` unless a backend it required actually drove
a test — an absent backend makes the suite *skip*, and nextest prints PASS in about 0.02 s.
`lint` stages no test report, so the hook records it separately; a passing one can satisfy the lint
cell of the same system ([a lint you already ran](../cicd/evidence.md#a-lint-you-already-ran)). A `check` cell can reuse the package's
verified, unfiltered L1 on the same environment; it links that evidence without claiming test
counts as a check measurement. A scheduled check that compiles unchanged dependents never reuses an
L1. Under a version-15 plan its own earlier pass closes it while its files and the dependents' files are
unchanged; under any other plan it always executes. The planner refuses any plan whose cell names an
environment the event did not schedule. For example, a change to a library with an unchanged direct
consumer gets a dependents check on Linux and macOS on the pull request, and the push that merges it
plans that check on every system it schedules, where it executes: a post-merge request is never excused by its pull
request's run.

CI reads **every** note on every environment's notes ref from the merge base (included) to the
outgoing head, so a macOS receipt from this push and a prior `cross-check` WSL receipt combine in
one answer, and results on one environment covering different packages combine across commits and
across observations of one commit; each cell is resolved among the observations that qualify for it,
newest by retry link and commit ancestry. A receipt from an
**older head** is accepted per cell when that cell's *gate-input identity* is unchanged — the
`git ls-tree` entries of the tested package's build closure (dev-dependencies and the lockfile
included) plus that gate's global inputs, plus the Just recipes the gate's CI entry recipes
reach, compared by recipe rather than by file — and the comparison is recomputed over both
trees rather than read out of the receipt. `schema_version: 1` notes are exact-tree, pass-only,
whole-environment, never upgraded in place, and render their measurements as
`not recorded (v1 receipt)`.

An accepted cell has its *execution* omitted and stays a *cell* with local origin, so the rollup
expects a local-origin result for it instead of reporting `MISSING`. Suppressing the matrix entry
while leaving the policy expecting a CI result was the PR #76 seven-cell regression.

The hook is controlled by `RUSTY_BISCUIT_PRE_PUSH`:

- `auto` — `strict` when the push itself starts a CI run (an update of `main`, or of a branch with an open pull request), otherwise `scope-only` (the default)
- `scope-only` — resolve and print the plan, store the commit's list of tests, run no gate, publish no outcomes, exclude no CI cells
- `off` — deprecated alias of `scope-only`
- `warn` — test failures do not block the push; scope-review and execution-constraint errors, and a list or result that cannot be stored, still do
- `strict` — run and block the push on failure

A push that starts no run only moves a branch, for example to another host, so `auto` spends no
local test time on it. The push that opens a pull request is the exception: the pull request does
not exist when the hook runs, yet its CI reuses whatever that push publishes. `just pr` covers it by
pushing in `strict` mode and then opening the pull request:

```sh
just pr                       # push with the gates on, then open the pull request
git push                      # no open pull request: scope only, no gates
RUSTY_BISCUIT_PRE_PUSH=strict git push   # gates on regardless
```

`just test-evidence --verbose` prints the plan's change inventory before the cell list, from the same field
`ci-reporting` renders, so the terminal and the GitHub report cannot disagree about what changed.
When the plan schedules no cell, `just test-evidence` says that no package needs testing, and `--verbose`
also names the changed documents. That is an **affirmative scheduling decision**, not a warning, a failure, an accepted
gap, or a fabricated passing result.

`scripts/cross-check.sh` records a `rig` observation for a leg's cell, the moment that leg finishes,
under the leg's own environment. Each leg runs in one of two modes, chosen with `--mode` for every
selected leg:

| Mode | What runs on the host | Can prove the cell |
| --- | --- | --- |
| `archive` (the default) | CI's sequence: produce the planned nextest archive, verify it, and run it from a second checkout | yes, on every environment |
| `native` | the repository's native recipes in the standing clone (PowerShell on native Windows) | yes, except on `wsl2-ubuntu`, where CI runs only a verified archive, so a native leg there is always smoke |

An unknown mode, or a mode a leg's transport cannot run, exits `2` before any host is contacted.
`--mode archive` with a Cargo feature flag is also a usage error, because the plan's feature
arguments are the archive's. Without `--mode`, a feature flag selects the older native path, which
captures and publishes nothing.

A captured leg runs `evidence-client capture begin` on the host twice, in the checkout its tests
read: right before the tests and right after them. The two sessions record what actually happened
there: the mode, the host's platform, the build target, the toolchain, the checkout's state, and,
for an archive leg, the verifier's verdict on the archive. The orchestrating host fetches them with
the reports and judges the leg by those facts, not by which host ran it, because the native Windows
host has no `python3` to judge anything itself. A leg publishes only when it tested the outgoing
head's exact tree in a clean checkout that the run left unchanged, with no smoke reason. A test
filter is smoke unless it is exactly the planner's narrowing of the cell (`BISCUIT_TEST_NARROW`),
and that narrowing proves only itself; a feature override is smoke unless it matches the plan's.
Where the head is decides the leg's scope, as for a pre-push run: `main`'s when `origin/main`
reaches the head, otherwise the current branch's, so an unmerged pull-request head is branch
evidence its pull request reads; a detached unmerged head has no scope and publishes nothing. Under a `legacy` [activation decision](#which-evidence-generations-a-run-uses)
the script requests version-1 records, which are filed only for `wsl2-ubuntu` and
`windows-latest`, so a Linux or macOS leg prints why it published nothing; under `active` it passes
`--proof-writes attempt-proof`, and a qualifying leg on any of the four environments publishes a
version-2 record with its attempt proof. Every run that does not qualify prints why. Under the
`notes` authority the legacy publisher
still records archive-mode `wsl2-ubuntu` and `windows-latest` legs only. The script ships the
developer's local tree, uncommitted work included, so most of its runs test a tree no head names.
Worked examples of a native Windows leg, an archive WSL2 leg, and a native WSL2 smoke leg are in
[CI evidence](../cicd/evidence.md#worked-examples).
Each recorded cell cites its JUnit report, the expected-test listing, and the completion record,
all kept in one per-run directory; a completed failure is recorded too (without a completion
record, which `completion.py` refuses for a failing test), and an interrupted or incomplete leg
records nothing, so an earlier leg's proof survives it.

Each run reads the activation decision once, before it plans
(`python3 scripts/ci/evidence_client.py activation`, printed as `evidence generations: …`). That
one reading supplies the [evidence authority](#the-evidence-authority), the plan generation, and
the proof writes for every leg, and each leg uses one publisher:

| Authority | Predecessor and publication |
| --- | --- |
| `notes` | `observation_notes.py retry-predecessor`, then `observation_notes.py publish-receipt --kind rig --remote origin` |
| `r2` | `evidence-client retry-predecessor`, then `evidence-client publish-receipt --kind rig` with the same flags minus `--remote` |
| `paused` | no predecessor; the leg prints `evidence publication paused; rerun after cutover` and `evidence-client publish-receipt --kind rig` keeps it as a local pending bundle (exit `4`), which uploads after cutover |
| `r2`, with the decision `refused` | the leg runs and prints that evidence writes are refused; nothing is published |

The publisher's exit keeps its meaning on every path: `0` published, `3` nothing recorded, `4`
recorded locally only, each with its own printed line; from `evidence-client`, `7` means the bucket
or the authority could not answer, and any other status is reported as a publisher failure. None
of them changes the leg's result.

### Execution constraints

Reuse qualifying passing evidence per required cell on every OS. If no
qualifying passing evidence exists, execute the required tests. A request to
avoid rerunning passed tests is not an environment ban. Only a separately
explicit instruction (such as an environment unavailable during maintenance)
creates an execution constraint; never infer a blanket WSL prohibition.

A separately explicit execution ban is **recorded, not remembered**. Each record in the
constraint store — `<home>/.rusty-biscuit/ci-constraints/<repository>/` beside the evidence
directory, unless `BISCUIT_CI_CONSTRAINTS_DIR` overrides it — carries an environment, an optional
gate, a reason, an owner, an expiry, and optionally a repository and branch. The hook derives
`<repository>` from the remote being pushed to and `just ci-local` from `origin`; an unknown
repository reads the store root, recursively, so every record binds. `just test-evidence` and
the pre-push hook enforce them; **CI never reads them**, so a constraint can only stop a push and
can never make CI silently skip required coverage. An expired record is announced and ignored; a
malformed one blocks, because an instruction that cannot be read is not one that can be ignored.

`just test-evidence` shows your change's blast radius: every package it reaches, the types of test each
needs, and how each operating system stands. Each package has a row per test type and a column per
system:

```text
                        macOS   Linux   Windows   WSL2
darkmatter
  Lint                  ✓       ○       ○         –
  Compile               ✓       ○       ○         –
  Unit tests (L1)       ✓       ✓       ○         ○
  Terminal tests (L2)   △       △       –         –
sniff
  Lint                  ✓       ○       ○         –
  Unit tests (L1)       ✓       ✓       ✗         ○
```

`✓` passed, `◐` passed only the tests your change affects and not the whole suite, `○` is not tested
yet, `✗` failed last time, `△` is a known gap that is never tested, `⊘` is
blocked by a recorded constraint, and `–` is not needed on that system. Test types no package needs are
named below the table.

A second table estimates the time left for each package on each system, headed `local` for the system you
are on and `GitHub` for the others; the two kinds of time are never mixed. An estimate is the median of
up to five recent runs, so it improves with use:

| Time | Where it comes from |
|---|---|
| Local tests | The results each push records, adjusted to how many tests the suite has now |
| Local lint and compile | `~/.rusty-biscuit/test-timings/local-checks.jsonl`, which `just ci-local` adds to after each pass |
| GitHub | Past job times, read with `gh` and kept in `~/.rusty-biscuit/test-timings/github-suite-jobs.json` |

`+` marks a suite GitHub stopped at its time limit. `?` marks work with no estimate: it has not been timed
yet, or it runs [only some of a suite's tests](../cicd/test-inputs.md#preview-it), which the whole suite's
time says nothing about. Such partial runs are also left out of every estimate.

Every system has the same list, so a suite your change reaches only partly is partly tested on all of
them.

Under the `r2` authority the report starts by saying which list it shows. On a clean checkout of a
pushed commit that is [the stored list](#one-list-of-tests-per-commit), with the results stored so far.
With uncommitted work, or before the commit's first push, no list is stored, so one is computed for the
report alone.

It covers the packages your branch changed. On a checkout of `main` nothing differs, so name the
packages or areas you want, or pass `--all` to list every package in the repository, changed or not.
Like the default, `--all` only prints the report; it never starts a test:

```bash
just test-evidence                  # what this branch changed
just test-evidence claudine-cli     # one package, or an area such as `claudine`
just test-evidence --all            # every package in the repository
```

With a name or `--all`, saved results are looked up only over your branch's own commits, or on `main`
over the last merge's, so an older pass can show as not tested.

Add `--verbose` for every cell with its execution, origin, state, and reason, the changed files, and
the evidence that was rejected. Both forms exit non-zero when a prohibited cell has no qualifying
evidence in an environment the push would start. Neither runs a gate; the only thing either may build is the planner itself, the first time
and after its sources change. `--plan-out <path>` writes
the same cells as canonical JSON. Over a diff it plans the `pull_request` event, as the hook plans
a branch push, and adds the environments that run only after the merge. Its reuse preview
follows the [evidence authority](#the-evidence-authority): `local_evidence.py verify --cells`
under `notes`, and no reuse under `paused`, which it says. Under `r2` the preview binds evidence
the way the scope job does. It writes its own planning context for the request it planned
(this repository, `refs/heads/main`, the merge base, and `HEAD`), keeps the whole decision
`evidence-client verify --output json` prints for `main` and the checked-out branch, and overlays it with
`ci-planner apply --verification … --context … --scope main`. The planner reuses a cell only when
that decision is for this plan's exact bytes, this context's head and tree, and every planned cell
in order, so a decision made for another head or another selection reuses nothing:

```text
ci-local: warning: the planner refused the verification (exit 1); the preview reuses no evidence.
  ci-planner: evidence-binding: the verification is of head 1111…, not the context's 2222…
```

A verifier or overlay that fails prints a warning with its message, and the preview shows the plan
as it was planned, with no reused cell. Under
`r2` the preview also reads the
[activation decision](#which-evidence-generations-a-run-uses) from canonical main, as the hook
does: it plans generation 15 only when the decision is `active`, and when the decision is `refused`
or cannot be read it runs no verifier and says why, for example:

```text
ci-local: evidence credit is withheld (the activation decision is refused (runtime-not-capable)); the preview reuses no evidence.
```

A `just ci-local` run that does not hand off to the hook is smoke: it reuses and records nothing,
so it reads no decision.

Parallel test workers default to `max(1, logical_cores - 2)` locally. CI uses
all logical cores when there are four or fewer, and `logical_cores - 2` on
larger runners. This preserves capacity on developer and larger shared hosts
without crippling small CI runners. It is a concurrency setting, not CPU
affinity or a guarantee that cores stay reserved. L2 runs in parallel by
default at `max(1, floor(logical_cores / 2))` workers on every host
(`_test_l2_threads`) because each worker drives a real terminal; only a package declaring the `l2-serial` runner tool,
with its required `l2-serial-reason`, runs at one worker. An explicit
`BISCUIT_L2_THREADS` takes precedence.

`_test_threads` in `just/devops.just` calculates the shared worker default.
It recognizes CI through `CI=true`, `GITHUB_ACTIONS=true`, or a nonempty
`BISCUIT_CI_ENVIRONMENT`; selecting the `ci` Nextest profile alone does not
change a local host's budget. L1, sanity, and real-resource recipes export
`NEXTEST_TEST_THREADS` while preserving an explicit value. Direct local Nextest
runs inherit `test-threads = -2` from `.config/nextest.toml`. Cargo build-job
limits are unchanged.

Resource-specific CI-profile test groups remain narrower limits: Claudine L1
allows four concurrent tests and Sniff L1 on Windows allows one. Claudine CLI
L1 inherits the OS-aware worker budget; a fixed package-wide cap would silently
defeat the public runners' available concurrency.

`RUSTY_BISCUIT_PRE_PUSH_AREAS` (package names or area directories) replaces the computed scope with
a fixed selection. Install the hook dispatcher with:

```bash
just init
```

Linked worktrees share one Git hooks directory, so the installed file is a
stable dispatcher rather than a symlink to one checkout. At invocation it
resolves `git rev-parse --show-toplevel` and executes that worktree's
`.githooks/pre-push`; this prevents an older checkout's receipt schema from
silently replacing the branch's current evidence protocol.

#### The evidence authority

Evidence is moving from Git notes to a private R2 bucket in one step. Until
that step, everything above is what the hook does; the bucket path is built
in and waits behind one switch. The switch is the **evidence authority**,
which `ci-push` reads once per push, before the review, from the committed
`.github/ci/evidence-authority.json` on the canonical repository's current
`main` ([the evidence authority](../../evidence-client/docs/cutover.md)). The
same reading yields the
[activation decision](#which-evidence-generations-a-run-uses), from `main`'s
client pin at that commit. A missing, denied, or invalid file pauses; during a
transport outage the hook uses the last validated reading cached on the host,
and without one it pauses. Bucket credentials are separate: under `r2` a push
to this repository needs this machine's
[writer key](../../evidence-client/docs/recording.md#the-writer-key-of-a-host).

```mermaid
flowchart TD
    A[git push] --> R{".github/ci/evidence-authority.json on canonical main"}
    R -->|state notes| N[notes]
    R -->|state paused, missing, unreadable, or invalid| P[paused]
    R -->|state r2| B[r2]
    R -->|transport outage| C{validated host cache?}
    C -->|yes| R2[use the cached reading]
    C -->|no| P
    N --> N1[Python helpers: verify against refs/notes/ci-local/*, publish to the environment's notes ref]
    P --> P1[reuse nothing; keep the run as a local pending bundle]
    B --> B1[evidence client in-process: read or store the commit's list, verify against the bucket, store each result under the pushed branch's scope]
```

| Step | `notes` | `paused` | `r2` |
| --- | --- | --- | --- |
| Reuse during the review | `local_evidence.py verify` | none: every planned cell is scheduled, and the hook says why | the evidence client evaluates the plan against `main` plus the pushed branch's scope, in the inbox and the bucket; none when the activation decision is `refused` |
| Validation receipt | `observation_notes.py publish-receipt` | recorded as a pending bundle, not uploaded | recorded as a pending bundle, then stored in the bucket |
| The commit's list of tests | none | none | read from the bucket, or computed and stored there before any gate |
| Execution constraints | enforced | enforced | enforced |

The hook writes no scope note in any state; `refs/notes/ci-local/scope` is
historical. Under `r2` the hook reads no `refs/notes/ci-local/<environment>`
ref, and it applies the evidence client's decisions to the plan in process.

The hook records branch evidence. The destination is the pushed branch of
this repository, keyed by its branch digest; a pull-request number is never
used, because the branch already identifies the pull request's evidence and
needs no GitHub lookup. Under `paused` and `r2` a
run publishes nothing, and says which reason applies, when:

- it pushes `main`: before the push lands, `origin/main` does not reach the
  head, so the run has no main scope it can verify, or
- the remote is not this repository on GitHub, so the branch is no verified
  destination.

Every withholding rule above (dirty checkout, override, interruption, and
the rest) still applies first, and reports are still copied to
`$BISCUIT_CI_EVIDENCE_DIR/<head sha>/<environment>/` before anything names
them. Bundles are staged under `$BISCUIT_CI_EVIDENCE_DIR/pending-upload/rb/`.
Under `notes` and `paused` publication is advisory. Under `r2` a push whose results
cannot be stored is refused (exit 1), because nobody else would know they passed:

| Outcome | What the hook reports |
| --- | --- |
| Stored | the cell count and where the reports are kept |
| Storing failed | the bundle is retained locally with its path and the `evidence-client publish-bundle --bundle <id>` retry; the push is refused |
| The run could not be staged | no validation receipt, with the reason; a lint of the same run is stored in a bundle of its own; the push is refused |
| `paused` | the run is retained locally as a pending bundle and not uploaded |
| Activation `refused` | the push is refused before anything is planned: update the branch from `main` |

After a failed store, run the printed `publish-bundle` command and push again; see
[results that could not be stored](../cicd/evidence.md#results-that-could-not-be-stored).

#### One list of tests per commit

Under `r2`, each commit pushed to this repository has exactly one list of tests.
The first push of the commit computes it and stores it in Cloudflare R2; every
later push, on this machine or another, reads it. For example, after you push
`feature` from a Mac, the same commit pushed again (or from Linux) prints
"Comparison base for 111111111: 333333333 (the list of tests this commit already
has)" and plans nothing.

```mermaid
flowchart TD
    Push[git push] --> Has{list stored<br/>for this commit?}
    Has -->|yes| Read[read it]
    Has -->|no| Plan["compute it for all four systems"]
    Read --> Credit["mark the tests that passed before"]
    Plan --> Credit
    Credit --> Store["store the list, if it is new"]
    Store -->|cannot be stored| Refuse[push refused]
    Store --> Left{"tests left for<br/>this system?"}
    Left -->|no| Go[push continues]
    Left -->|yes| Run["run them (strict, warn,<br/>or auto starting a CI run)"]
    Run --> Results["store each result"]
    Results -->|cannot be stored| Refuse
    Results --> Go
```

- **The list is the same for every system.** It covers macOS, Linux, Windows,
  and WSL2, whichever of them the push's own CI run starts.
- **A commit with several pull requests** has the list of the one into `main`.
- **A test that failed stays on the list.** Pushing the commit again reruns it, and
  a pass [replaces the failure](../../evidence-client/docs/recording.md#recording-a-retry-of-an-earlier-run).
- **Execution constraints** bind only the systems the push's run starts, so a ban
  on Windows does not stop a branch push that merely lists Windows tests.
- **A dirty checkout** still stores the list of the committed files. Its test
  results are not stored.
- **A push to `main`** stores a list but not its results, because no scope can
  hold them before the push lands.
- **A push to another repository or fork** has no list.


When the bucket cannot say whether the commit has a list, the push is refused:
computing another could give the commit two. When only the results cannot be
read, nothing is reused and every planned cell is scheduled; the hook still
checks execution constraints on that plan. Input the client
cannot evaluate (an invalid plan, for example) blocks the review with exit
status 2, as a failed verifier does on the notes path.

#### How the hook runs

Everything described above is decided by one Rust program, `ci-push`, in the
`repo-deps` package (`scripts/ci-push.rs`; its logic is the library function
`repo_deps::ci_push::run`). The versioned `.githooks/pre-push` is only a
launcher: it changes to the top level of the checkout being pushed and runs

```sh
cargo run --quiet -p repo-deps --no-default-features --features local-tools --bin ci-push -- "$@"
```

passing on Git's arguments (remote name and URL) and the ref updates Git
writes to its standard input, unchanged. Nothing else is cached: Cargo
rebuilds `ci-push` exactly when its sources change, so the first push after a
change to `scripts/` compiles it (the `local-tools` feature, which includes
`gix`, `git2`, and `sniff`) and later pushes start at once. A failed build
refuses the push.

```mermaid
flowchart LR
    Git[git push] --> Dispatcher[installed dispatcher] --> Launcher[".githooks/pre-push<br/>(this worktree)"]
    Launcher --> CiPush[ci-push]
    CiPush --> Review["review every update<br/>(all modes)"]
    Review -->|blocked| Refuse[push refused]
    Review --> Scope[store the commit's list]
    Scope -->|scope-only, or auto with no CI run| Pass[push continues]
    Scope -->|strict / warn, or auto starting a run| Gates["just pre-push"]
    Gates --> Validation[publish validation receipt]
    Validation --> Pass
```

**Python.** The planner runs in process, but the evidence helpers are Python 3.10 or newer.
`ci-push` picks one interpreter before the first review by *running* each
candidate with a version probe (2 s each), in this order: `python3`, `py -3`
(native Windows only), `python`. A name that exists but does not answer, such
as Windows' `python3` App Execution Alias stub or a Cygwin shim, is skipped.
Every Python helper the hook starts, and the gates, use that interpreter; the
gates receive it as two variables, which `just ci-local` honors and you can
set yourself:

| Variable | Contract |
| --- | --- |
| `BISCUIT_CI_PYTHON` | Native path of an executable regular file to use instead of `python3`. |
| `BISCUIT_CI_PYTHON_ARGS_FILE` | A file with the interpreter's leading arguments, each followed by a NUL byte (`-3` for `py -3`); empty or unset for none. Setting it without `BISCUIT_CI_PYTHON` is an error, and so is a final argument with no NUL. |

When no candidate qualifies, the push is refused with one message naming
every candidate and why it was rejected.

**Review in every mode.** The ref updates are read strictly: a malformed line,
an object id that is not the repository's hash length in lowercase hex, or a
destination that is not a `refs/...` name refuses the push before anything
runs. A revision other than the clean checkout's HEAD is reviewed in a
temporary detached worktree of its committed tree, named
`ci-push-review-<pid>-<random>` and created in the system temp directory; it
is removed before the hook exits, and only that one worktree record is pruned.
Review failures (an unreadable context, a planner or helper failure, no
Python) refuse the push in every mode with exit status 2; an execution
constraint refuses it with status 1. `warn` lets through only an ordinary gate
failure.

**Gates and reports.** The gates are `just pre-push`, run with the selected
Python and a staging directory (`ci-push-*` in the system temp directory) for
their JUnit reports. Where they run depends on whether the run can become
evidence:

| The run | Where the gates run | Can it be published? |
| --- | --- | --- |
| The reviewed plan of a clean, unmoved HEAD (a **reusable** run) | a private detached worktree of HEAD (`ci-push-review-*`), never the checkout | yes, if nothing below withholds it |
| Anything else: a dirty checkout, HEAD moved, `RUSTY_BISCUIT_PRE_PUSH_AREAS` set, no reviewed comparison (a **smoke** run) | the checkout's top level, replanned from the working tree | never |

Because a reusable run reads only its own worktree, you can keep editing the
checkout while it runs. Before the gates start, the hook binds the run with a
**capture** (`evidence-client/docs/recording.md`, "Capturing a run") and
prints its preflight: the selected cells, the mode, and `capture: reusable` or
one `capture: smoke: <reason>` line per reason the attempt cannot earn reuse:

```text
Running the gates in a private worktree of 1a2b3c4d5 (/tmp/ci-push-review-4242-Ab12Cd/tree), not in the checkout.
capture: cells alpha/macos-latest/L1
capture: mode native
capture: reusable
```

Cargo builds a reusable run into `target/ci-push` of the checkout (unless
`BISCUIT_CI_TARGET_DIR` is already set), so a new worktree does not rebuild
every dependency. Only nextest's JUnit output appears under the worktree's own
`target`. The capture allows ignored paths there and in the `node_modules`
directory of each Node companion suite's project
(`homelab/server/frontend`, `tools/test-audit`), which the suite's own
`pnpm install` fills; any other ignored path refuses the run. Python writes no
bytecode in the worktree. The worktree is removed once the evidence is decided.

Reports move to `$BISCUIT_CI_EVIDENCE_DIR/<head sha>/<environment>/`
before any receipt names them. If that move fails, no validation receipt is
published and the hook prints the path where the staged reports were kept.
Validation is withheld, with the reason printed, when:

- the push does not carry HEAD;
- the run was smoke;
- a smoke run's checkout was dirty after the gates, or HEAD moved during it;
- the private worktree was not exactly HEAD's tree before or after the gates
  (an edited, untracked, or stray ignored file);
- the run could not be isolated or bound before launch;
- the run was interrupted or incomplete.

Under `paused` and `r2`, `capture::finish` stages the pending bundle. It uses
the toolchain, target, and nextest version the gates recorded in
`build-facts.json` in their reports directory, and the flags, linker, and
Cargo configuration observed from the gate environment that file also
records, with the worktree's Cargo configuration files
([observing the execution](../../evidence-client/docs/recording.md#observing-the-execution)).
When attempt proofs are written, a gate environment whose settings no proof
can spell (a `CARGO_PROFILE_*` variable, or a Cargo home configuration that
changes the build) withholds the validation, with the reason printed; a
version-1 bundle records no build settings, so it is staged as before. The
bundle is written in the
previous cell-record generation (version 1, no attempt proofs) until the
trusted pin and the authority enable the new one. In the new generation each
test cell's proof cites the public listing of the tests the gates selected,
which the hook places beside the public reports as
`<package>-<gate>.expected.json`; an observation left without a proof is
printed as a `capture: unproved:` line, and earns no reuse under a
reporting-generation plan (version 15, or its predecessors 13 and 11). The bundle also holds the lints and
checks the hook ran ([local commands](evidence-client/docs/recording.md#local-commands)).
A withheld or failed
publication never blocks the push, and it never changes the gates' exit
status; CI then plans and runs those cells itself.

**Cancellation.** Every child process (planner, helpers, gates, and anything
they start) runs as one owned process tree: a process group on Unix, a
kill-on-close Job Object on Windows. Ctrl-C or a termination signal is
forwarded to the tree, which is killed after a one-second grace; the
temporary worktree is removed, nothing is published, and the push is refused
with 130 (interrupt), 143 (terminate), or 129 (hang-up). An interrupted gate
run blocks even in `warn`. Two limits remain:

- a force-killed `ci-push` (`kill -9`, closing the terminal window on
  Windows) cleans up nothing: on Windows the Job still ends the children, but
  a temporary `ci-push-review-*` directory and its worktree record can
  survive. `git worktree list` shows the record; `git worktree prune` removes
  it once the directory is deleted;
- on Windows, where a session forbids nested Jobs (some SSH sessions), a
  child runs without tree ownership and only that child is ended.

**Testing the hook.** The hook's tests are ordinary `repo-deps` L1 tests:
decision tests in the library (`ci_push::tests::*`), and the `ci-push`
integration target, which drives the real binary, a real repository with a
bare remote, and an actual `git push` through the installed dispatcher and the
launcher. Fixture tools (`gh`, `just`, Python, `cargo` stand-ins) are one
compiled binary, `ci-push-test-tool`.

```sh
just test-pre-push-hook          # ci_push:: library tests, then the ci-push integration target
just test-pre-push-dispatcher    # the dispatcher's worktree-selection test
just test-githooks               # both
just test repo-deps              # the whole package
```

On native Windows, two integration tests push through the launcher from Git
Bash (`bash.exe -c`) and from PowerShell (`powershell.exe -NoProfile
-NonInteractive -Command`), in `auto` and `strict`; a missing shell fails
them rather than skipping.

### Layer 2 — Dependency-scoped CI

CI runs on pull requests, pushes to `main`, and manual dispatch. Pull
requests prove Linux and macOS. A push to `main` or a main re-check proves
Linux, Windows, and WSL2. The `ci:all-os` label selects all four environments
for a pull request on its next push.

What a run tests comes from the
[list the pushing machine stored](#one-list-of-tests-per-commit) for each
commit; GitHub selects nothing itself. The scope job's **Choose the tests to
start** step reads it:

| Run | What it starts | Without a list |
|---|---|---|
| Pull request | the list's Linux and macOS entries, less those with a stored pass | fails at once, naming `just store-list` |
| Push to `main`, or a re-check | every Linux, Windows, and WSL2 entry of the lists that landed and is [still open](../../evidence-client/docs/open-work.md) | fails at once, naming the merge |
| `mode: full` | the whole workspace on all four systems | needs none |

This holds once the [evidence authority](#the-evidence-authority) is `r2`. Until
that switch the authority is `notes`, and the scope job selects from the
checkout as the hook does. While it is `paused`, or cannot be read, only
`mode: full` starts anything.

There is no scheduled `ci.yml` run: the push that lands a merge, or a
re-check you dispatch, is what proves native Windows and WSL2 after merge.

#### The post-merge queue

A push to `main` and a `workflow_dispatch` on `main` in the default
`recheck` mode are the two **scoped** requests. They do not test "the
pushed commit and its diff"; each run tests `main` as it is when the run
starts, and owes whatever coverage is still unproved for that commit on
each environment.

- **Queue.** Both share the `ci-post-merge` concurrency group, which
  never cancels. GitHub keeps one running request and at most one pending
  request; a newer request replaces the pending one. A replaced request
  never runs and is never a pass. Its changes are not lost: their entries
  are still open, so the request that replaced it starts them.
- **Admission.** The first job, `validation` (**Admit CI request**),
  reads `main`'s tip when the run starts, pins it as the tested head, and
  uploads it as `ci-admission-<attempt>` (`admission.json`, kind
  `ci_admission` version 1) before anything else is read. If `main` moved
  while the request waited, the run says so and tests the newer head.
- **What starts.** The entries [still open](../../evidence-client/docs/open-work.md)
  on each system: those of this merge, and any an earlier run left behind.
  A failed entry is open, so the next merge runs it again even when it does
  not touch that package. While results are stored in Git notes, every
  environment is planned in full instead, and a push can leave Linux out (see
  [when a merge skips Linux](#when-a-merge-skips-linux)).
- **Record.** The advisory `post-merge-record` job (**Record post-merge
  observations (advisory)**) runs after everything else, even when the run
  failed, and uploads `ci-post-merge-record-<attempt>`: what was planned,
  what each cell observed, and when its Windows and WSL2 work started. It is outside
  `ci-gate` and never changes a verdict.
The committed evidence authority decides where all of this is read:

| Authority | Planning and publication |
|---|---|
| `notes` | No anchor is certified, so every environment is planned in full (`policy-uncertified`). Git-note evidence is still verified per cell and reused, and `publish-observations` publishes the run's own observations to the notes refs. |
| `paused` | Nothing starts and the scope job fails, except for `mode: full`. Every artifact is retained for recovery. |
| `r2` | `promote` ingests recent runs' artifacts (`hosted ingest --recent 20`) and eligible inbox submissions, then runs `evidence-client open-work advance`, which promotes the landed pull requests' proof and moves each system past what is finished; `scope` starts what is left. A failed read starts nothing: re-run the workflow. |

The GitHub gate folds the blocking job results.

```mermaid
flowchart TD
    Push[Push to main] --> Queue
    Recheck["Re-check dispatch on main<br/>(mode: recheck)"] --> Queue
    subgraph Queue["ci-post-merge queue (never cancels)"]
        Running[one running request]
        Pending[one pending request]
    end
    Newer[a newer request] -. replaces .-> Pending
    Pending -. "replaced: never runs, never a pass" .-> Gone[its entries stay open]
    Queue --> Admit["Admit CI request:<br/>pin main's tip, upload ci-admission-N"]
    Admit --> Promote["promote: recover and promote results,<br/>move past what is finished"]
    Promote --> Plan["scope: read the landed lists,<br/>start their open entries"]
    Plan --> Fan["build and area-ci"]
    Fan --> Gate[ci-gate]
    Fan --> Record["post-merge-record (advisory):<br/>ci-post-merge-record-N"]
    Gate --> Ingest[evidence-ingest: ingest the run]
    Record --> Ingest
    Ingest --> Results[(results in Cloudflare R2)]
    Results -. "the next request reads" .-> Promote
```

#### When a merge skips Linux

A pull request runs Linux before it merges. Running Linux again on the same
files after the merge would prove nothing new, so a push to `main` leaves
Linux out when all of these hold:

| Condition | Why it matters |
|---|---|
| The evidence authority is `notes` | Under `r2`, the `promote` job already reuses the pull request's results one cell at a time |
| The pull request's newest `ci.yml` run succeeded | A later failure must not be hidden by an earlier pass |
| The merged commit has exactly the files that run tested, on the same starting commit | If `main` moved in between, the combination was never tested |
| The previous merge's own run finished | A newer merge replaces a waiting one, whose changes still need testing |

For example, if you merge an up-to-date pull request whose checks passed, the
post-merge run contains only Windows and WSL2 tests. Linux still compiles the
programs WSL2 runs. If the pull request was behind `main`, the run contains
Linux too. A condition that cannot be checked counts as not met.

This holds even when the pull request ran
[only some of a package's tests](../cicd/test-inputs.md#when-only-test-code-changed):
the merge does not run the rest on Linux.

The pull request's run records what it tested in a **run receipt**: an artifact
named `ci-validation-v2-<tree>-<base>-<head>`, kept for seven days. The name
says which files were tested, and the one file inside, `ci-validation.json`,
ties them to the run:

```json
{
  "schema_version": 2,
  "tree": "<files that were tested>",
  "base": "<commit the pull request started from>",
  "head": "<pull request's last commit>",
  "run_id": 1234567890,
  "attempt": 1,
  "digest": "<SHA-256 of the rest of this document>"
}
```

What the push does depends on what it finds:

| The push finds | Linux work in the post-merge run |
|---|---|
| A matching receipt | None |
| No receipt, one of version 1, or one that is damaged, edited, missing a field, or from another run | All of it |
| A receipt the planner cannot use | All of it, with a warning on the run |

The push looks for the receipt with `scripts/ci/reuse_validation.py check`,
waiting up to 10 minutes for jobs that finish after `ci-gate`. The "PR
validation reuse" section of the run's summary gives the result, including why
a receipt was refused. The planner then receives the proof as
`--proven-event pull_request`. The "CI scope" table says "less Linux" when Linux
was left out. A re-check and a full run never
skip Linux this way.

#### Request a re-check or a full run

Dispatch **Continuous integration** by hand when a post-merge request was
superseded or lost and no push is coming, or when you need to validate a
revision in full. The workflow's one choice input is `mode`:

```sh
# Scoped re-check of main's tip: starts what is still open
gh workflow run ci.yml --ref main -f mode=recheck

# Full workspace on every environment, no reuse, at any ref
gh workflow run ci.yml --ref my-branch -f mode=full
```

- `recheck` (the default) joins the post-merge queue and behaves exactly
  like a push. It admits `main` only: a re-check dispatched on any other
  ref fails admission with a message telling you to dispatch it on `main`,
  or to choose `mode: full`.
- `full` runs the full workspace on all four environments with no
  evidence reuse, at the ref you dispatch. It uses that ref's own
  concurrency group, where a newer run cancels an older one, so it never
  joins or cancels the post-merge queue. A full run is never certified and
  never reaches release.

#### Seed Windows and WSL2 Level 1 proof

Hosted Windows and WSL2 runners are the slowest part of a post-merge run.
`just ci-seed` proves those environments' Level 1 cells on the test rigs
first, so the push or re-check that follows reuses the proof instead of
running it. Run it from a clean checkout of a `main` revision:

```sh
git switch --detach origin/main
just ci-seed --plan            # preview: list the cells and what would run
just ci-seed --os windows      # prove native Windows only (also: wsl, all)
just ci-seed --package biscuit-hash --revision <main sha>
```

The seed proves **Level 1 only**; a pending cell of any other gate (Level
2, browser, ...) is reported `unsupported` and left for post-merge CI. It
pins one revision `origin/main` reaches and plans Windows and WSL2 with an
explicit selection (`ci-planner select --all --resolved-plan --environment
windows-latest --environment wsl2-ubuntu`) rather than an event, so it does
not depend on which workflow triggers schedule them; the Linux producer of
the WSL2 archives joins that plan with builds but no cells of its own.
`--environment` takes no event, anchor, release, or receipt input.
Each leg submits its proof through the host's inbox, and a main run can
reuse it where the input identities match. Under
`r2` the seed runs native Windows legs (`--mode native`) and WSL2 legs from
the relocated Linux archive (`--mode archive`), and verifies the whole pass
again after each leg, so a cell another host proved meanwhile is reused.
Only verified proof completes a cell: an attempt that was retained locally
or never submitted does not. Without a bucket reader configured on the
seeding host, a leg can reach the inbox but cannot be verified there, so
its cells are reported as `inbox-only`. The seed lists every cell still
unproved, including the Level 2 and other gates it cannot run, keeps
governed gaps separate, and exits non-zero while any work remains. See
[protected ingestion and recovery](../cicd/evidence-ingestion.md).

#### Recover a superseded or lost attempt

Two things can leave a merged commit without its post-merge proof: the
request was replaced while pending, or its run ended without finishing.
Neither is ever read as a pass, and neither needs bookkeeping to recover,
because the next scoped request works out what is open, not what a diff holds.

| What happened | What CI does | What you do |
|---|---|---|
| A pending request was replaced by a newer one | The newer request starts the replaced one's open entries | nothing |
| A merge has no list of tests | The run fails and starts nothing | [store the list](../../evidence-client/docs/open-work.md#when-a-list-is-missing), then re-run |
| A hosted runner was lost on attempt 1 | `ci-infra-retry.yml` retries once (below) | nothing, unless the retry declined |
| A cell failed, or the run was cancelled | Its entry stays open; finished cells keep their proof | fix forward, or dispatch a re-check |
| Nothing retried and no push is coming | nothing | `gh workflow run ci.yml --ref main -f mode=recheck` |

`ci-infra-retry.yml` runs after every completed `Continuous integration`
run and retries only when every failed producer lost its runner, and only
once. How it retries depends on the request:

- **A pull request, or a dispatch positively identified as `mode: full`**
  (its admission job's `mode-full` step succeeded) reruns its failed jobs,
  keeping every passing job's evidence.
- **A push or a main re-check** reruns its original admission job through
  the job-rerun endpoint, so admission and everything after it run again.
  It does so only while the head that run admitted is still `main`'s tip,
  read just before the rerun is requested; the rerun's own admission
  checks it again. A stale retry dispatches nothing and says why in its
  summary: the next push or re-check carries the unproved coverage
  forward.
- **Anything else** (a dispatch with missing or ambiguous mode evidence,
  or an admission that cannot be verified) is not retried.

#### Certify each environment

> A run that starts [open work](../../evidence-client/docs/open-work.md) certifies
> nothing: its plan describes only what was owed. What follows matters for older
> plans, and for the release step, which certification still calls.

A run's `ci-gate` conclusion is never proof that an environment is
covered. After each `ci.yml` run on `main`, the protected
`evidence-ingest.yml` workflow ingests the run's evidence and then, under
the `r2` authority only, its `certify` job evaluates the attempt with
`evidence-client anchors certify --run-id ID --attempt N`. It runs even
when ingestion was partial, and it judges each environment independently:
an environment whose every required cell is proven (inherited, executed,
reused, or an accepted gap) advances its anchor to the admitted head,
while an environment with a failure, a known failure, or missing proof
keeps its old anchor. A cancelled attempt advances nothing.

Release publication is reached only when certification validated a scoped
request (the job's `scoped_request=true` output), whatever coverage it
earned, or through ingestion's own manual recovery. A full dispatch never
reaches it. Under `notes` and `paused` nothing is certified; the Git-note
path keeps publishing observations but advances no anchor. The commands,
exit codes, and recovery steps are in
[evidence ingestion and post-merge CI](../cicd/evidence-ingestion.md).

#### Windows and WSL2 failure reports

Post-merge Windows and WSL2 failures are fixed forward, and
`os-failure-reports.yml` turns them into work. Every completed
`Evidence ingestion` run wakes it; it evaluates `main`'s tip from the
evidence bucket and, for each environment with failing or slow tests or
failed builds, keeps one draft pull request with a generated fix spec under
`fixes/` and one comment refreshed after each later run. It is advisory: it
runs no tests, is not a `ci-gate` dependency, writes nothing to the bucket,
and a pull request touching only a report spec schedules no CI cells.
Preview, reconcile, resume, recovery, and rollout are in
[Windows and WSL2 failure reports](../cicd/os-failure-reports.md).

#### How the planner uses an anchor

No `ci.yml` run plans from an anchor anymore; a plan given one with
`ci-planner select --anchors` behaves as follows.

Each environment's `coverage_anchors` entry names its comparison commit and
why that commit was selected. It carries the coverage contract for each
required cell. A change to the eligible backend, target kind, feature set,
or companion suite can add work even when the ordinary source diff is
empty. Those cells are listed under `policy_delta`.

When newer evidence contradicts an inherited cell, the planner lists it
under `reopened_cells`. A main re-check keeps verified unresolved failures
visible as failed cells. Conflicting results without an ordering leave the
producer scheduled. Certification reads the final resolved plan and durable
evidence for the individual environment.

Environments at different anchors are planned separately and then combined.
A package that any environment selects, including through a reopened or
policy-delta cell, is never also an unchanged consumer of another package:
it is not listed in `reverse_dependencies`, in a record's `dependent_seam`,
or in a check cell's `dependents`. If a check cell would have
compiled it as a consumer, its own `lint` cell on that system compiles it instead,
because Clippy builds every declared target. For example, with WSL2 planned
in full and the other environments incremental from a `sniff` change, every
unchanged `sniff` consumer is selected on WSL2. Each one therefore gets its
own lint cells, and `sniff`'s checks compile only `sniff`.

For example, a main re-check can reuse a seeded Windows L1 observation
when the input identity matches, execute an unproved Windows L2 cell, and
carry forward unchanged Linux coverage. Each cell appears in its owning
area's audit. The report needs no separate scope calculation.

Historical scheduled runs can still provide audit context. R2 coverage
depends on a validated certification. A historical audit alone leaves
covered cells unspecified.

#### Which evidence generations a run uses

Evidence formats come in generations. The ordinary one is resolved-plan
version 14 with version 1 cell records; the attempt-proof one is
resolved-plan version 15 (which also lists what the run report should cover)
with version 2 records that carry attempt proofs. Before the scope job plans
anything, its **Decide the evidence generations** step asks once which
generation this run uses, and every later step reads that one answer.

The answer is the
[activation decision](../../evidence-client/docs/cli.md#the-activation-decision)
of the installed client, made against the evidence authority and the client
pin committed on `main` (never the pin of the commit under test, so a branch
cannot switch itself over):

```mermaid
flowchart TD
    A{Authority} -->|notes or paused| L["legacy: plan 14, no client launched"]
    A -->|r2| D["evidence-client activation --authority r2 --pin (main's pin)"]
    D -->|legacy| L2[plan 14, legacy capture]
    D -->|active| G[plan 15, attempt-proof capture, advisory written]
    D -->|refused| R[plan 14, no evidence credited, nothing new written]
    D -->|command missing or failed| R2["refused (client-unavailable)"]
```

Off `r2` the scope job installs no client, and the decision is `legacy` for
those authorities whatever the pin says, so the step states it without one.
When the client cannot answer (it is too old to have the command, fails, or
prints anything but a valid decision), the decision under `r2` is `refused`
with the reason `client-unavailable`. The work still runs; it earns no credit
and records nothing. While main commits no pin, the client is built from the
checkout and decides from what it supports itself.

The step publishes these scope job outputs:

| Output | Values | Used for |
|---|---|---|
| `plan_generation` | `14` or `15` | the `--plan-generation` the planner and the evidence overlay are given; a pinned planner too old to write it is asked for the one before, `12` or `13` |
| `evidence_proof` | `legacy` or `attempt-proof` | the `evidence-proof` input of every producer workflow |
| `evidence_credit` | `true` or `false` | `false` runs no verifier, so every planned cell executes |
| `evidence_writes` | `true` or `false` | the `evidence-writes` input of every producer workflow, and the refusal marker below; `false` when the decision is `refused` |
| `activation_state`, `activation_reason` | for example `active`, `enabled` | the scope summary |

The scope summary shows the decision in one row, for example:

```text
| evidence activation | legacy (pin-not-capable), plan generation 14: canonical main's pin does not advertise … |
| evidence advisory | unavailable (plan-generation-14) |
```

What each decision changes in the scope job:

- **A stored list keeps the generation it was stored with.** The decision
  sets the generation only where the scope job selects for itself
  (`mode: full`, and under `notes`).
- **Credit refused.** No verifier runs. The summary's evidence-processing row
  and a warning read `evidence credit refused: <reason>`, and nothing is
  reused, the same path a failed verifier takes. If the activation step
  itself fails, its outputs are empty and the scope job treats that the same
  way.
- **Only the selection's own cells are overlaid.** Under `r2`,
  `ci-planner apply --verification` requires one decision per selection cell,
  in the selection's order, so a requirement the event defers or only
  reports can never mark a producer as reused.
- **Writes withheld.** When `evidence_writes` is not `true` (a `refused`
  decision, or an activation step that failed and left it empty), producers
  record no observation and capture no attempt proof, the Git-note publisher
  publishes nothing for the run, and the scope job uploads a
  `ci-evidence-writes-refused` artifact before the plan. Producers still
  upload their status and completion records, because each area's coverage
  audit reads them, so the gate reports the run as usual; `evidence-ingest.yml`
  refuses the whole run when it lists that artifact, so none of those records
  becomes evidence.

**The evidence advisory.** When the authority is `r2`, credit is allowed, and
the written plan is version 15 (or 13, from an older pinned planner), the same `evidence-client verify` call also
writes `evidence-advisory.json`. A separate, best-effort step uploads it as
the `ci-evidence-advisory` artifact (kept 3 days); a failed upload costs the
report its evidence section and nothing else. Asking for the advisory cannot
change scheduling: it is requested only for a plan verify accepts it for, and
verify's exit status never depends on writing it. When no advisory was
written, the scope output `advisory_unavailable` says why:

| Code | Meaning |
|---|---|
| `authority-notes`, `authority-paused` | the authority is not `r2` (`paused` only on a `mode: full` run) |
| `full-run` | a manual `full` run verifies no evidence |
| `credit-refused` | the activation decision refused credit, so no verifier ran |
| `plan-generation-14` (or `12`) | the plan states no reporting requirements |
| `verifier-failed` | the verifier exited non-zero |
| `open-work` | a push or re-check: what is closed was decided while the open entries were read, so no verifier ran |
| `advisory-unwritten` | the verifier succeeded but could not write the advisory |

**The same decision outside the scope job.** Every other caller that plans or
records evidence asks the same question, through the same function, and
follows the answer the same way:

| Caller | How it reads the decision | What the decision changes |
|---|---|---|
| `promote` job in `ci.yml` | its own **Decide the evidence generations** step (it runs before the scope job) | recovery, inbox ingestion, and promotion each run only when its `evidence_writes` is `true` |
| `just test-evidence` | under `r2`, `evidence_client.py activation`, once per preview | the preview plan's generation; when refused or unreadable, no reuse is previewed |
| pre-push hook (`ci-push`) | in process, with the authority, from one read of canonical main | the planner and overlay generation, version 2 records when active; when refused, nothing is verified, staged, or published, and the gates' result is unchanged |
| `just cross-check` | `evidence_client.py activation`, once per run | the planner generation and `publish-receipt --kind rig --proof-writes`; when refused or unreadable, no leg is published |
| `scripts/ci/seed.py` | `evidence_client.py activation`, once per pass | the plan generation; when refused, no cell is credited |
| release admission (`release_path.py`) | the trusted client's `activation` | the readiness and comparison plans' generation; a `refused` or unreadable decision refuses the release, because readiness is read from evidence |

The hook, `just cross-check`, and the seed each print the decision once, as
`evidence generations: <state> (<reason>): <detail>` (the hook capitalizes
the first word).

### Hosted cell observations

A run that fails in one place no longer discards the cells it proved elsewhere. Every
hosted producer, on every event, (a native test job in `_package-ci.yml`, or the WSL2 guest job in `_wsl-ci.yml`)
records its finished cell as an observation and uploads it before its area or the workflow knows how
it ended; the step holds no credential, so a pull request's upload is data only. On the Git-note
path a trusted job then publishes a post-merge or re-check run's observations to the notes refs,
where the normal verifier reads them like any other producer's; on the R2 path
`evidence-ingest.yml` reads the same artifacts.

```mermaid
flowchart LR
    gate[gate command] --> junit[upload junit-pkg-gate-env]
    junit --> cert[completion.py]
    cert --> comp[upload completion-pkg-gate-env]
    comp --> emit["hosted_observations.py emit"]
    gate -. "failed: no completion record" .-> emit
    emit --> obs[upload observation-pkg-gate-env]
    obs --> pub["publish-observations (push and re-check, notes path, contents: write)"]
    pub --> notes["refs/notes/ci-local/ENV"]
    obs -. "publisher never ran" .-> recover["by hand: publish --run-id N"]
    recover --> notes
    notes --> verify["verify_cells + gh_probe"]
    verify -->|"artifact bytes match"| reuse[cell reused]
    verify -->|"expired, altered, or API down"| run[cell executes]
```

What each stage records, and what it refuses:

- **A passing cell** needs the gate to have succeeded and a completion record bound to this cell,
  head, run, and attempt. The observation cites the report by SHA-256 and byte count, and its proof
  carries the digests of `expected-<gate>.json` and `completion.json`.
- **An honest failure** (a real report that names a failing test) is recorded too, with whatever
  proof the expected listing allows. A failure needs no completion record, and it still blocks an
  older pass of the same inputs.
- **Interrupted or unproven work records nothing.** A cancelled or skipped gate, a missing or
  unreadable report, a report the failure cannot be attributed to, or a passing gate with no valid
  completion record makes `emit` exit nonzero with the reason and write no file. The step is
  `continue-on-error` so it can never change the cell's verdict.
- **Cancellation.** A job cancelled before its `emit` step publishes nothing. One cancelled after
  its observation upload keeps the artifact, and `publish-observations` still runs (`always()`), so a
  cell that finished is not lost to an unrelated failure or a cancelled sibling.
- **A run whose publisher never ran** (force-cancelled, a lost runner, the publisher's own time
  limit) keeps its `observation-*` artifacts and no note. Nothing recovers them automatically on
  the Git-note path: `hosted_observations.py publish --run-id N` republishes that one run by hand,
  validating each observation exactly as the publisher does. Republishing an observation a note
  already holds changes nothing, and an observation whose artifact expired is not recovered, so
  its cell executes. `publish --recent --main-recovery`, which also collects the newest completed push and
  dispatch runs on `main`, can still be run by hand, but no `ci.yml` job calls it. On the R2 path the `promote` job's `hosted ingest --recent
  20` recovers recent runs' artifacts before every scoped request plans.
- **Names are conventions, not stored.** The report lives in `junit-<package>-<gate>-<environment>`
  of the producer run; the observation's `producer.host.label` is the environment, which is how the
  probe recomputes that name. The observation itself records `workflow`, `run_id`, and `attempt` and
  is never rewritten: a retry at a new head is verified, not copied, and a re-run attempt is a new
  observation linked with `retry_of` to the earlier attempt of the same run and cell. An attempt
  published before its predecessor stays unlinked, because a stored observation is never
  re-identified, and the cell executes.

Discovery fetches the artifact. `local_evidence.py verify --artifact-repo OWNER/REPO` (what `ci.yml` passes) builds
`hosted_observations.gh_probe` and hands it to `verify_cells` as its `report_probe`; the probe
lists the producer run's artifacts through `gh api`, requires the conventional artifact to exist and
be unexpired, downloads it, and compares the cited member's bytes and the proof's digests. Anything
else (expired, altered, deleted, API failure) answers "unavailable" and the cell executes, with the
`observation-report-unavailable` reason in the plan. A failure is kept regardless.

The report artifacts keep the repository's default artifact retention, so hosted proof is reusable
for that long and no longer; an expired artifact makes the cell run again rather than fail.

`publish-observations` runs only on a push to `main` or a main re-check under the `notes` authority, holds
`contents: write` and `actions: read`, and
runs default-branch code from the tested checkout (full history, so an earlier run's head can carry
its note). It writes notes refs only. A push the remote
refuses leaves the proof local and prints "hosted observations are local to this runner; remote reuse
unavailable"; the step then fails red, but the job is not part of `ci-gate`.

**Attempt proofs (proof mode).** `_package-ci.yml` and `_wsl-ci.yml` take one input,
`evidence-proof`, defaulting to `legacy`, which records every cell exactly as described above.
With `attempt-proof`, the pinned evidence client captures each check, lint, and test cell: it binds
the cell and the clean checkout before the gate and finishes the capture afterward, on a failed gate
too. A test cell then uploads a version 2 observation carrying its attempt proof, and a check or lint
cell uploads `attempt-proof-<package>-<gate>-<environment>`. A WSL2 cell is captured inside the
guest with the pinned Linux client. No capture step holds a credential or can change a verdict, and
only `evidence-ingest.yml`'s `hosted ingest` reads the proofs (the Git-note publisher refuses a
version 2 observation). `ci.yml` sets the input from its scope job's `evidence_proof` output (see
[which evidence generations a run uses](#which-evidence-generations-a-run-uses)), and `_area-ci.yml`
forwards it, so a run captures attempt proofs only when that decision is `active`; every other run
records in `legacy` mode. A second, required boolean input, `evidence-writes`, comes from the scope
job's `evidence_writes` output: when it is `false`, no cell records an observation, installs the
capture client, or begins a capture, in either mode, while the status and completion records the
area audit reads are still uploaded. The commands and checks are in
`evidence-client/docs/hosted.md`.

**Unverified:** whether the repository ruleset permits `GITHUB_TOKEN` to push `refs/notes/*`; whether
a cancelled run still schedules the publisher on a real cancellation; and how the Actions artifact
service behaves for a re-run attempt that repeats an artifact name. None has been exercised on a
hosted run.

**Partial-run recovery:** a failed or cancelled post-merge attempt leaves
each uncertified environment's anchor unchanged. Hosted cells that finished keep their proof
(previous section), and so do rig legs (`just cross-check`, `just ci-seed`). Retries verify and reuse
qualifying evidence, executing only unproven cells. A newer qualifying failure will
prevent an older pass from hiding that cell's failure.

Every re-check cell resolves the same way, whoever produced its proof:

```mermaid
flowchart LR
    Hook[pre-push hook] --> Notes[(observations in<br/>refs/notes/ci-local/*)]
    Rig[just cross-check / just ci-seed] --> Notes
    Hosted[finished hosted cells] --> Notes
    Scope[push or re-check scope:<br/>one resolved plan] --> Cell{each cell}
    Notes --> Cell
    Cell -->|governed gap| Gap[ACCEPTED GAP]
    Cell -->|qualifying pass,<br/>no newer failure| Reuse[reuse]
    Cell -->|anything else| Execute[execute on a hosted runner]
    Execute --> Notes
    Gap --> Audit[area audits + ci-gate]
    Reuse --> Audit
    Execute --> Audit
    Audit --> Certify{"evidence-ingest certify:<br/>per environment"}
    Certify -->|every required cell proven| Next[next anchor]
    Certify -->|any failure or missing proof| Keep[anchor unchanged;<br/>finished cells keep their proof]
```

A pass from the pre-push hook, a rig, or a hosted cell counts only for its own environment, on the
same tree or one with the same gate inputs; WSL2 proof never stands in for native Windows.

**Release evidence policy:** native Windows and WSL2 passes are not required
for ordinary merges to `main`. A release requires qualifying passing evidence
for its release scope on macOS, Linux, native Windows, and WSL2: the planner
resolves that scope (`--release-packages-file`) and `evidence-client release
authorize` refuses anything less. The release job runs on the `r2` authority
only.

`ci.yml` defines exactly 13 top-level jobs: `validation`
(admit the request: its mode, and on `main`'s post-merge queue the tested head), `promote` (R2 path: copy merged
pull requests' evidence into `main` before planning), `scope` (source the plan), `release-guard` (pass or fail a Release PR on the plan's release comparison), `preflight`
(bootstrap prerequisites per selected OS — no test suite), `build` (the native build owners),
`area-ci` (one caller identity per selected area), `area-drift` (the planner's areas match
`sniff`), `permission-scope` (does this change widen the repository's permissions? see
[Permission-change report](#permission-change-report)), `ci-gate` (the required
check, a policy-free fold of the other seven blocking jobs),
`publish-observations` (Git-note path: publish finished cells' observations), and advisory
`ci-reporting` and `post-merge-record` (a scoped request's attempt-bound run record,
`ci-post-merge-record-<attempt>`). Promotion and observation publication sit outside the merge gate.
Each can fail the run without changing the gate's decision. Every suite belongs to a package, so the plan places it once and
one owner answers for it. Suites run in their package's cells, except the compile-dependent
Schematic fresh-output guard described under [native build owners](#one-native-owner-compiles-every-tier-consumes).

`preflight` and `area-ci` are both matrix jobs guarded by a **scalar** plan output read before
matrix expansion — `preflight_os != '[]'` and `has_packages == 'true'`. A documentation-only
change classifies to an empty `preflight_os` and schedules no area, so both resolve to `skipped`
immediately after `scope` as a decision rather than as a property of GitHub's empty-matrix
handling.

The tested half of a run is **one top-level entry per selected package area**. `ci.yml`'s
`area-ci` job fans out over the planner's `scheduled_areas`, hands each area its dispatch rows
(`area_rows`), and calls `_area-ci.yml`, which calls `_package-ci.yml` **once for the whole
area**, which delegates each `wsl2-ubuntu` row to `_wsl-ci.yml`. That is four levels including the
caller; GitHub documents ten, and the repository's contracts hold the chain at four.

**The unit of dispatch is a plan cell.** The planner emits one row `{package, gate, environment,
runner}` per *executing* cell — never for a reused, accepted-gap, prohibited, or event-deferred
one — grouped per area into four disjoint sets (`test` for native L1/L2/browser, `check`, `lint`,
`wsl`) with scalar `has_*_rows` flags. An area with no rows skips the execution call entirely yet
keeps its audit; otherwise each set expands as a `fail-fast: false` matrix. No workflow accepts a
list of environments. Each job resolves everything else from the plan through
`scripts/ci/cell_contract.py`, which refuses a row the plan does not schedule before anything
runs. Plan schema version 5 stamps every area `execution_path: "rows"`, the only admitted value;
rollback is a revert, not a per-area switch. Version 6 gives every executing L2 cell `backends`, the
hostable subset of the package's `l2_backends`: the producer requires exactly that list, `backend-proof
verify` writes `backend-proofs.json` beside its evidence, and `completion.py` reads both from the same
staging tree. The planner refuses, whole and before dispatch, a
row set over 256 jobs, an area's rows over 16 KB, or all rows together over 512 KiB. These
changes are carried by every later plan generation, including the current 12 and 13; see
[schema versions](../cicd/schema-versions.md).

Each job's displayed name, and which parts of it come from the row, is described under
[reading job and check names](#reading-job-and-check-names).

A source-changed package receives lint, L1 across its environments, and its declared higher tiers.
Compile-check is no longer blanket: the planner reads each package's declared Cargo targets from
`cargo metadata --no-deps`, credits the L1 build with the `lib`, `bin`, and `test` kinds, and schedules a
`check` cell on each environment with a toolchain where `example` or `bench` targets exist, with
explicit `--examples`/`--benches` selectors in place of `--all-targets`. A package with unchanged
direct reverse dependents also owns a `check` cell on each of them, which compiles the dependents against
its public API as a second step: they get no area, job, or
cell of their own, and the cell reports "also compiled N dependent(s)". Every cell states which gate its
compile coverage came from, and an archive-only environment names the runner that built its
archive rather than claiming to have compiled anything.

Per-package policy — L2/browser tier ownership, native libraries, Cargo features, runner tools,
and companion suites — lives in each package's `[package.metadata.ci]`; environment capabilities
live in `.github/ci/environments.json`. Non-source files select no package jobs by suffix alone,
and `workflow_dispatch` remains the explicit full-workspace path. A file compiled code reads is
an input: embedded into shipped code it
is that package's source, whichever directory it is in and whatever the event, and read by a test it
schedules one L1 cell per environment narrowed to exactly those tests. A Rust file that several packages
compile selects all of them
([example](../cicd/test-inputs.md#a-file-that-a-package-compiles)).
That narrowed cell can reuse a run with the identical filter from its own environment, on the same
files or on another commit where everything those tests read is unchanged, and the run's report lists it under
[Work narrowed for this change](../cicd/test-inputs.md#what-the-runs-report-shows). Another package's source
that a test opens while it runs is eligible only when the reader declares it in `[package.metadata.ci.tests] source-inputs`; for example,
`source-inputs = ["scripts/kache-host.sh"]`. A test that examines only some recipes of a Just
file declares them in `just-recipes`, and an edit elsewhere in the file does not run it
([example](../cicd/test-inputs.md#a-test-of-one-just-recipe-just-recipes)). Internal prompt
directories schedule nothing.
CI-suite ownership also selects the packages listed below. See
[test inputs](../cicd/test-inputs.md) and [testing strategy](../testing-strategy.md).

**CI's own suites have owners.** Two ordinary workspace members hold them: `repo-deps`
(`scripts/`) owns the merge-gate and plan binaries' Nextest suites plus the `scripts/ci/test_*.py`
contracts, and `test-toolkit` (`tools/test-toolkit/`) owns `ci_workflow_contracts` and the
`tools/test-audit` typecheck/Vitest pair. Both gate, so a change to CI's own tooling reaches CI as
an ordinary package job rather than as a job that exists to run suites for everyone.

`ci-planner/lib/src/tables/suite_registry.json` is the one declaration site — suite name → owner, canonical
recipe, environment, kind (`cargo` or `companion`), and how that suite reports counts — and
`validate_suite_registry` rejects an unknown, unowned, doubly-owned, recipe-less, or undeclared
suite. Selection follows ownership: `scripts/**` and `tools/test-toolkit/**` are their owners'
package directories and need no entry, while `SUITE_OWNER_PREFIXES` / `SUITE_OWNER_PATHS` carry
only what lies outside a member directory.

| changed input | selects |
|---|---|
| `.github/ci/**`, `scripts/Cargo.toml` | `repo-deps` |
| `.github/workflows/**`, `tools/test-audit/**`, `pnpm-lock.yaml`, `pnpm-workspace.yaml`, `tools/test-toolkit/Cargo.toml` | `test-toolkit` |
| `.github/ci/schemas/contract.json` | both owners; a Rust and a Python contract read the same file |

A trigger selection is narrower than a source change: the changed path says nothing about the
owner's public API, so it contributes no reverse dependencies and no dependent seam. No path here
selects the full workspace.

Only cells not already satisfied by verified evidence get a hosted runner: the rows an area
receives are the plan's *executing* set. A reused cell is published straight
into its area's summary, where the grid's "Reused results" table names the receipt's evidence ref,
counts, duration, and host — no setup, build, archive, or test step runs for it.

### Reading job and check names

This section explains how to read a name on a pull request's Checks tab or in a run's job list:
what each part means, which parts are fixed by stored data, and what a skipped or neutral entry
does and does not prove. The names are for people. No job identifier, artifact, or stored result
is keyed on a displayed name.

#### Workflow titles

| File | Title shown in the Actions tab |
|---|---|
| `ci.yml` | `Continuous integration` |
| `_area-ci.yml` | `Package area checks` |
| `_package-ci.yml` | `Package checks` |
| `_wsl-ci.yml` | `WSL2 tests` |

**The `ci.yml` title is load-bearing.** A `workflow_run` trigger (a workflow that starts when
another one finishes) names the workflow it waits for by its *title*, not its file. Both
`evidence-ingest.yml` and `ci-infra-retry.yml` wait for `Continuous integration`. Renaming the title
without changing those two triggers would silently stop evidence ingestion, release publication,
and the lost-runner retry; nothing would turn red. The `ci_workflow_contracts` suite compares each trigger with
`ci.yml`'s actual title, so that mistake fails a test instead.

#### Infrastructure jobs

Jobs that own no result cell carry a fixed, descriptive name. The identifier in the left column
is what `needs:`, the plan, and the scripts use; the name is only what you see.

| Job identifier | Displayed name | What it does |
|---|---|---|
| `validation` | `Admit CI request` | admits the request: its mode, and on a `main` push or re-check the tested head |
| `promote` | `Promote merged evidence` | R2 path: copies merged pull requests' evidence into `main` before planning |
| `scope` | `Choose required work` | computes the one resolved plan |
| `release-guard` | `Release guard` | for a possible Release PR only: fails unless that plan's release comparison conforms for the validated head ([details](../releases.md#the-release-guard-check)) |
| `preflight` | `Verify build prerequisites (<runner>)` | checks toolchains and tools per selected OS; runs no tests |
| `build` | automatic: `build (<producer>)` | prepares test archives (see below) |
| `area-ci` | automatic: `area-ci (<area directory>)` | one entry per selected package area |
| `area-drift` | `Verify package area mapping` | the planner's areas match `sniff` |
| `ci-gate` | `ci-gate` | the required merge check |
| `publish-observations` | `Publish test observations` | publishes finished cells' proof |
| `ci-reporting` | `Report CI results (advisory)` | the run report; never blocks |
| `_area-ci.yml` `package-ci` | `Run package work` | calls `_package-ci.yml` for the area |
| `_area-ci.yml` `accepted-gaps` | `Publish accepted capability gaps` | posts neutral gap checks |
| `_area-ci.yml` `coverage-audit` | `Check required results` | the area's coverage audit |
| `_wsl-ci.yml` `wsl` | `Run guest tests` | runs a WSL2 cell inside the guest |

`ci-gate` keeps its identifier as its name because the `protect-your-bacon` ruleset requires a
check with exactly that name.

`preflight` runs once per runner (a *matrix* job). A fixed
name does not stop GitHub from adding the matrix value in parentheses, so a leg that runs reads
`Verify build prerequisites (ubuntu-latest)`. When the whole job is skipped, it shows only the
fixed name.

**`build (<producer>)` prepares archives; it runs no cell's tests.** Its one suite is Schematic's
fresh-output guard, and a leg may exist for that guard alone (see
[native build owners](#one-native-owner-compiles-every-tier-consumes)). The suffix is the build owner's
runner, not an execution environment. The `ubuntu-latest` owner's Linux archive is consumed by
both the Linux cell and the WSL2 guest, so `build (ubuntu-latest)` appears in a run that only
executes WSL2 tests. The name stays automatic because `runner_loss.py` reads it to attribute a
lost build runner.

#### Package jobs: the automatic suffix

A job in a called workflow renders as `<caller job name> / <called job name>`. A matrix job that
runs gets its row's values appended in key order: `<job id> (<values>)` with no declared name, and
`<declared name> (<values>)` with a fixed one. A skipped job shows only its declared name, or its
job id when it has none. A package job is three levels deep (four for WSL2), and every row carries
`package, gate, environment, runner`:

```text
area-ci (research) / Run package work / test (research, L1, ubuntu-latest, ubuntu-latest)
└─ area ─────────┘   └─ caller ─────┘   └─ job (package, gate, environment, runner) ────┘
```

The package matrix jobs (`check`, `test`, `lint`, and `wsl2` in `_package-ci.yml`), together with
`ci.yml`'s `area-ci` and `build`, deliberately declare **no `name:`**:

- a fixed `name:` keeps the suffix but replaces the job id (`test`, `check`, `lint`, `wsl2`,
  `build`) that `runner_loss.py` reads to tell which kind of job lost its runner. `area-ci` has
  no such reader; it keeps no name so the area's entry stays `area-ci (<area directory>)`, the
  spelling every earlier run used (a fixed name would still show the area, as
  `<name> (<area directory>)`);
- a `name:` built from `${{ matrix.… }}` is shown as raw expression text whenever the job is
  skipped, because GitHub never evaluates the matrix for a skipped job (63 such labels appeared
  in run 34638047631).

So the suffix keeps the stored values rather than plain words, and the runner appears twice for
native cells (`ubuntu-latest, ubuntu-latest`).

**Why there is no plain-words label in the suffix.** A natural fix would be one more row value,
such as `schematic-gen: run Level 1 tests on WSL2`, placed first so it leads the parentheses.
GitHub cuts every segment of a job name (each part between ` / `) at 100 characters, keeping 97
and adding `...`. A label repeats the package name, so a segment passes that limit and loses its
runner, and sometimes part of its environment. GitHub showed these two, cut exactly like this,
in a small test workflow run (42963148323):

```text
test (rendezvous-core: run Level 1 tests on Linux, rendezvous-core, L1, ubuntu-latest, ubuntu-lat...
Run WSL2 tests (schematic-gen: run Level 1 tests on WSL2, schematic-gen, L1, wsl2-ubuntu, windows...
```

In that run a 13-character package name was already cut under a fixed job name, and a
15-character one under the plain `test` id; package names in this repository run up to 27
characters. Without the label the longest possible segment is 75
characters (`test (unfolded-integration-helper, browser, windows-latest, windows-latest)`), so every
value stays visible. This is a GitHub limit, not a setting the workflows can change; the rows therefore
carry only the four identity values. Read the values with these tables:

| Gate value | Meaning |
|---|---|
| `L1` | Level 1 tests: in-process, or hermetic subprocess and filesystem tests |
| `L2` | Level 2 tests: tests that need a real terminal or pseudo-terminal |
| `browser` | tests that drive a headless browser |
| `lint` | Clippy and the package's lint suites |
| `check` | compilation of declared example and bench targets, and of unchanged dependents |

| Environment value | Meaning |
|---|---|
| `ubuntu-latest` | Linux |
| `macos-latest` | macOS |
| `windows-latest` | native Windows |
| `wsl2-ubuntu` | WSL2 (Windows Subsystem for Linux 2), an Ubuntu guest on a Windows runner |

A WSL2 cell's identity rides on the delegating `wsl2 (…)` segment, whose runner is the Windows
host, and the guest job's own name is the static `Run guest tests`. A nested area keeps its whole
repository-relative directory in the prefix.

The examples below are composed from the declared names; no production run has shown these exact
names yet. A small check workflow with the same nesting (run 42963148323) showed GitHub rendering
the same shapes, for example
`area-ci (claudine/rendezvous) / Run package work / test-auto-nolabel (rendezvous-core, L1, ubuntu-latest, ubuntu-latest)`
for an unnamed matrix job in a nested area, and `… / wsl2 (…) / Run guest tests` for a WSL2-style
delegation. The contract test `projected_full_names_compose_from_the_declared_names` builds
the same strings from the workflows, and `test_runner_loss.py` parses them back to their cells.

```text
area-ci (research) / Run package work / test (research, L1, ubuntu-latest, ubuntu-latest)
area-ci (research) / Run package work / test (research, L2, ubuntu-latest, ubuntu-latest)
area-ci (schematic) / Run package work / wsl2 (schematic-gen, L1, wsl2-ubuntu, windows-latest) / Run guest tests
area-ci (claudine/rendezvous) / Check required results
area-ci (claudine/rendezvous) / Publish accepted capability gaps
```

For comparison, a name **observed** in run 42491863852 (a scheduled nightly, before `ci.yml` lost
its schedule) before these names were introduced:
`area-ci (schematic) / package-ci / wsl2 (schematic-gen, L1, wsl2-ubuntu, windows-latest) / test (wsl2-ubuntu)`.

#### Accepted-gap checks

Each governed, unexpired gap is posted as one `neutral` check named in plain words:

```text
ACCEPTED GAP: <package>: <action> on <environment>
ACCEPTED GAP: darkmatter: run Level 2 tests on macOS
```

The action is `run Level 1 tests`, `run Level 2 tests`, `run browser tests`, `lint source`, or
`check compilation`; the environment is `Linux`, `macOS`, `Windows`, or `WSL2`.
`scripts/ci/publish_gaps.py` refuses an unknown gate or environment before it posts anything. The
area is in the check's summary, not its name.

#### What a skipped or neutral entry means

A skipped job proves nothing by itself; it only says GitHub did not run it. What decides a cell is
the plan and the area's `Check required results` audit. A skipped name never contains `${{`: it is
either a literal name or a bare job identifier.

| You see | Example | Why | Blocks? |
|---|---|---|---|
| skipped caller, no package jobs | `area-ci (tools) / Run package work` | the area has no executing cells: nothing selected, or every cell reused or a gap | no; the audit still judges the area |
| skipped bare job | `area-ci (research) / Run package work / test` | no row of that kind for the area | no |
| cell under "Reused results" in the area summary | the receipt's evidence ref, counts, duration, host | qualifying passing evidence already covers the cell | no |
| skipped `wsl2` on a pull request | `area-ci (biscuit-file) / Run package work / wsl2` | the event does not schedule WSL2; it is not a required cell for this run | no |
| neutral check | `ACCEPTED GAP: darkmatter: run browser tests on macOS` | governed, unexpired capability gap | no |
| failed, missing, or cancelled required work | a red producer, or the audit reporting `MISSING` or `completion-unproven` | the cell was required and is not proven | yes, through `ci-gate` |

```mermaid
flowchart LR
    Scope[Choose required work] --> Cell{each required cell}
    Scope -.->|environment not scheduled<br/>for this event| Deferred[deferred:<br/>not a required cell]
    Cell -->|qualifying evidence| Reuse[reused,<br/>linked in summary]
    Cell -->|governed gap| Gap[neutral<br/>ACCEPTED GAP check]
    Cell -->|otherwise| Run[Run package work]
    Reuse --> Audit[Check required results]
    Gap --> Audit
    Run --> Audit
    Run -->|failed or cancelled| Gate
    Audit -->|missing or unproven| Gate[ci-gate blocks]
    Audit -->|all proven| Pass[ci-gate passes]
```

#### The only code that reads names

Displayed names are not an identity API. Identity comes from each artifact's `manifest.jsonl` and
`status.json`. Two readers are grandfathered, and no new one may be added:

- `scripts/ci/runner_loss.py` attributes a lost runner to its cell. It reads the row
  parenthetical `<job> (<package>, <gate>, <environment>, <runner>)` from the last segment. When
  the last segment is `Run guest tests`, it takes the cell only from the enclosing
  `wsl2 (…)` segment and gives up if that segment is missing or malformed. It still accepts the
  older `package-ci`, `test (wsl2-ubuntu)`, and pre-row names, and reads `build (<producer>)`
  for archive owners.
- `scripts/ci/reuse_validation.py` (`AUDIT_JOB`, which `post_merge_report.py` also uses to find
  each area's slice) finds each area's audit job by its name, accepting both
  `Check required results` and the historical `coverage-audit`, so runs from before the rename
  still read.

Renaming a producer job, the guest job, or the audit job, or reordering a row's fields, therefore
changes what these readers parse; `test_runner_loss.py` derives its fixtures from the shipped
workflows, so such a change fails its suite.

### How the planner reads the workspace

The scope job runs `cargo metadata --no-deps --offline --format-version 1`. That lists the
workspace members, their declared dependencies, and their `[features]` tables, and it downloads
nothing: no registry index, no crate sources, no git checkouts, and no `Cargo.lock` rewrite. The
`resolve` section is `null`, and no planning code reads it. The planner needs only edges between
members (who must be rebuilt, which native libraries a package inherits, which directories feed a
build), so `member_dependency_graph` derives those edges from the member records using Cargo's
own feature-activation rules.

```mermaid
flowchart TD
    M["member records<br/>dependencies + features"] --> S["start: every member's default feature<br/>(unless an incoming request disabled defaults)"]
    S --> A{"feature enabled?"}
    A -->|"dep:k or k/g"| D["dependency k becomes active"]
    A -->|"k?/g"| W["request on k recorded<br/>(k still becomes active in Cargo's resolve)"]
    A -->|"plain name"| F["enable that feature in the same member"]
    D --> G["k/g: enable g in member k"]
    G --> A
    F --> A
    D --> E["edge member → k, kinds from active entries"]
```

Each rule, with the smallest example:

- **Defaults on, all platforms.** A member's `default` feature is enabled and `target = ...` on a
  dependency is ignored, so `[target.'cfg(windows)'.dependencies] b = { path = "../b" }` is an
  edge on every host. The graph is one platform-independent view, as the full resolve was.
- **Optional dependencies need an activator.** `b = { path = "../b", optional = true }` is an edge
  only when an enabled feature names it: `dep:b`, `b/x`, `b?/x`, or the implicit feature `b` (which
  `dep:b` anywhere in the same `[features]` table suppresses).
- **`k/g` turns `k` on and requests `g` in it.** `x = ["b/extra"]` activates `b` and enables
  `extra` in member `b`, which can activate `b`'s own optional dependencies in turn.
- **`k?/g` requests `g` only if `k` is otherwise active, but Cargo's resolve still reports the
  edge.** With `default = ["b?/extra"]`, `a → b` appears in `cargo metadata`, so it appears here;
  the difference from `k/g` is only that the requester's same-named feature `b` stays off.
- **Kinds are a union over active entries.** A dev entry beside an inactive optional normal entry
  yields a `dev` edge only; two active entries yield both kinds.
- **A member without `default` is valid; `default-features = false` is honored per entry,** but a
  member's own `default` still applies when another member depends on it with defaults.
- **Matching is by manifest directory, never by name.** Paths go through one host-native
  `normcase(realpath(...))`, so Windows spelling and macOS `/var` symlinks compare correctly. A
  registry dependency that shares a member's name is not an edge.

Anything the planner cannot interpret stops with an error naming the package and entry: an
unknown feature, `dep:k` or `k/g` naming no dependency, a missing or wrongly typed field, two
members sharing a directory, or a path dependency that matches no member. It never defaults a
field.

**Local packages outside the workspace.** A path dependency that is not a member (for example an
excluded package) is read from its own `Cargo.toml`, because its feature requests can switch on
optional member dependencies. It never appears in results: no node, no native union, no input
directory, and no bridged `a → outside → b` edge. Its dev dependencies are ignored, and
`workspace = true` entries inherit from the nearest workspace root.

**Unsupported: replacements.** `[patch]` or `[replace]` in the root manifest, or in a
`.cargo/config(.toml)` from the root upward or under `CARGO_HOME`, that names a member or points
at a member directory makes the planner stop with an error; the derived graph would no longer
match Cargo's resolve.

**The toolchain is still required.** `cargo metadata` runs through the pinned toolchain
(`rustup show`) and the prebuilt helper, exactly as before. Only the registry is no longer needed.

**Checking the graph against Cargo.** Small all-local workspaces in the `ci-planner` L1 suite
(`ci-planner/lib/tests/l1/discovery.rs`) are each compared with Cargo's full resolve using
`--offline`, an empty temporary `CARGO_HOME`, and no compile.
The real workspace is not compared on every push. The local command that compared it ran the
retired Python planner's suite, and no replacement exists yet, so a manifest change that makes
the planner's graph and Cargo's resolve diverge is not caught automatically.

### What the planner decides

The planner (`ci-planner`) turns one request into the resolved plan: which
**cells** (one package, one environment, one gate such as `lint`, `check`, or `L1`) must run,
which may reuse earlier evidence, and how they are dispatched. The hook, `just ci-local`,
`just ci-seed`, `just cross-check`, the CI scope and promotion jobs, and the release workflow all
take their work from that plan; none of them decides scope on its own. A request is the change
(three path lists, or `--all`), the event, and any proof or anchors the caller holds.

The rules below are the planner's contract. Any change to the planner, and any reimplementation
of it, must produce the same plan for the same request.

| Concern | Rule | What you see in the plan |
| --- | --- | --- |
| Event scheduling | Only environments the event schedules own cells. A pull request plans Linux and macOS; a push to `main` or a manual run plans all four; the `ci:all-os` label (`--all-environments`) plans all four for a pull request. An environment kept only to build archives for another owns no cells. A caller's event name is not proof that its work passed. | `environments`, `deferred_environments`, `proven_environments`, `producing_environments` |
| Changed inputs | A changed file selects the package that owns it as source, a package whose shipped code embeds it, and, narrowed to exactly those tests, a package whose tests read it ([details](../cicd/test-inputs.md)). A registered maintenance script selects only its registered checks, as checks-only cells of its owner ([below](#maintenance-checks-from-a-changed-script-to-proof)). A manifest, the lockfile, a document, or a Just recipe is never a blanket trigger for the workspace. Files under the internal `prompts/` folders select nothing. | `packages[].selection_reason`, `change_inventory`, `cells[].companions_only` |
| Dependencies | An unchanged package that depends directly on a changed one is reported by name and compiled inside the changed package's `check` cell on Linux, macOS, and Windows. It gets no cells and no area of its own, and that check never reuses package-only evidence. Ordinary dependencies and transitive dependents are not selected. | `reverse_dependencies`, a `check` cell's `dependents` and `reusable: false` |
| Compile and test coverage | Declared target kinds, features, L2 backends, companion suites, and native prerequisites decide each cell's work. Every executing test cell that runs Cargo tests names one build, compiled by its native producer; a checks-only cell names none. A passing L1 can satisfy a `check` cell on the same environment, but never the reverse. A reused cell stays in the plan with its proof. | `cells[].target_kinds`, `compile_coverage_from`, `builds`, `accepted_evidence` |
| Post-merge coverage | Each scheduled environment is planned from the diff since its own certified anchor, or in full when it has none. A changed coverage contract selects the cell again, and a qualifying failure or conflict reopens an inherited cell. | `coverage_anchors`, `required_cells`, `inherited_cells`, `reopened_cells` |
| Gaps and skips | A governed capability gap is its own state, never a pass. The plan snapshots the skip baseline it was evaluated against. A missing report is still missing proof, even when a skip approval names the test. | `policy_gaps`, `skip_policy` |
| Constraints | A host's execution bans apply after evidence, to work it still owes. They are never published as shared scheduling policy. | `prohibited_cells` |
| Release readiness | The named candidates are checked for release eligibility and planned on all four environments, with lint and `check` on Linux, macOS, and Windows. Release authorization verifies its own evidence. A pull request or post-merge plan with a trusted release comparison records the release guard's verdict. | `release_scope`, `release_comparison` |
| Dispatch | Rows, build owners, preflight runners, the job estimate, and the legacy `scope.json` outputs are all derived from the same plan. An area may dispatch at most 256 rows, an area's row document at most 16 KiB, and all row documents together at most 512 KiB. An invalid plan is refused before any runnable output is written. | `rows`, `preflight_os`, `job_estimate` |

For example, take a library `alpha-core` with no example or bench target and its unchanged
consumer `beta-app`, and change only `alpha/lib/src/lib.rs`:

- On a pull request, the plan has `alpha-core`'s lint, L1, and `check` on Linux and macOS; each `check` cell's
  `dependents` is `["beta-app"]`. `beta-app` has no cell of its own.
- On the push that lands it, with the pull request's run as proof, Linux and macOS move to
  `proven_environments`. Windows runs lint, `check`, and L1, WSL2 runs L1, and Linux appears only in
  `producing_environments` as WSL2's archive producer. No Linux `check` cell is planned, because
  Linux owns no cells on that push.

#### Maintenance checks: from a changed script to proof

A shell script inside a package directory is that package's source, so editing it would select the
package's Clippy, Rust tests, and companion suites even though none of them runs the script. A
script registered as a **maintenance script** selects its own checks instead. `scripts/sweep.sh`
is the one registered today: its owner is `repo-deps`, its lint check is `bash -n` on
`ubuntu-latest`, and its L1 check runs each registered fixture case in its own process on `ubuntu-latest`,
`macos-latest`, and `wsl2-ubuntu`. How to register a script, and the exact trigger, deletion,
result, and evidence rules, are in
[registered maintenance scripts](../cicd/test-inputs.md#registered-maintenance-scripts).

```mermaid
flowchart TD
    change["changed path<br/>scripts/sweep.sh"] --> reg{"exact trigger of a registration<br/>its owner claims?"}
    reg -->|no| ordinary["ordinary ownership:<br/>the directory owner's full gates"]
    reg -->|yes| cells["checks-only cells of the owner,<br/>one per registered environment<br/>the event schedules"]
    cells --> runner["runner writes companions-expected.json,<br/>runs each planned case,<br/>writes companions.json"]
    runner --> complete{"every planned case<br/>reported pass?"}
    complete -->|no| fail["no completion record:<br/>the producer fails"]
    complete -->|yes| record["completion record citing<br/>companions/{gate}/{package}/companions.json"]
    record --> evidence["evidence for that environment only,<br/>bound to the checks' input files"]
    evidence --> coverage["coverage anchor component<br/>for that environment"]
```

What the plan holds for a change to `scripts/sweep.sh` alone:

| Event | Cells | Builds |
|---|---|---|
| pull request | `repo-deps` lint on Linux (`bash -n`), L1 on Linux and macOS (every registered case on each), all checks-only | none |
| push to `main` | the same plus L1 on WSL2 | none |

A checks-only cell (`companions_only: true`) carries no build, Clippy, nextest, or target kinds,
so its hosted row installs no Rust toolchain. When the owner is selected for its own work, such as
a change to `scripts/lib.rs`, it keeps its full gates and the checks are attached to the same
cells, so each `{package, environment, gate}` is still one cell. Where the owner's Cargo tests are
a governed capability gap (`repo-deps` on WSL2), its L1 cell there is checks-only and carries
`cargo_gap`, so the Bash cases still run.

A Bash result proves only the environment it ran in: a WSL2 run proves the WSL2 cell, and a macOS
run never stands in for Linux. A checks-only result never supplies compile
coverage. For post-merge certification, the checks are a separate coverage component of the
owner's cell, whose digest covers the content of every file the checks are bound to, so editing
the script reopens that component alone. A pull request reuses a cell with attached checks only when
the saved result records those checks at the same inputs; a Rust-only result from the same commit is
refused. The reused result then answers for the checks, which reports show as `reused`. If the owner's Rust coverage is not yet certified on that
environment, its full gate is planned as well.

#### Check a planner change against the frozen corpus

`ci-planner/tests/fixtures/reference/` holds real pushes and focused synthetic requests, each with
everything the planner read: the files and directory listings it observed, the `cargo metadata`
output, every Git and build-key subprocess with its answer, the fixed answers of the evidence
verifier and release guard, its argv and argument files, and the policy date. Each case also holds
the plan and stdout the planner produced. The cases were recorded from the retired Python planner,
and the Rust planner must reproduce them byte for byte. Replaying a case needs no network, no
Cargo metadata, and no Git history:

```sh
just reference-replay    # from ci-planner/
```

The replay fails on any case whose exit status, error, stdout, or plan differs, and on any read or
subprocess the case did not record. The capture tools ran the Python planner, so the corpus can no
longer be recaptured from a current checkout; a planner change that moves a plan on purpose must
explain the difference and amend the replay
([the corpus README](../../ci-planner/tests/fixtures/reference/README.md) lists the cases and the
amendments).

#### Published selections

The planner is the Rust library and command `ci-planner` and `ci-planner-cli`. The hook links the
library and plans in process; local tools build the command from the checkout; hosted CI installs a
pinned, checksummed release asset. A calculated selection, the plan before evidence and local bans
are applied, can be published and reused by another caller for exactly the same request:

- The selection is stored at `rb/plans/sha256/{digest}` in the evidence bucket. A lookup record at
  `rb/plans/context/sha256/{context-digest}.json` names it for one complete planning context:
  repository, integration ref, base, head, tree, the full change inventory, event and overrides,
  any proof that removed environments, the planner and policy identity, the effective approvals,
  and the plan and build-key versions.
- `ci.yml` looks none up. It reads the [list of the commit](#one-list-of-tests-per-commit), which
  is found by commit ID alone, and shares no selection of its own.
- Only protected ingestion writes selections and lookup records, from a selection-only
  `evidence/inbox/{id}` submission or an older run's artifact. Two publishers that disagree leave the first record in
  place and an immutable conflict marker at `rb/plans/conflicts/sha256/{context-digest}.json`,
  which disables reuse for that context.
- A missing, invalid, stale, or conflicting candidate costs a recalculation; it never removes work.
  An invalid request fails the scope job before dispatch.
- Nothing reads or writes the old scope receipt, `refs/notes/ci-local/scope`; the ref is
  historical.

```mermaid
flowchart TD
    Request[Request and complete planning context] --> Lookup{Valid published selection?}
    Lookup -->|yes| Load[Load the stored selection]
    Lookup -->|no, or unavailable| Select[Calculate the selection]
    Load --> Verify[Verify current evidence for every selected cell]
    Select --> Verify
    Verify --> Apply[Apply verified decisions, then local bans on a host]
    Apply --> Project[Validate the final plan and derive dispatch outputs]
    Select -.->|trusted committed selection| Publish[Submit for protected publication]
```

The hosted install is not yet live: no planner release has been published, so no pin is committed,
and the jobs that install the planner fail at that step until the first release is pinned. Miss
reasons, conflict repair, sweeping, hook modes, and pin updates and recovery are in
[Operating the CI planner](../../ci-planner/docs/operations.md); the commands are in
[plan reuse](../../ci-planner/docs/plan-reuse.md).

### One native owner compiles, every tier consumes

Every executing L1, L2, and browser cell names exactly one **build record** in the resolved plan,
and one job compiles it. `ci.yml`'s `build` job is a `fail-fast: false` matrix over the plan's own
owner projection — one leg per producer environment — that installs the union of build prerequisites, produces
each package’s Nextest archive in a shared target tree with its manifest and declared sidecars, includes the verifier, and
uploads `build-<package>-<producer>-<key>` with run-scoped retention.

#### Each archive is uploaded, then released, before the next is built

An owner leg builds many archives, and on the Ubuntu owner they used to accumulate on disk until
the end of the job. Now the owner publishes **incrementally**: it builds one record, uploads it,
deletes that record's archive, and only then builds the next one. The shared Cargo target
directory is kept throughout, so a dependency compiled for one record is reused by the next.

```mermaid
flowchart TD
    S[next record, in package then key order] --> P["produce-owner.sh --key (PRODUCE_MODE=record)"]
    P --> U[upload build-&lt;package&gt;-&lt;producer&gt;-&lt;key&gt;]
    U -->|upload succeeded| L[write publication-ledger.json]
    L --> D[delete that archive and its copied sidecars]
    U -->|upload failed| K[keep the payload; publish a failure status at the upload stage]
    D --> T[upload build-status-…]
    K --> T
    T --> S
    S -->|no records left| F["always-run finalizer: statuses for records never reached, owner measurement"]
```

The pieces, for a reader changing them:

- **The coordinator** is `scripts/ci/artifacts/produce.cjs`. It runs inside the job's
  `actions/github-script` step because GitHub hands the artifact-upload credentials only to
  JavaScript actions, not to shell steps. It starts `scripts/ci/produce-owner.sh --key <key>`
  once per record with `PRODUCE_MODE=record` and `CI_BUILD_OUT` naming the output directory, and
  waits for that record's upload before starting the next. A failed record or upload is
  remembered and the remaining records are still built.
- **`produce-owner.sh` without `PRODUCE_MODE`** keeps its local behavior: one `ci-build produce`
  over every record, nothing uploaded. Any other `PRODUCE_MODE` value is refused with exit 2.
- **The publication ledger**, `<out>/publication-ledger.json`, records the archive upload and the
  status upload of each record separately. It is written atomically (temporary file, then rename)
  after each successful upload and before anything is deleted. Artifact names cannot be reused
  within a run, so nothing the ledger holds is uploaded again: if only a status upload failed, a
  later attempt retries the status and never the archive.
- **Deletion** removes only the uploaded archive and its `<artifact>-sidecars` directory, and only
  when the path is inside the output directory and is not reached through a symbolic link.
  Manifests, statuses, the verifier copy, counters, and the shared target directory are never
  deleted. A payload whose upload failed is kept.
- **The finalizer** is the `always()` step "Publish package builds and statuses". It uploads only
  what the ledger says is still outstanding, writes a `failure` status (`cancelled` when the job
  was cancelled) at the `produce` stage for each record the coordinator never reached, and
  publishes the owner's compiler-work total (see below). It does not hide a failed schematic
  guard: the job still fails.

Archives were chosen because they were the only removable storage measured when a
full-workspace owner plan was replayed with CI's own steps: no cached target entry existed for the
cache step to restore, and `ci-build produce` had already released its inventory scratch. The cache step and the shared target directory are unchanged. Whether
incremental publication keeps a full-workspace Ubuntu owner inside its disk is not yet confirmed
by a hosted run; the [storage samples](#storage-samples) below are where that evidence appears.

With `measure-compiler-work: true`, each `build-…` artifact carries an `<artifact>.compiler-work.json` holding
that record's counts alone. The owner's total — records requested and measured, compiler
invocations and time, and owner wall time — is final only after every record has run, so the
finalizer uploads it once as a separate artifact, `compiler-work-owner-<producer>`
(`owner-compiler-work.json`), and only when at least one record was measured.

Some owners also run `schematic-gen`'s fresh-output guard
(`just -f schematic/justfile test-fresh-output`). Those slow L1 tests generate and compile client
crates with child Cargo processes, so they run on the owner rather than archive consumers.
The consumers' normal L1 filter excludes them from both execution and expected-test listings,
so no reused test result can stand in for them.

Which owners run the guard is decided before evidence is applied. Each row in `build_owners`
carries `fresh_output_guard: true` when the plan would compile `schematic-gen` for an environment
that producer serves, even if every `schematic-gen` test there was then reused and its archive
dropped. A plan that does not state its guard selection (generations 12 and 10, and the historical 7 and 8) selects every
producer that serves an environment with a `schematic-gen` test cell, whatever that cell's state.
That gives three kinds of owner:

| owner row | what the `build (<producer>)` leg does |
|---|---|
| records, no guard | sets up, builds the producer tool, produces and publishes its archives |
| records and guard | the same, with one guard run before the first archive is produced |
| guard only (`builds: []`) | checkout, plan download, native prerequisites, toolchain, cache restore, nextest, the offline `cargo fetch` and the guard, the report upload; no archive transport, producer tool, production, publication, or cache save |

For example, a pull request that changes `schematic/gen/src/lib.rs` and reuses passing macOS
tests for every selected package has no macOS archive to build, yet still runs
`build (macos-latest)` for the guard alone. A guard-only owner adds one job to `job_estimate` and
its runner to `preflight_os`, because no cell stands for it.

Whenever the guard runs, its JUnit report is uploaded as `fresh-output-schematic-gen-<producer>`,
pass or fail. A failed guard skips production and fails the `build` job, which `ci-gate` folds.
The guard is never test credit: it creates no cell and no completion record.

#### Storage samples

The Ubuntu owner also records **storage samples**, because that is the owner whose disk fills.
`scripts/ci/storage_sample.py` appends one JSON line to `$RUNNER_TEMP/build-diagnostics/storage.jsonl`
before and after the cache restore, before and after the fresh-output guard, at the start of
production and after every record attempt (success, compile failure, or preflight refusal), and
before and after publication. The job uploads the file as `build-diagnostics-<producer>` even when
an earlier step failed. Each line keeps its measurements apart and never adds them up:

| Field | What it measures |
| ----- | ---------------- |
| `locations` | free bytes and free inodes for the target, archive-output, and temp filesystems; a missing directory is measured at its nearest existing parent |
| `shared_filesystem` | whether two of those locations are on the same device |
| `categories` | allocated bytes of `target`, retained archives and sidecars, inventory scratch, other output metadata, and the guard's `target/schematic-fresh-output` (marked as overlapping `target`) |
| `restore` | after the cache restore only: which restored target entries are profile directories no planned identity uses (`obsolete`), which are `live`, and which are `unknown` |

A measurement that could not be taken reads `{"unavailable": "<reason>"}`, never zero. The
samples are boundary observations, not the peak reached while linking or compressing in between,
and a sampler failure never changes a record's status or the job's result. Other owners and local
`ci-build produce` runs take no samples.

A consumer downloads that artifact, runs `ci-build verify` — plan key, realized digest, source
identity, producer/execution compatibility, archive and sidecar checksums, expected binaries, and
the host's own runtime ABI and observed external library identities — before tests run. Inventory and
runtime inspection extract the verified archive; the consumer then runs the canonical tier recipe
in archive mode. A library the archive itself ships is never an external library, even when a
binary names it by its path on the producer: a macOS workspace `dylib`, for example, is linked by
an absolute install name inside the producer's `target/`, and counts as bundled because a shipped
payload declares that install name. An external library that does not resolve is refused. A rejection is a stable infrastructure verdict that stops the cell; nothing
compiles a replacement, and a consumer that finds no build record for its cell refuses rather than
compiling in place. Linux and WSL2 share one Linux archive and publish two separate result cells;
native Windows and WSL2 are structurally incompatible and can never pair. Clippy and the
check-only example/bench targets stay their own compile configurations, in their own jobs, with
their own caches.

The verifier a consumer just ran is also exported as the **key helper**. The Rust planner itself
computes build keys in-process with `biscuit-hash` and runs no helper; `ci-build key` remains the
command-line contract for the same keys. Once verification succeeds,
`_ci_build_verify` reports `key_helper=<build>/tools/ci-build[.exe]`, and the `gate` step exports it
as `BISCUIT_CI_BUILD_BIN` before the recipe runs; an empty value stops the cell. The `expected`
step gets no binding, and the helper runs with compiler-wrapper mode removed (`BISCUIT_CI_BUILD_WRAP`
unset, `RUSTC_WRAPPER` empty). A `requires-toolchain` suite that runs the planner avoids the helper
build but keeps its intentional Cargo calls. `just cross-check` binds the same variable for Unix and
Windows archive hosts.

```sh
: "${ARCHIVE_KEY_HELPER:?verification did not report the ci-build key helper}"
export BISCUIT_CI_BUILD_BIN="$ARCHIVE_KEY_HELPER"   # then: just _test ...
```

```mermaid
flowchart LR
    V[ci-build verify] -->|succeeds| O[key_helper output]
    O --> E[export BISCUIT_CI_BUILD_BIN]
    E --> P[planner runs the shipped verifier]
```

A build record is **plumbing, never a result cell**: no `{package, environment, tier}` identity, no
JUnit, no baseline entry. Every owner publishes `build-status-<package>-<producer>-<key>` for each
of its records, whatever the outcome.

#### A consumer checks its build's status before downloading the archive

Before a consumer downloads its archive, it downloads that record's build status and runs
`scripts/ci/build_status.py`. On native cells this happens only when the cell consumes an archive;
the WSL2 job does it on the Windows host, before any guest is provisioned. Only the status
download may fail without failing the step; the check that follows decides.

| Status found | Consumer outcome |
| ------------ | ---------------- |
| valid, matching, `success` | continue to the archive download and `ci-build verify` |
| `failure` or `cancelled` | stop: `not run: producer failed: build <key> for <package> on <producer> concluded <result> at the <stage> stage` |
| none published | stop: `not run: producer outcome unknown: …`, naming the owner job that should have published it |
| malformed, wrong identity, unknown result | stop, naming the file and the field at fault |

A successful status whose archive is then missing is an artifact-publication failure, not a test
result. Nothing compiles a replacement and no completion record is written, so the area's coverage
audit reports the cell as `MISSING`, which blocks. In the area's rollup, a cell with no results
reads `not run: producer failed; build <key> (<package> on <producer>) concluded …`, followed by
the result, stage, realized digest, and detail; a cell that did run tests keeps its own result and adds `producer failed;
build …` as context. An absent status never makes the rollup infer a compilation failure: when an
owner's runner was lost, `runner_loss.py` synthesizes a status from the plan whose detail says the
per-record production and publication outcome is unknown. Unaffected areas and environments
proceed.

Seven stages are reported separately — producer queue, compile+archive, and upload; consumer
download, verify, extract, and execute — so no transfer or setup cost hides inside test time. Each
executing cell displays the planned key, realized digest, and producer it ran, under **Build
provenance** in its area's summary. See
[.github/ci/README.md](../../.github/ci/README.md#what-each-stage-cost).

### Each area audits its planned coverage

**Each producer proves its own cell first.** A test job lists its expected tests on its own
target before the gate (`just _expected_manifest`, after provisioning, because listing runs the
binaries); after the gate, `scripts/ci/completion.py` compares that listing with the job's reports
as identities, not counts, and writes a completion record only when they agree. The job uploads it
as `completion-<package>-<gate>-<environment>`, and a failed upload fails the job. Check and lint
jobs write one too. A cell carrying [maintenance checks](#maintenance-checks-from-a-changed-script-to-proof)
is held to their case listing as well: every planned case must report `pass`, and a checks-only cell,
which runs no nextest, is judged on that listing alone. A missing or malformed report, an absent expected test, an unexpected or
duplicate identity, an unapproved skip, a failed companion suite, or an unproven required backend
leaves no record.

`_area-ci.yml`'s `coverage-audit` job runs `if: always()` behind that area's producers and always
renders `ci-rollup rollup --area`. It runs `ci-rollup verdict --area --producers <result>` when
the area's producer call succeeded **or was skipped**. Producer failures already reach `ci-gate`;
the audit therefore creates no second red check for the same failure. A skipped call is how an
all-reused or gap-only area is still judged, and over executing cells it blocks as
`producers-skipped`. When it enforces, it fails closed on missing or unscheduled evidence, an
executing cell without a valid completion record (`completion-unproven`), a record for a cell the
plan did not execute (`completion-unplanned`), invalid governed gaps, and exact-skip violations on
legacy cells (reused, or rolled up without a plan), scoped to that area alone. It recomputes no expected test and no skip for
an executing cell: that cell's producer already did. It also narrows runner-loss attribution to its
own packages. `ci-rollup summarize --results <slice>…` folds
the slices into one view and applies no policy at all.

The rollup step also writes `coverage-proof.json` beside the slice, before the verdict runs, so a
slice whose verdict fails still says which cells it proved. Each plan cell of the area gets one
disposition from the verdict's own rules — `proven`, `proven-narrowed` (a test cell narrowed by
`test_filter`, which never proves the whole tier), `failed`, `missing`, `accepted-gap`,
`skipped-excused`, `nothing-to-run`, or `unproved` — with the rule codes behind it, and findings no
cell owns (an unplanned completion record, an unreadable baseline) land in `global_findings`, which
invalidates the slice. A known failure, whether from the legacy decision or a `blocking_evidence`
failure, rolls up as `FAIL` and owes no completion record. The proof is uploaded with the slice
(`ci-results-<slug>`, or `ci-results-<slug>-<attempt>` with a `binding.json` on a push or
re-check); the field contract is in
[`.github/ci/schemas/README.md`](../../.github/ci/schemas/README.md#coverage-proof).

The audit downloads current-attempt reports through the in-run artifact service. On rerun attempts
only, it overlays run-wide artifacts for its own packages plus shared build statuses. Restricting
that REST overlay avoids downloading every area's reports once per area. Both downloads go through
the shared action described in [download artifacts by pattern](#download-artifacts-by-pattern), so
a status that is the only match still reaches the binding check, runner-loss attribution, and the
rollup. Runner-loss attribution
likewise requests annotations only for the area's producers and build jobs. Its API helper waits
up to 15 minutes per call for rate limits; `ci-infra-retry.yml` has a 25-minute timeout and retries
once only when the first attempt's producer failures were all classified as lost runners. A pull
request, or a dispatch whose `Admit CI request` job shows its `mode-full` step succeeded, reruns
its failed jobs. A push to `main` or a main re-check reruns its original admission job (and so
everything after it), and only while the head that run admitted is still `main`'s tip, read just
before the rerun is requested. A stale head, missing mode evidence, or an admission that cannot be
verified is not retried: the next push or re-check carries the unproved coverage forward (see
[recover a superseded or lost attempt](#recover-a-superseded-or-lost-attempt)).

An area whose every cell is reused **still fans out**, so its local-origin results are still
reported somewhere. `scheduled_areas` is derived from each package's declared gates rather than
its executing cells, and the audit reads its package membership from the plan rather than from
the rows, which is what gets this right.

### Download artifacts by pattern

The audit, the run report (`ci-reporting`), and the run record each read every artifact whose name
matches a pattern, such as `status-*`, and find each one by its directory name:
`ci-artifacts/status-alpha-L1-ubuntu-latest/status.json`. GitHub's `actions/download-artifact` does
not always make that directory. When exactly one artifact matches, it extracts that artifact's
files straight into the destination, so a one-area run's only result slice, or an early failed
producer's only status, would read as never published.

So a workflow never downloads by `pattern:` with `actions/download-artifact` directly. It uses the
repository's composite action, which puts zero, one, or many matches in `<path>/<artifact-name>/`:

```yaml
# The current attempt's artifacts. `key` must be unique to this call in the run.
- uses: ./.github/actions/download-artifacts
  with:
    pattern: '{ci-results-*,build-status-*}'
    path: record-inputs/artifacts
    key: record

# Every attempt's newest artifact of each name; the job needs `actions: read`.
- uses: ./.github/actions/download-artifacts
  with:
    pattern: '{ci-results-*,build-status-*}'
    path: record-inputs/artifacts
    run-wide: "true"
```

The current-attempt form first uploads a small **anchor** artifact,
`ci-download-anchor-<key>-<attempt>`, kept for one day, and adds its name to the pattern. With the
anchor matched, the real matches are never alone and each gets its own directory; with
no real match the anchor is alone, and that is how zero matches is recognized. GitHub's listing can
miss an artifact uploaded a second earlier. When the anchor itself is missing, the action discards
the download, waits 20 seconds, and downloads once more. After that, a layout that
matches neither shape fails the step rather than guessing a name. The run-wide form lists the run's
artifacts through the REST API, as `download-artifact` does with `run-id`, keeps the newest of each
name, checks each archive's SHA-256 digest, and extracts it into its directory. That listing reads
pages of 100 until it holds the `total_count` GitHub reports, up to 10,000 artifacts; a full-scope
run uploads at least 1,144 (four from each of its 286 executing L1 cells), so the cap leaves room for
several reruns. A listing that stops short of its count, or a count above the cap, fails the step
rather than downloading from a partial listing. Both are
implemented by `scripts/ci/artifact_dirs.py`. The one direct pattern download left is a
distribution run's target download, which always matches every target of the package (at least
four); `ci_workflow_contracts` fails on any other.

### Governed policy gaps

A tier a package owns tests for that an environment cannot host is governed once, in
`environments.json`, as a capability object carrying `available: false` plus `reason`, `owner`,
`expiry`, and optionally `closes` — the tracked work that ends the gap. Such a cell is an
**`ACCEPTED GAP`**: a distinct machine-readable state, decided by the planner before the run and
never inferred from a GitHub cancellation conclusion. It is neither a pass nor a test failure and
does not block; the rollup renders its owner, expiry, policy entry, `closes` link, and revocation
instructions where a reader sees the cell. An absent, incomplete, or expired acceptance is a
blocking `POLICY GAP` instead, and a real failure outranks an accepted gap.

The gap is also visible **immediately**, before any producer runs: `_area-ci.yml`'s `accepted-gaps`
job waits on nothing, reads the plan the scope job uploaded, and runs `scripts/ci/publish_gaps.py`,
which creates one `neutral` check run per accepted-gap cell on the pull request head.
The check's name identifies the cell; its title and summary carry
the `ACCEPTED GAP` marker, owner, expiry, and reason; its text carries the revoke instructions and
the `closes` work; `details_url` links the policy entry. `neutral` leaves the PR clean and never
alters the run's conclusion — `cancelled` keeps its one meaning, interruption — and the tool
refuses an ungoverned or expired cell rather than publish it as harmless. That job is the only
one holding `checks: write`; `ci.yml`'s `area-ci` carries the grant as a cap and `package-ci` and
`coverage-audit` declares a read-only set of its own.

### The merge gate

`ci.yml`'s `ci-gate` job is the single required check: a **policy-free fold**. It `needs` every
blocking top-level job, runs `if: always()`, and passes only when each `needs.*.result` is
`success` or `skipped` — an unselected area's job is skipped and must not block, while `failure`
and `cancelled` do. It reads no plan, policy, baseline, or artifact; a `MISSING` cell is caught by
its area's own coverage audit. `continue-on-error` hides a failure from the fold, so
exactly one top-level job (`ci.yml`'s advisory `ci-reporting`) carries it.

Test, lint, and compile steps fail their producer jobs visibly. Their
`always()` status steps still publish package/environment/tier evidence for the
coverage audit, and every matrix uses `fail-fast: false`, so one failure does not
cancel the remaining cells that lack qualifying local evidence. `ci-baseline.toml`
is a skip budget only; failures cannot be pardoned downstream after the
producer has truthfully reached the gate. An approval excuses only an *observed* `<skipped/>`:
an expected test that reported nothing fails its cell as `completion-test-missing` whatever the
baseline says. The earlier reading, under which an expected-but-unreported test counted as a
skip, was removed deliberately — an observed skip is a
decision, silence is a lost test.
The `protect-your-bacon` ruleset (id 19747338) has required `ci-gate` since 2026-09-13. It named
`ci-verdict` until then, and because that job no longer existed in `ci.yml`, every pull request sat
on a `ci-verdict — Expected` check that could never arrive. The admin `pull_request` bypass actor
on that ruleset was left untouched by the swap.

`ci-results.json` and the skip-only baseline are independently versioned: the result document is
at `schema_version: 5` and the baseline at 3. Identity is
still `{package, environment, tier}`; each cell also carries its derived `area`, its `origin`
(`ci`, `local`, `prior-local`, or `none`), the `evidence` behind a reused result, its measured
`duration_s`, and the `target_kinds` and `compile_coverage_from` the plan assigned it. Version 4
made `counts` optional alongside `duration_s`, so a cell nobody measured omits the field rather
than reporting a zero that reads as a suite which found nothing. Version 5 adds `completion` to
every cell the plan executed and `unplanned_completions` to the document. The
document carries `accepted_evidence`, one entry per reused cell — the same set accepted for
*scheduling*, so the scheduler and the report cannot disagree. A document from an earlier
generation is refused by its version, before any cell is interpreted, with the migration that
applies named; the fix is to re-run the rollup that produced it.

### Permission-change report

**What it protects.** Darkmatter and Claudine read a repository's committed
`permissions` (in `.darkmatter.yaml`, or `.claudine/config.yaml`) and let it
pre-approve file reads, shell commands, and network access. A committed change
that grants more is therefore a change in what tools on every clone may do
without asking. `darkmatter/docs/topics/configuration.md` ("The
cloned-repository risk") explains the risk; this section is how this
repository's CI makes sure whoever merges such a change knows it does so.

**What a developer sees.** Most pull requests change no committed
permission: `permission-scope` (shown as "Report permission changes")
finishes in seconds and posts nothing. A change to the check's own files
(`ci.yml`, its scripts, its template) is ordinary code review and is not a
permission change either. A pull request that **does** change what the
resolved permissions allow gets one comment, which says definitively whether
the change **widens** or **narrows** them and lists every entry that changed,
in words:

```markdown
_This pull request **widens** what Darkmatter and Claudine may do without
asking, during composition, on every clone of this repository._

(what the three settings govern, and that they are not an AI agent's permissions)

## Changes

### `.darkmatter.yaml`

#### Shell commands

Before this change there were **12** shell rules.

Added:

- Commands **starting with** `git status` will run without asking
- The `make tidy` command (exact command, no variation) will run without asking

Removed, so these will now ask first:

- Commands **starting with** `ls`

#### Network

- Changed from **no URLs** to **every URL** fetched without asking

## When this takes effect

For anyone who checks out a commit that contains it: …
```

Only when a changed default schema cannot be read by the base commit's code
does the comment say the permissions **could not be fully compared**, and it
names that file.

Nothing waits for an approval: the merge is the decision, made with the
comment in view. The comment is rewritten on every push, so it always describes
the newest commit; when a later push leaves the permissions unchanged, it says
so instead of disappearing. A pull request from a fork cannot be commented on
with the run's token, so its report stays on the run's summary page.

**How the comment is made.** The message is a Darkmatter document,
`.github/ci/permission-report.md`. `scripts/ci/permission_scope.py decide`
turns the checker's before-and-after policies into the template's `report`
data (each entry it changed, by kind), and
`darkmatter/lib/examples/permission_widening.rs --render` composes the
template with that data. Every value taken from the repository is passed as
a [literal token](../../darkmatter/docs/inline/interpolation.md#literal-tokens),
so a rule such as `template git add {{ string }}` is shown verbatim and never
read as template syntax, and any composition warning fails the job rather
than posting a broken comment. To change the wording, edit the template; to
add a value, add it to `decide`'s data and the template's `$schema`.

```mermaid
flowchart TD
    A[pull request or push] --> B{permission input changed?<br/>trusted path check}
    B -- no --> S[nothing to report]
    B -- yes --> C[build the BASE commit's checker<br/>compare base and head as Git objects]
    B -- base has no checker --> U[comment: not compared, read the policy files]
    C -- error --> F[permission-scope fails: ci-gate blocks]
    C -- no resolved permission changed --> S
    C -- widens, narrows, or unreadable default --> D[decide: report data]
    D --> R[Darkmatter composes the BASE commit's template]
    R --> W[one comment on the pull request]
    U --> G[reviewer decides at merge]
    W --> G
```

**What counts as widening.** The checker (`darkmatter::config::widening`,
run as `darkmatter/lib/examples/permission_widening.rs`) resolves each policy
file in both commits, follows a `permissions` reference to its target in that
same commit, and fills in the shipped defaults. It flags these as possible
widening (the report itself is built from the resolved before-and-after
entries, and a change to the check's own inputs is not reported on the pull
request):

| change | example |
|---|---|
| a new `file-read` or `shell-commands` entry | `prefix git` → `prefix gh` (a rewrite is a new entry) |
| a removed `!` exclusion | dropping `"!&secrets/**"` |
| `network: deny` → `allow` | |
| a deleted file or property whose default is wider | `file-read: []` removed |
| a changed default in a shipped schema | `darkmatter/registration/darkmatter-config.yaml` |
| a default schema the trusted code cannot read | a renamed type, invalid YAML |
| any change to the check's own inputs | its code, `ci.yml`, `.github/ci/permission-inputs.json` |

Moving an unchanged block from inline to a reference (or back), reordering or
deduplicating entries, removing entries, and adding exclusions are not
widening. No containment between two globs or two command templates is
attempted, and entry counts are never compared. A file, Git, YAML, or
reference error fails `permission-scope`, which blocks `ci-gate`; an error
never reads as "no change". `.github/ci/permission-inputs.json` lists every
input the check reads.

**The trust boundary.** Everything `permission-scope` runs to reach its
verdict comes from the **base** commit, checked out under
`$RUNNER_TEMP/permissions-trusted`, outside the workspace. The candidate
commit is fetched as Git objects only and is never checked out, built, or run.
When the base predates the checker, or there is no base, nothing can be
compared and the report says so. `ci.yml` itself belongs to the candidate in a
pull request, so a change that edits or removes this job is visible only as a
changed checker input; the report makes a widening visible, not impossible.
The job's token can write pull-request comments and nothing else.

### The run report

`ci-reporting` is advisory: `if: always()`, `continue-on-error: true`, and it `needs` the whole run
including `ci-gate`, so it is written after the decision it declines to make. It never claims
mergeability and applies no baseline, accepted-gap, missing-cell, or merge policy. It has two
modes — a successful scope (read the plan and this run's `ci-results-<slug>` area slices through
`ci-rollup summarize`, the same typed model the areas wrote, never a second model parsed from raw
JUnit), and an admission or scope that failed or was cancelled (name the first actionable
infrastructure failure). No run is reported as a reused pull-request validation: a push plans and
reports its own work even when it [leaves Linux out](#when-a-merge-skips-linux).

The successful-scope mode renders the plan's change inventory, the direct and reverse dependency
sets, per-environment test counts and durations including machine-recorded companion counts, the
lint **command** durations labeled as such, and each cell's literal `ci` /
`local` / `prior-local` origin. A lint cell whose Clippy already passed reads, for
example, `lint satisfied by ubuntu-latest (local); only the cell's checks ran in CI`. A measurement it does not have renders as `not recorded` with the
reason, never as `0`. There is no `cicd` origin.

#### Evidence coverage in the run report

The run report also answers a second question: for every cell the plan
*requires* on each environment, what evidence exists? Only a reporting-generation
plan (version 15, or its predecessors 13 and 11) states those requirements, including the ones on environments this event does
not dispatch. The scope job's verifier types one outcome per requirement and
writes a `ci-evidence-advisory` artifact (contract:
[`evidence-client/docs/contracts.md`](../../evidence-client/docs/contracts.md#ci-evidence-advisory)).
`ci-rollup summarize` reads it with `--evidence-advisory <file>` and renders an
**Evidence coverage (advisory)** section. The report counts the verifier's
outcomes and derives none of its own. The section decides nothing, and none of
its problems fails the command.

```sh
ci-rollup summarize --plan resolved-plan.json --results ci-results-alpha.json \
  --evidence-advisory ci-evidence-advisory.json --evidence-authority r2 \
  --pr-admitted-head <sha> --pr-live-head <sha|unreadable>
```

`ci-reporting` passes these on every run: the downloaded `ci-evidence-advisory`
file (absent when the scope job published none), the run's authority, and the
scope job's `advisory_unavailable` code as `--evidence-unavailable`. On a pull
request it also passes the PR source head from the event payload (the head
admitted when the run started) and the head GitHub reports now, read with
`gh api repos/<owner>/<repo>/pulls/<number>`; a failed read is passed as
`unreadable`. The job holds `contents: read` and `pull-requests: read` only and
no secret, no job waits on it, and it is not in `ci-gate`'s `needs`, so a
failed read or a bad advisory changes nothing that is dispatched, gated,
anchored, or released.

The section shows:

- **The evaluated checkout**: the plan `head`. On a pull request this is the
  merge commit GitHub built, so the PR source head is labeled separately:
  `current` when the head captured at admission (`--pr-admitted-head`) equals
  GitHub's live one (`--pr-live-head`), `stale` when the PR moved after
  admission, `unverified` when the live head is `unreadable` or either value is
  not a commit ID.
- **One row per reporting environment** in plan order: whether this run
  dispatches it, how many cells the plan requires there, and the count of each
  outcome (`passed`, `failed`, `conflict`, `unproved`, `unavailable`,
  `accepted gap`). An evaluated environment with no requirement reads
  `No cells required`.
- **Availability**, kept apart from the outcomes: the advisory artifact, the
  durable R2 store, and the inbox, each `available` or `unavailable` with its
  reason code. A bucket that is not configured shows the durable store
  `unavailable` with `not-configured`, and the outcomes stay as typed.
- **What was consulted**: each R2 index key with its ETag, or `absent` for an
  index that did not exist, and each inbox ref with its commit. Every string
  is escaped for a Markdown table cell.

| example row | meaning |
|---|---|
| `\| ubuntu-latest \| yes \| 5 \| 1 \| 1 \| 1 \| 2 \| 0 \| 0 \|` | dispatched; 5 required: 1 passed, 1 failed, 1 conflict, 2 unproved |
| `\| wsl2-ubuntu \| no \| 0 \| No cells required \| … \|` | evaluated, nothing required there |
| `\| macos-latest \| yes \| 4 \| unavailable \| … \|` | the advisory was not read; 4 is the plan's count |

When there is no advisory to show, the section says it is unavailable, gives a
reason code, and still shows each environment's required count from the plan.
The outcome columns then read `unavailable`, never `0`, and the rest of the
report renders as usual:

| reason | when |
|---|---|
| `artifact-missing` | no `--evidence-advisory`, or the file does not exist |
| a code from `--evidence-unavailable` | the scope job said why it published none (for example `credit-refused`; see [the evidence advisory](#which-evidence-generations-a-run-uses)), and no file exists |
| `artifact-invalid` | the file is unreadable or breaks the contract; each problem is printed to stderr as a JSON pointer and a rule, never a value from the file |
| `authority-notes` | `--evidence-authority notes`: scheduling reuses Git-note evidence as before, and advisory evidence is unavailable under the R2 contract |
| `authority-paused` | `--evidence-authority paused`: nothing is reused or published, and every attempt is retained |
| `invalid-argument` | an evidence flag has a value outside its spelling |

The reader is as strict as the writer's: strict JSON, the closed field set at
every level, `head` equal to the plan head, and `outcomes` exactly the plan's
dispatch cells in plan order followed by its other requirements in requirement
order. `plan_sha256` is checked for its spelling only. The report reads the
plan after the scope job's evidence overlay rewrote it, so its bytes are not
the ones the verifier hashed. The overlay never adds or removes a cell, so the
exact requirement set is what ties the advisory to the plan.

#### Candidate selections in the run report

On a pull request the report ends with a second advisory section, **Candidate
selections (advisory)**. A change to shipped code runs every test of its
package; this section asks whether running only the tests that use the change
would have caught the same failures. The scope job searches for those tests
after it has published the plan and uploads the answer as the
`ci-candidate-selection` artifact. `ci-rollup summarize` first lists what the
search proposes (for each package and tier, the tests it named, what would run,
and why), whatever the run's results are. It then compares that with the failed
tests in the area slices:

```sh
ci-rollup summarize --plan resolved-plan.json --results ci-results-alpha.json \
  --candidate-selection candidate-selection.json \
  --plan-sha256 "$(sha256sum resolved-plan.json | cut -d' ' -f1)"
```

Neither the search nor the comparison can fail the run or change what it
schedules, and `ci-gate` does not depend on either. When there is nothing to
compare, the section says `Not compared:` and why, and lists no proposal. How
to read the proposals, what each state means, and how to review a possible
miss are in
[Candidate selections](../../ci-planner/docs/operations.md#candidate-selections).

A version 14, 12, or 10 plan states no requirements. With no evidence flag its report is
unchanged; with one, the section is a single line saying the plan states no
reporting requirements.

The **change inventory** arrived with plan schema version 3: the changed paths normalized to one
repository-relative spelling, sorted, de-duplicated, and bucketed exhaustively into
`configuration`, `documentation`, `source`, and `other` with per-bucket and total counts. A rename
contributes one logical path; `--all` records no diff inventory rather than an empty list that
would read as "nothing changed". It is a sibling of `change_class`, not a replacement, and both
readers — `ci-plan` in the terminal, `ci-reporting` in GitHub Markdown — consume the one field.

### Layer 3 — Specialized runtime contracts

Source coverage is local: run `just coverage` in a package area. `ci.yml` runs no
`cargo llvm-cov` job and uploads no affected-coverage LCOV artifact.

Specialized runtime contracts are **reusable workflows called by `ci.yml`**, not independently
path-triggered ones, so a commit produces one CI run rather than a wall of overlapping ones. Each
would be selected from affected scope and gated on preflight. **The inventory is currently empty:**
the last entry retired when Biscuit TUI's attached-console captured-stdout test became ordinary
`windows-latest` L1 evidence inside `biscuit-tui-cli`'s own cell.

Messenger and all three Rendezvous crates are owned by their ordinary
package-keyed L1 cells on Ubuntu, Windows, macOS, and WSL2. Messenger declares
all-feature coverage and the six desktop-notifier helpers as a
`messenger-desktop-stubs` build **sidecar**: its producer compiles them, the
manifest records each one's size and digest, and every consumer takes them
verified from `<artifact>-sidecars/` with `MESSENGER_STUB_BIN_DIR` exported from
that directory. The old `runner-tools` prebuild that compiled them on the test
runner is gone. The same path carries them to the toolchain-free WSL2 guest, and
on native Windows they arrive under their `.exe` names. JUnit and producer-status
artifacts retain the package/environment/tier identity consumed by their area's
coverage audit.
`build-integrations.yml` stays release-triggered.

### Layer 4 — Nightly and advisory

Each scheduled workflow owns its own name, schedule slot, artifacts, and summary so none can be
mistaken for required validation: fuzz 02:00 UTC, maintenance audit
Mondays 07:00.

Coverage and benchmarking are absent from CI: `sniff`'s benches (`just bench-ci`) and work counts
are run by hand. The daily area-drift backstop runs
at 05:40 UTC and latest-stable checks run Mondays at 06:00 UTC. `ci.yml` has no schedule: native
Windows and WSL2 correctness after merge is the [post-merge queue](#the-post-merge-queue)'s job,
and a failure there fails that run without gating the already merged pull request.

#### `fuzz-nightly.yml` — 02:00 UTC daily

Two fuzz jobs (`biscuit-file`, `darkmatter`) run on the **nightly** toolchain, capped at 10,000 runs
and 300 s per target. Biscuit File runs PDF extraction and TOML, YAML, and JSON5 roundtrips;
Darkmatter runs its Markdown parser. Biscuit File has a 45-minute job timeout and Darkmatter
has 30 minutes.

- **Root lockfile seed.** Each fuzz crate is a separate workspace whose lockfile is ignored.
    Both the workflow and local `just fuzz` copy the root `Cargo.lock` into it before running,
    avoiding a separately committed dependency resolution that can drift from the shipped code.

- **Replay-first.** Committed crash corpora (`fuzz/crashes/<target>/`) are replayed with
    `-runs=0` before any new fuzzing. A regression in a previously-fixed crash fails the run
    immediately and loudly.

- **Auto-issue on new crash.** When a *new* crash is found, the workflow opens a GitHub issue
    de-duplicated by target marker + crash signature. Reproduction instructions are embedded in the
    issue body.

- **Infrastructure failures remain distinct.** New crash inputs under `fuzz/artifacts/` are
    uploaded as crash artifacts. Non-crash failures retain diagnostic logs and do not file crash
    issues.

- **Advisory.** Fuzz nightly never gates merges; it produces actionable issues instead.

#### `maintenance-audit.yml` — Mondays 07:00 UTC and manual

Reports what has moved upstream for every value the repository pins on purpose — the required Rust
version, the kache version floor, `cargo-nextest`, third-party GitHub Action versions, and the runner image —
and changes nothing. The job always succeeds; a finding is information. Pins advance only through a
reviewed change (see [Advancing a pinned value](#advancing-a-pinned-value)).

#### `build-integrations.yml` — on `release: published`

Cross-compiles the three Unfolded Circle integrations (`arcam-amp-integration`,
`eversolo-integration`, `sony-receiver-integration`) to `aarch64-unknown-linux-musl` using `cross`,
then uploads tarballs to the GitHub release via `gh release upload`. `fail-fast: false` so one
target's failure doesn't strand the others.

It starts from the `release: published` event of a Release the release job creates. That job
publishes with a release GitHub App's installation token rather than the workflow's own
`GITHUB_TOKEN`, because GitHub [does not start another workflow](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow)
from events that token causes. Its `select` job (`scripts/ci/integration_release.py select`)
accepts only an integration's `{package}-v{semver}` tag and reports that tag's commit; every build
leg checks out exactly that commit and asserts the checkout matches it, so the archives are built
from the tagged source. Any other Release selects nothing.

## Release Strategy

Nothing is published until the author accepts it. The one release job
(`release-publication.yml`, concurrency group `r2-release-publication`, never cancelled) runs after
each `main` post-merge run is ingested and does one of three things:

- **Propose.** At an ordinary `main` tip it calculates package versions and changelog entries with
  release-plz. Once the named packages' plan has passed on all four environments (Linux, macOS,
  Windows, and WSL2), it pushes a `release-plz-*` branch and opens a **draft Release PR**, or
  updates the existing one. The read-only **Release Dry Run** shows the same calculation for any
  branch without proposing anything.
- **Publish.** When the author marks that draft ready and merges it, the job checks that the merge
  is the accepted Release PR, that review edits stayed inside what the **Release guard** permits,
  and that the evidence client authorizes the accepted commit. Only then does it create the
  package tags and GitHub Releases at that commit.
- **Recover.** An authorized batch that was interrupted after its first tag is finished on a
  re-run; nothing is recalculated.

```mermaid
flowchart LR
    tip[main tip passes CI] --> draft[draft Release PR opened or updated]
    draft -->|author reviews, marks ready, merges| accepted[accepted commit on main]
    accepted -->|guard + evidence authorize| tags[tags and Releases]
```

The client's first release is the one exception: a separate bootstrap workflow proves it from Git
notes. A *draft pull request* is the proposal; a *draft GitHub Release* is something different, and
publication refuses one.

Start with [Releasing a version](../releases.md) for the steps, examples of choosing a version,
changelog locations, and the current limits of internal dependency management. That guide also
explains what to do when nothing is published and how to inspect a calculation without
publishing anything.

The current configuration disables crates.io publication. The `Distribute binaries` workflow
attaches archives, checksums, and a shell installer to an approved CLI package's existing Release,
and publishes its Homebrew formula when that channel is enabled. No package is approved yet, so
these channels are **planned** until their first live release; see
[Binary distribution](../distribution.md). npm and PyPI publication are planned. The release job
runs only while the evidence authority is `r2`; under `notes` or `paused` it does nothing, so the
four-environment readiness check above is implemented but takes effect in production when the
repository switches to `r2`.

## Caching and Performance

Compilation jobs that use `Swatinem/rust-cache@v2` set `workspaces: ". -> target"` and a workflow-
or matrix-scoped `shared-key`. The package gates key **per package and per job kind**, and only
where something still compiles: `package-ci-<package>-check-<os>`,
`package-ci-<package>-lint-<os>`. The native build-owner cache is shared per producer
environment as `build-owner-<producer>`. **No test tier has a cache key at all.** L1, L2, browser,
and the WSL2 guest consume the owner's archive and restore no cache; suites declaring
`requires-toolchain` still provision their intentional Cargo calls. Other cache keys include
`area-drift`, `fuzz-biscuit-file`, and `fuzz-darkmatter`.
Cache keys are intentionally scoped
rather than global — this trades hit rate for protection against a poisoned target directory
taking down the entire pipeline.

Cache reuse depends on available entries, runner compatibility, and repository storage limits;
a cold build alone does not demonstrate a cache-key defect. CI clears `RUSTC_WRAPPER` and does
not use kache. Host opt-in and the measured storage strategy are documented in
[Kache strategy](../kache-strategy.md).

Concurrency is configured per-workflow:

- Dependency-scoped CI: pull requests and `mode: full` dispatches use `cancel-in-progress: true`
    per ref, so a new run cancels its predecessor. Pushes to `main` and main re-checks share the
    `ci-post-merge` group with `cancel-in-progress: false`: the running request always finishes,
    and a newer request replaces only the pending one.

- `release-plz` and `fuzz-nightly`: `cancel-in-progress: false`.
- `area-drift`: `cancel-in-progress: true` in its own workflow group.

## Required Toolchain on Runners

`rust-toolchain.toml` pins one **exact** Rust version for the whole repository, and required CI
honors that file with `rustup show` rather than overriding it with a floating channel. Local and CI
therefore resolve the same compiler — which also stabilizes rustfmt and Clippy, curing the
`main`↔branch formatting drift documented in `CLAUDE.md`.

Floating toolchains also exist outside required CI:

- **`rust-latest-stable.yml`** sets `RUSTUP_TOOLCHAIN=stable` to test the newest compiler in
  advance. Advisory; it cannot change required-CI behavior.
- **`fuzz-nightly.yml`** uses nightly because `cargo-fuzz` requires it.
- **`build-integrations.yml` and `release-plz.yml`** install stable.

Coverage adds `llvm-tools-preview` on top of the pinned toolchain.

### Advancing a pinned value

The maintenance audit reports drift; advancing a pin is a reviewed change:

1. Check the most recent `rust-latest-stable` run (for a toolchain bump) or the upstream release
   notes (for an action, kache, or nextest bump).
2. Update the single authority — `rust-toolchain.toml`, `.github/kache-min-version`, or the `uses:`
   pin — never a second copy.
3. Run `cargo fmt --all --check` (read-only; never write-mode), plus the affected areas' `just
   build`, `just test`, and `just lint`.
4. Review newly enabled compiler and Clippy diagnostics rather than silencing them.
5. Keep action-version upgrades in their own commit, separate from behavior changes.

Roll back by reverting that one authority value; nothing else encodes it.

Shared CLI tools used in CI:

- `python3`, `jq`, and `gh` — scope calculation and GitHub orchestration.
- Node.js, npm, and pnpm — frontend legs declared with the `node` capability.
- `cargo-nextest` — the canonical test runner for L1 tiers.
- `just` — orchestration entry point for every job.
- `cargo-fuzz` — fuzz targets.
- `cross` — integration cross-compilation.
- `release-plz` — release planning and publication.

`cargo-llvm-cov` is a local coverage tool, not a current CI dependency.

The root `just init` recipe has a CI/CD stage that ensures the applicable
local equivalents. Binaries encapsulated entirely inside a third-party action
remain owned by that action.

## Policy Summary

What a reviewer can rely on when approving a PR:

1. **Every affected gating package passed the environments its event schedules** against the
   exact pinned Rust version in `rust-toolchain.toml`. A pull request proves Linux and macOS;
   the post-merge request (the push, or a re-check) adds native Windows and `wsl2-ubuntu`, a
   distinct archive-based L1 cell.
   Windows and WSL2 failures are therefore found after merge and fixed forward, by decision.
2. **`just check-canonical` confirms the area structure is well-formed** — no `justfile`
   recipe drift snuck in.

3. **An unchanged downstream consumer is reported, not scheduled.** It appears by name in the
   plan's `reverse_dependencies` and receives no area, job, or result cell, so an untested area
   can never present as a green top-level result. Its compile seam runs inside the changed
   package's own Linux check cell.

4. **Coverage is local.** CI does not collect source coverage or apply a coverage threshold.

5. **Fuzz crashes and Sniff work counts have independent nightly runs.** Sniff also uploads a
   PR benchmark report for changes under `sniff/`. A new fuzz crash can file an issue; a
   toolchain, dependency-resolution, or runner failure does not file a crash issue.

6. **Releases never happen from a PR branch.** They happen from `main` via release-plz's draft
   PR, which is itself reviewed before merge.

What CI explicitly does **not** guarantee:

- **Compile coverage inside the WSL2 guest.** L1 compiles and runs the `lib`, `bin`, and `test`
    kinds on each scheduled native environment; the guest only runs the `ubuntu-latest` archive.
    A `check` cell on Linux, macOS, and Windows compiles `example` and `bench` through explicit
    `--examples`/`--benches` selectors, and it is scheduled for packages that declare those
    kinds; a package with neither gets a check job only to compile its unchanged direct reverse
    dependents. Linux's lint and check stand for WSL2's.

- **Performance regressions blocking merge.** Sniff benchmark reports and work counts are artifacts,
    with no enforced performance threshold or Bencher upload.
- **External-resource (`test-real`) tests passing.** Those tiers are explicitly excluded from
    CI; they live on developer machines and the homelab.

## Adding a New Workflow

Before adding a new workflow, check:

1. **Does an existing canonical recipe cover this?** If yes, register the area in the root
   `justfile` and declare the package's CI policy in its `[package.metadata.ci]`
   instead of inventing a new workflow.

2. **Is this a canonical area contract or a specialized contract?** Canonical work belongs in
   `_package-ci.yml` and the package policy; specialized hardware, IPC, or console behavior may justify
   its own file. If it does, make it a **reusable** workflow (`workflow_call` +
   `workflow_dispatch`, no `push`/`pull_request` triggers, no own `concurrency` group) and add a
   scope-gated job to `ci.yml` that calls it. A self-triggering workflow reintroduces the wall of
   parallel runs per commit that the orchestrator exists to prevent.

3. **Should this gate merges or just report?** Fuzz and maintenance audit
   workflows do not gate merges. Correctness belongs in the owning package's planned cells;
   source coverage stays local.
   A non-gating workflow needs its own name, schedule slot, artifact names, and summary.

4. **Pick a unique `shared-key`** for the cache so you don't share state with an unrelated job.
5. **Honor `rust-toolchain.toml`** with `rustup show`; never override it with a floating
   `dtolnay/rust-toolchain@stable`, and never rely on the runner's default. Nightly and
   latest-stable overrides are deliberate exceptions, documented where they occur.
6. **Install native prerequisites before building** with `just _ensure-native-libs <area>`, so a
   `-sys` crate cannot fail to compile for a missing system library.

## Pointers

- Workflow definitions: `.github/workflows/`
- Release config: `release-plz.toml`
- Test tier taxonomy: [`testing-strategy.md`](../testing-strategy.md) and
    `.claude/skills/rust-testing/SKILL.md`

- Pre-push hook: `.githooks/pre-push` (launcher) and `scripts/ci-push.rs`
    (`repo-deps`), tested by `just test-githooks`
- Canonical recipe definitions: root `justfile` and `just/*.just`

## Reuse evidence from a development host

CI reads the evidence authority at canonical main. For an R2 preview, run
`just test-evidence` on your committed branch. A completed pre-push run
stages its report and submits eligible proof to the public Git inbox.
Another runner can reuse verified proof before the protected ingestion job
acknowledges it. When a report expires or cannot be retrieved, CI executes
its cell. Which generation a host writes, and whether it may write at all,
is the [activation decision](#which-evidence-generations-a-run-uses); check
it with `python3 scripts/ci/evidence_client.py activation`.
[CI evidence](../cicd/evidence.md#worked-examples) walks through a native
Windows leg, an archive WSL2 leg, inbox-only seeding, a dirty-tree smoke
run, results that could not be stored, and an outage.

Git notes continue to serve bootstrap while the authority selects them.
See [the evidence ingestion guide](../cicd/evidence-ingestion.md) for the
post-merge queue, a manual re-check, and recovery.
