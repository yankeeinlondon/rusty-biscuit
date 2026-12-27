# CI policy — packages and environments

CI selects, executes, and records work by **package** — a Cargo workspace
member. Every result identity — artifact name, JUnit manifest record, rollup
cell — is keyed on `{package, environment, tier}`.

- **Package policy** lives in the package's own manifest, under
  `[package.metadata.ci]`. The planner (`ci-planner`) reads and validates
  it.
- **Environment capabilities** live in `environments.json` (below). One
  versioned, schema-validated table.
- **Approved exact-test skips** live in `ci-baseline.toml`, keyed by package.

There is no per-directory policy store. **Package is the stored identity** of
every artifact, JUnit record, baseline entry, and receipt cell. **Area is a
derived grouping**: the planner computes it from each member's manifest
directory using the same rule as `sniff repo package-area`, emits it on every
matrix and policy record, and a drift contract in
`scripts/ci/test_resolved_plan.py` compares the two wherever sniff is installed.
No mapping file exists, because a second policy store would be free to drift.
Nested areas such as `claudine/rendezvous` are their own areas, never folded
into a parent. `just test` in a directory still runs that directory's packages
for local use (R8); CI does not read that list.

An unchanged direct reverse dependent is reported in the plan's
`reverse_dependencies` and selected nowhere — no area, no job, no result cell.
It used to receive a compile-check entry, which presented an untested area as a
green top-level result (PR #76). Its seam is compiled instead inside the
changed package's own check cell on each environment with a toolchain (Open Question 1, ruled
Option B 2026-09-12): the changed package's record carries `dependent_seam`
— the sorted dependent names and one explicit `cargo check` argument string —
and a failure lands on the changed package's area.

## The post-merge lane (pushes to `main` and re-checks)

Pull requests always run dependency-aware CI from their own diff. A push to
`main`, and a `workflow_dispatch` on `main` in the default `mode: recheck`,
are the two **scoped** requests. They share the `ci-post-merge` concurrency
group, which never cancels: GitHub keeps the active run and one pending run,
and a newer request replaces the pending one.

- **Admission.** `validation` (`Admit CI request`) reads `main`'s tip when the
  run starts and records it in `ci-admission-<attempt>` before anything else
  is read. That admitted head, not the pushed commit, is what the run tests.
  A re-check dispatched on another ref fails admission; `mode: full` is the
  way to validate any other revision, in full and without reuse.
- **Planning.** No push's own diff is used. Each environment is planned from
  its coverage anchor to the admitted head (`evidence-client anchors read
  --event push`, after `promote` has recovered recent runs and promoted merged
  pull requests' evidence), so the changes of a replaced or cancelled request
  are planned by the run that follows it. Without readable R2 anchors every
  environment is planned in full, with a coded reason (`api-failure`,
  `policy-uncertified`), and the per-cell evidence verifier still credits
  whatever qualifies.
- **Known failures.** A cell whose newest qualifying evidence for the same
  inputs is a failure (the verifier's typed `blocking_evidence`, passed to the
  planner as `--blocking-evidence`) is planned as a `known-failure` cell: not
  executed again, rolled up as `FAIL` by its area's audit, and enough to keep
  its environment uncertified. Every other unproved cell still runs.
- **Record.** The advisory `post-merge-record` job writes the attempt's
  observed run record, `ci-post-merge-record-<attempt>` (kind
  `ci_post_merge_record`), even when the run failed; it is outside `ci-gate`.
- **Retries.** A retry of a scoped request reuses attempt 1's admission and
  runs only while that head is still `main`'s tip; otherwise admission fails
  and nothing is dispatched. `ci-infra-retry.yml` retries a lost runner once,
  by rerunning the admission job, and only under the same condition; a pull
  request or a `mode: full` dispatch reruns its failed jobs instead.
- **Certification.** `ci-gate`'s conclusion is never proof. Under the `r2`
  authority, `evidence-ingest.yml`'s `certify` job evaluates the attempt
  after ingestion (`evidence-client anchors certify --run-id ID --attempt N`)
  and advances each environment's anchor independently; a cancelled attempt
  advances none, and the Git-note path certifies nothing. See
  [evidence ingestion and post-merge CI](../../docs/cicd/evidence-ingestion.md).

Request and recover these runs from the command line:

```sh
gh workflow run ci.yml --ref main -f mode=recheck   # scoped re-check of main's tip
gh workflow run ci.yml --ref <ref> -f mode=full     # full workspace, every environment, no reuse
just ci-seed --os all                               # prove Windows and WSL2 Level 1 on the rigs first
```

A replaced pending request never runs and is never a pass; the next push or
re-check plans its changes from the anchors. When a run ended unproved and
nothing retried it, dispatch a re-check. The walkthrough is in
[the post-merge queue](../../docs/topics/ci-cd.md#the-post-merge-queue).

On the Git-note path (`notes`), a push plans Windows, WSL2, and Linux in full
because nothing certifies an anchor there. It leaves Linux out when the merged
pull request's newest run succeeded on the identical tree and base
(`reuse_validation.py check`) and the previous merge's own run finished; a
replaced or cancelled one, or any error, keeps Linux in. The packages whose
Linux work that run did only in part, listed in its
[run receipt](../../docs/topics/ci-cd.md#when-a-merge-skips-linux), get their
Linux work back. Re-checks, full
dispatches, and the `r2` path never take this shortcut: `promote` already
reuses the pull request's results cell by cell there. A published selection
is looked up for ordinary pull requests only.

Validate this boundary with `actionlint .github/workflows/ci.yml` and the
`ci_workflow_contracts` nextest suite, which `test-toolkit` owns and runs in
its own cell.

## `ci.yml`'s jobs

`ci.yml` defines exactly 13 top-level jobs, and a contract test
(`ci_defines_exactly_the_surviving_top_level_jobs`) pins the set:

| job | blocks the merge? | what it is for |
|---|---|---|
| `validation` | yes | admits the request (`Admit CI request`): its mode, and on a `main` push or re-check the tested head, `main`'s tip when the run starts; a re-check of another ref, or a retry whose admitted head is no longer `main`'s tip, fails here and nothing is planned |
| `scope` | yes | sources the resolved plan — a matching published selection or one selection run — and publishes it |
| `preflight` | yes | bootstrap prerequisites only, per selected OS. Runs no test suite |
| `build` | yes | the native build owners; each builds the archives its plan keys name, serially, after running schematic's fresh-output guard when its owner row selects it (an owner may run the guard alone) |
| `area-ci` | yes | one caller identity per selected package area; every package gate lives under it |
| `area-drift` | yes | checks that the planner's areas match `sniff`; skipped when nothing can move area derivation |
| `permission-scope` | yes | reports whether the change may widen the repository's committed permissions, using only the base commit's trusted code, as one pull-request comment when it may; compiles the checker only when a permission input changed, and fails only when the checker errors |
| `ci-gate` | yes — **the required check** | a policy-free fold of the seven above |
| `release-guard` | yes, for Release PRs | reports the verified release comparison from the resolved plan |
| `promote` | no | R2 path only: copies merged pull requests' evidence into `main` before a post-merge or re-check run plans; holds the writer credential through the `evidence-operator` environment |
| `publish-observations` | no | Git-note path only: publishes finished post-merge and re-check cells' observations; failure still fails the run |
| `ci-reporting` | no (`continue-on-error: true`) | renders one reader-facing report of the run |
| `post-merge-record` | no (`continue-on-error: true`) | push and re-check only: writes the attempt's observed run record, `ci-post-merge-record-<attempt>` (`post_merge_report.py record write`) |

There is no job that owns a test suite on CI's behalf. Every suite belongs to a
package (see [CI's own tooling](#cis-own-tooling)) and runs in that package's
own cell, so the plan places it once and one owner answers for it.

One package's tests run on the build owner instead of a cell. Schematic's
fresh-output guard (`just -f schematic/justfile test-fresh-output`, the `slow_`
tests of `schematic-gen`'s L1 binary) generates client crates and compiles them
with a child Cargo, which archive consumers do not have. The default L1 filter
already leaves `slow_` out of every consumer's executed and expected listings,
so no reused test result can stand in for them. The owner runs the guard
before producing any archive, keeps its JUnit report as the
`fresh-output-schematic-gen-<producer>` artifact, and fails the `build` job
when a guard test fails. No completion record covers these tests: their only
accounting is that job's result, which `ci-gate` folds. The guard is selected
before evidence is applied (each `build_owners` row's `fresh_output_guard`), so
reusing every `schematic-gen` test removes its archive but keeps the guard, on
an owner that then produces nothing.

`preflight` and `area-ci` are both matrix jobs guarded by a **scalar** plan
output read before matrix expansion — `preflight_os != '[]'` and
`has_packages == 'true'`. A run that schedules no OS and no area therefore
resolves both to `skipped` immediately after `scope`, which is a decision rather
than a property of GitHub's empty-matrix handling.

`scope` reads the evidence client's activation decision once, before it plans,
against `main`'s committed client pin. Its outputs `plan_generation`,
`evidence_proof`, `evidence_credit`, `evidence_writes`, `activation_state`, and
`activation_reason` carry that one answer: generation 15 is asked of the
planner and the overlay only when the decision is
`active`, and 14 otherwise
(`scripts/ci/plan-generation.sh` asks an older pinned planner for 13 or 12); `evidence_proof` becomes every producer's `evidence-proof` input
through `area-ci`; `evidence_writes` becomes every producer's required
`evidence-writes` input, and when it is not `true` the scope job also uploads
`ci-evidence-writes-refused`, which makes ingestion refuse the run; and a
refused credit runs no verifier. When it writes an
evidence advisory, a separate best-effort step uploads it as
`ci-evidence-advisory`; otherwise `advisory_unavailable` names why. See
[which evidence generations a run uses](../../docs/topics/ci-cd.md#which-evidence-generations-a-run-uses).

On a pull request, two last best-effort steps search for the tests a shipped
change reaches and upload the answer as `ci-candidate-selection`. They run
after the plan is uploaded, so they cannot change it.

### `ci-reporting`

Advisory, `if: always()`, `continue-on-error: true`, and `needs` the whole run
including `ci-gate` — so the report is written after the decision it declines to
make. It never claims mergeability; `ci-gate` alone does that. It applies no
baseline, accepted-gap, missing-cell, or merge policy.

It has two modes, selected from its `needs` results. No run is reported as a
reused pull-request validation: a push always plans and reports its own work,
even when its pull request's run lets it leave Linux out.

1. **Successful scope** — it downloads the resolved plan and this run's
   `ci-results-<slug>` area slices and renders them through
   `ci-rollup summarize`, the same typed model the areas wrote. It does **not**
   parse raw JUnit here: a second result model could disagree with the area that
   produced it.
2. **Failed or cancelled bootstrap** — it names the first actionable
   infrastructure failure in dependency order (`validation`, then `scope`).
   `area-ci` is deliberately absent: every package gate is a cell in its own
   area's coverage audit.

Mode 1 renders the plan's change inventory, the direct and reverse dependency
sets, per-environment test counts and durations including machine-recorded
companion counts, the lint command durations explicitly labeled
as such, and each cell's literal `ci` / `local` / `prior-local` origin. A
measurement it does not have renders as `not recorded` with the reason — never
as `0`. There is no `cicd` origin. A lint cell whose Clippy already passed
reads `lint satisfied by ubuntu-latest (local); only the cell's checks ran in CI`.

With a reporting-generation plan (version 15, or its predecessors 13 and 11), Mode 1 also renders the scope job's
`ci-evidence-advisory` artifact through `ci-rollup summarize
--evidence-advisory`: per reporting environment the required count and the
verifier's six outcome counts, each evidence source's availability, the
consulted R2 index versions and inbox refs, and the PR source head labeled
`current`, `stale`, or `unverified` apart from the evaluated checkout. The
job compares the PR source head from the event payload with the one GitHub
reports now (`pull-requests: read`, its only permission beyond
`contents: read`; a failed read is `unreadable`). A missing or invalid
artifact renders as unavailable with the scope job's reason code (or
`artifact-missing`) and leaves the rest of the report intact. See
[Evidence coverage in the run report](../../docs/topics/ci-cd.md#evidence-coverage-in-the-run-report).

On a pull request, Mode 1 also lists the test selections proposed in the
`ci-candidate-selection` artifact, whatever this run's results are, and compares
them with the tests that failed. It labels the misses reviewed in
[`candidate-misses.toml`](candidate-misses.toml), which nothing else reads.
See [Candidate selections](../../ci-planner/docs/operations.md#candidate-selections).

Because every area uploads its result slice under `always()`, an area whose
cells were all reused still produces one; a missing slice means that area never
started.

## `environment` is not `os`

Windows, macOS, and Linux are operating systems. **WSL2 is a distinct supported
Linux environment that a Windows runner hosts.** Policy and every result
identity are keyed by **environment**; only `runs-on` and the native-package
lookup are keyed by runner OS.

| environment | hosted by runner label | notes |
|---|---|---|
| `ubuntu-latest` | `ubuntu-latest` | |
| `windows-latest` | `windows-latest` | |
| `macos-latest` | `macos-latest` | |
| `wsl2-ubuntu` | `windows-latest` | runs through `wsl-bash`; see `.github/workflows/_wsl-ci.yml` |

The planner resolves each executing cell's runner from the environment
capability table and keeps every `wsl2-ubuntu` cell in its own `wsl` row set
(see [The area fan-out](#the-area-fan-out)), so the reusable workflow can never
route `wsl2-ubuntu` into a `runs-on` matrix. No workflow receives a list of
environments.

It also derives `gates` — which of `lint`, `check`, and `test` this run selected
the package for. A package owning a changed source file carries `lint` and
`test` always, and `check` when it declares example or bench targets or has
unchanged direct reverse dependents to compile: the L1 build already compiles
the library, binary, and test targets, so a separate compile job is scheduled
on each environment with a toolchain, for the kinds no test gate produces and for the
dependents' seam. Unchanged reverse dependents, their dependencies, and
transitive reverse dependencies are not selected. Documentation, manifests, lockfiles, Just recipes, workflows,
and other CI configuration select no package jobs; CI's own suites run in their
owning packages' cells (see [CI's own tooling](#cis-own-tooling)). Only an explicit `workflow_dispatch` full-scope run
selects every package.

The one exception is a file compiled code reads: embedded into shipped code it
is that package's source, and read by a test it schedules one narrowed L1 cell
on each environment, which an exact-tree local run on that environment may
satisfy. See [`docs/cicd/test-inputs.md`](../../docs/cicd/test-inputs.md).

A registered maintenance script works the other way round: it is not its
directory owner's source, so a change to `scripts/sweep.sh` plans only the
sweep's Bash checks, as checks-only (`companions_only`) `repo-deps` cells with
no build, Clippy, or nextest, and the owner's Rust work is not selected. A change
to `scripts/sync-recipe.sh` plans only its syntax check. See
[registered maintenance scripts](../../docs/cicd/test-inputs.md#registered-maintenance-scripts).

Source classification is path based: `build.rs` and package-owned files with a
known programming or web-source extension select their owning package. A gate
absent from `gates` schedules no job.

## Local environment evidence

Two documents describe a push, and they make different claims.

The **selection submission** is what the planner selected for one committed
`base..head`: the canonical resolved plan the hook calculated in process,
before any reuse or local ban, with its claim, bound to the exact
`{base, head, tree}` and sent as a selection-only `evidence/inbox/{id}`
submission that carries no test outcome. The hook sends it after a
successful review and before any gate runs, from the committed path set and
never the worktree's, so a dirty tree still submits it. It is withheld, with
the reason printed, when the planning context is unpublishable, when the
evidence authority is not `r2`, when the activation does not write, or when
a checkout it planned in place changed while it was being planned. Its
base is the comparison base of the first run the update triggers: the
remote's current `main` for a push to `main` (`github.event.before`);
otherwise the current remote tip of the target branch of the first open pull
request from that head (`pull_request.base.sha`, listed with `gh pr list` on
a GitHub remote), or the remote's `main` when no pull request is open yet. A
target branch the same push also updates is reviewed in both states it can
be in (its current tip and the incoming revision); a target the push deletes
blocks that update. The protected ingestion job publishes an admitted
selection to `rb/plans/sha256/{digest}`, and a lookup record at
`rb/plans/context/sha256/{context-digest}.json` names it for one complete
planning context.

On a pull request under `r2` with evidence credit, CI's scope job prepares
the planning context (`ci-planner context`), collects published candidates
(`evidence-client plan candidates`), and runs `ci-planner resolve`, which
reuses a candidate's exact bytes on a hit and otherwise calculates, naming
the miss. It materializes the pinned Rust toolchain (`rustup show`) only when
there is no candidate. Both planner commands share and publish only when the
checkout is the clean committed tree of the planned head; the job's own
scratch files at the repository root (`context.json`, the
`planner-trusted/` checkout) do not count, and anything else makes the
request a worktree preview
([A checkout that is not its commit](../../ci-planner/docs/plan-reuse.md#a-checkout-that-is-not-its-commit)). Any miss, including a conflict marker at
`rb/plans/conflicts/sha256/{context-digest}.json`, costs a calculation and
never removes work. A pull request labeled `ci:all-os` plans every
environment, so its planning context differs and no hook selection stands in
for it; `workflow_dispatch` never looks one up. However the scope was
sourced, `evidence-client verify` checks current evidence for every selected
cell and `ci-planner apply --verification` applies its decisions to the
selection. Only a cell's execution, origin, state, and evidence, plus the
fields derived from them (`accepted_evidence`, `evidence_rejections`,
`prohibited_cells`, `job_estimate`, `change_class`, `preflight_os`,
`preflight_reason`), can differ from the selection. Under the `notes`
authority the scope job calculates, verifies with `local_evidence.py verify
--cells`, and applies the accepted cells with `ci-planner apply
--accepted-cells`. Nothing reads or writes the old scope receipt,
`refs/notes/ci-local/scope`; the ref is historical. See
[What the planner decides](../../docs/topics/ci-cd.md#what-the-planner-decides)
and [plan reuse](../../ci-planner/docs/plan-reuse.md).

The **validation receipt** is what a host measured. The pre-push hook runs
lint plus L1 and hostable L2 for source-changed packages. On a clean outgoing
`HEAD` with no `RUSTY_BISCUIT_PRE_PUSH_AREAS` override it runs them FROM the
reviewed plan above (`just ci-local --plan-in`, handed over as
`BISCUIT_CI_PLAN_IN`): the planner does not run again, and only this
environment's lint, check, L1, and L2 cells run. A cell that qualifying prior
*passing* evidence already covers is skipped, and one whose newest prior
evidence is a failure is rerun (ruling D2). A dirty checkout or an override replans from the working tree for
wider feedback and publishes nothing. It uses `sniff os --json` to identify macOS, Linux, native Windows,
or WSL2. For a clean outgoing `HEAD` it publishes a **validation receipt** under
`refs/notes/ci-local/<environment>`: schema version 2, carrying the reviewed
base (the same base as the selection submission — a pull request's target
tip, never a merge base with `origin/main`), head, tree, the reviewed plan's
identity, and one record per `{package, gate}` cell that this run executed with its
outcome, exit code, completion, test counts, duration, gate-input identity,
backend proof, and bounded failure detail. Those records come from the JUnit
report each canonical tier recipe already stages, so a receipt reports what the
run measured rather than what it claimed. Those reports are retained on the
producing host under `$BISCUIT_CI_EVIDENCE_DIR/<head sha>/<environment>/`
(root default `~/.rusty-biscuit/ci-evidence`), and the receipt's
`host.report_dir` names that directory; the copy happens before the receipt is
written, and a copy that fails publishes no receipt.

A **complete** run is recorded whether it passed or failed. `strict` and
`warn` both publish one, but only complete passing cells are reusable. A
failure is retained for diagnosis and refused with `failed-cell`; a gate that
produced no report is recorded `partial` and is not reusable, so a compile
failure cannot pass for a tested cell. An override
(`RUSTY_BISCUIT_PRE_PUSH_AREAS`) or a dirty tree publishes no validation
receipt (the selection submission still goes out), and so does a run in which every
recordable cell was already covered; every withheld receipt is announced with
its reason on stderr.

L2 uses every available non-focusing backend declared by the package: detached
tmux, background WezTerm, or keep-focus Kitty. Apple Terminal and Level 3 are
excluded because a push hook must never take window focus. An L2 cell is
recorded `partial` — published, and refused for reuse — unless a backend it
required actually drove a test: an absent backend makes a Level 2 suite *skip*,
and nextest prints PASS in about 0.02 s, which is indistinguishable from
evidence unless the proof is read. The receipt covers
L1, L2, and browser only: `lint` and `check` stage no report. The hook records
its lints beside the receipt instead, and a passing one can satisfy the lint
cell of the same environment ([a lint you already ran](docs/cicd/evidence.md#a-lint-you-already-ran)).
An environment needed by a companion suite is retained even if
that duplicates its Rust L1 run. Manual full-scope runs ignore local receipts.

`local_evidence.py verify --cells` reads **every** note on every environment's
notes ref between the merge base and the outgoing head and returns the accepted
cells from all of them, plus a coded reason per refused candidate. A macOS
receipt from this push and a prior WSL receipt from `cross-check` therefore
combine in one run, and so do two receipts on one environment that covered
different packages on successive commits: each cell goes to the newest note that
qualifies for it, so an older pass never overrides a newer complete failure and
a refused newer note never hides an older one that still qualifies. The
planner applies that set to the plan in hand (`ci-planner apply` with
`--accepted-cells`); an accepted cell has its *execution* omitted and stays a
*cell* with local origin, so the rollup expects a local-origin result for it
rather than reporting MISSING — the PR #76 regression. A cell records whether
a receipt may ever satisfy it (`reusable`): the L1 host a registry companion
suite needs, and a `check` cell that compiles unchanged dependents, are never
reused, whatever a receipt claims. A cell whose only companions are
maintenance checks stays reusable, from evidence of its own environment only. Any other `check` cell has no receipt of its own and
is satisfied only by the package's passing L1 on the same environment.

A receipt from an **older head** is accepted only when the cell's *gate-input
identity* is unchanged: the committed files its package's build compiles
(another package's own tests are left out), that gate's global inputs, and
what its Just recipes run, so an edit to a recipe CI never runs invalidates
nothing ([input identity](../../evidence-client/docs/input-identity.md)). Both
trees are present locally, so the comparison is
made rather than read out of the receipt. The Python asks `ci-planner
notes-helper` for both identities, and a commit it cannot read proves nothing. `schema_version: 1` notes predate per-cell outcomes; they are accepted
on exact tree identity only, pass-only, whole-environment, are never upgraded
in place, and render their measurements as `not recorded (v1 receipt)`.

`scripts/cross-check.sh` publishes a `wsl2-ubuntu` receipt when its WSL leg ran
the outgoing head's exact tree on a clean remote worktree with no test filter.
Any other run prints why it published nothing — it ships the developer's local
tree, uncommitted work included, so most of its runs test a tree no head names.

**Hosted observations.** On every event, each hosted test producer
(`_package-ci.yml` `test`, `_wsl-ci.yml` `wsl`) runs `scripts/ci/hosted_observations.py emit` after its
completion step and uploads `observation-<package>-<gate>-<environment>` (90 days). A passing cell
needs a succeeded gate and a completion record bound to this cell, head, run, and attempt; an honest
failure with a real report is recorded without one; a cancelled, skipped, report-less, or unproven
cell records nothing and the step says why (it is `continue-on-error`, so it never changes the
cell's verdict; the step holds no credential). A producer has no planner to compute a gate-input
identity with, so it copies its cell's from `gate-input-identities.json`, which the scope job writes
(`hosted_observations.py identities`) and uploads inside the plan artifact, and `publish --identities`
refuses an observation that disagrees with the file. On the Git-note path the `publish-observations` job in `ci.yml` (a push to `main` or a main re-check, `always()` so an
unrelated failure or cancellation does not lose finished cells, `contents: write` + `actions: read`,
outside `ci-gate`'s fold) downloads the run's `observation-*` artifacts, drops any that fail
`schema.validate_observation`, and publishes the rest through `observation_notes.py` under
`refs/notes/ci-local/<environment>` (`wsl2-ubuntu` cells under the WSL2 ref). `producer.kind` is
`hosted`; `producer.host.label` is the environment, from which the discovery probe derives the
conventional `junit-<package>-<gate>-<environment>` artifact name. `hosted_observations.gh_probe`
is the `report_probe` for `verify_cells`: it downloads the producer run's artifact and credits the
cell only when the cited bytes and proof digests match. A run whose publisher never ran is not
recovered automatically on the Git-note path: `publish-observations` publishes only its own run
(`publish --run-id "$GITHUB_RUN_ID"`), and no `ci.yml` job runs `publish --recent` any more.
`hosted_observations.py publish --run-id N` republishes one run by hand, and `publish --recent
--main-recovery` the newest `RECOVERY_RUNS` = 5 completed scheduled, push, and dispatch runs on
`main`. Expired artifacts are not recovered; their cells execute. On the R2 path the `promote` job's
`evidence-client hosted ingest --recent 20` recovers recent runs before every scoped request plans. **Unverified:** that the repository ruleset lets `GITHUB_TOKEN` push
`refs/notes/*` (a refusal fails the publisher step red and leaves the artifacts the only record),
and behavior on a real cancellation or re-run attempt.

### Execution constraints

Reuse qualifying passing evidence per required cell on every OS. If no
qualifying passing evidence exists, execute the required tests. A request to
avoid rerunning passed tests is not an environment ban. Only a separately
explicit instruction (such as an environment unavailable during maintenance)
creates an execution constraint; never infer a blanket WSL prohibition.

A separately explicit execution ban is recorded in a constraint store, not
remembered: each record names an environment, an optional gate, a reason, an
owner, an expiry, and optionally a repository and branch. `just test-evidence`
and the pre-push hook read it; **CI never does**, so a constraint can only stop
a push and can never make CI silently skip required coverage. The hook reviews
every branch update the push carries first — each revision's committed
`base..head` path set, planned by its committed tree's own planner, manifests,
and policy (a temporary worktree unless it is the clean checkout), never the
working tree — under that update's remote branch (both names when the refspec
renames) and the remote being pushed to, and decides from its executions: a
prohibited environment blocks only when a cell there would still execute, so
reused or absent cells satisfy the record. HEAD's reviewed plan is the scope
receipt it then publishes. The repository field is the remote's URL
without scheme, credentials, or `.git` (`github.com/yankeeinlondon/rusty-biscuit`),
so one record covers every spelling and worktree of a clone. An expired record
is announced and ignored; a malformed one blocks, because an instruction that
cannot be read is not one that can be ignored.

The store is `<home>/.rusty-biscuit/ci-constraints/<repository>/`, beside the
evidence directory, where `<repository>` is that same identity as nested
directories (`github.com/yankeeinlondon/rusty-biscuit/`; a port or drive colon
becomes `_`) and `<home>` is Python's `Path.home()` — `HOME` on Unix,
`USERPROFILE` on native Windows. `BISCUIT_CI_CONSTRAINTS_DIR` overrides it. A
push to a remote whose identity is unknown reads the store root, recursively,
so every repository's records bind. Only the hook and `just ci-local` resolve
that default (`scripts/ci/constraints.py directory`); the planner takes the
store as an explicit `--constraints` argument, which CI never passes.

`just test-evidence` is the developer's working-tree preview of that review:
it resolves the plan, prints a table of the checks each package needs
(`--verbose` adds every cell with its execution, origin, state, evidence, and
governance), and exits non-zero when a prohibited cell has no
qualifying evidence. It runs no gate and starts no build. It and the hook's
review differ exactly when the checkout is dirty.

Skipping the local hook with `--no-verify` creates no new evidence but does not
disable previously published matching notes. CI still verifies those notes.

A WSL2 guest *is* Linux, so `_ensure-native-libs` keys off `uname -s` and reads
the package's `ubuntu-latest` list. `native` therefore stays a **runner OS**
map (keyed by `ubuntu-latest`/`macos-latest`/`windows-latest`) and must not
grow a `wsl2-ubuntu` key.

Cargo metadata — not this file — remains the source of truth for package
membership. The scope job reads it with `--no-deps --offline` and derives the
member-to-member dependency edges itself (`member_dependency_graph` in
`ci-planner/lib/src/discovery.rs`); nothing in planning reads Cargo's `resolve`
section. See `docs/topics/ci-cd.md`, "How the planner reads the workspace".

## `environments.json`

One versioned, schema-validated table (`schema_version: 3`). It defines, for
each environment: the `runner` that hosts it, the `native_key` that maps it to a
native-package installer, the `events` that schedule it (below), a `build`
compile contract (below), and a `capabilities` map over a closed vocabulary:

| capability | meaning |
|---|---|
| `tmux` | whether a headless L2 terminal backend can be provisioned here |
| `headless_browser` | whether a headless browser can be hosted here |
| `node_pnpm` | whether Node 22 + pnpm 10 are provisioned here |
| `cargo_toolchain` | whether a runnable `cargo`/`rustc` is present, for suites that shell out to one |
| `archive_only` | whether this environment runs from a prebuilt nextest archive (no Cargo) |

### Environments are scheduled by event

`events` names the GitHub events (`pull_request`, `push`,
`workflow_dispatch`, and the still-accepted `schedule`) that schedule the
environment. No environment names `schedule`, and `ci.yml` has no schedule
trigger: archived scheduled runs are still ingested, but no new one is created. The planner takes
`--event`; an environment the event does not schedule contributes no cell and
is recorded in the plan's `deferred_environments` with the events that will
run it. One exception: an unscheduled environment that **produces** for a
scheduled archive-only guest stays in the plan's table for its build records
and its preflight runner, still cell-less, and is listed in
`producing_environments` as `{name, for}` instead of in `deferred_environments`
(fixes/2026-09-19-nightly-scope). The current table schedules Linux and macOS on pull requests, and Linux,
Windows, and WSL2 on pushes to `main` and dispatch. macOS is absent after a
merge because GitHub cannot reliably supply macOS runners: a pull request's
macOS cells are proved by the pre-push hook on a developer's Mac. A main re-check plans
from the environment's coverage anchor, with full gated scope as the
fallback. WSL2 still uses the one Linux archive producer. The
`ci:all-os` label takes effect on the next push to a pull request.
See [evidence ingestion and recovery](../../docs/cicd/evidence-ingestion.md).

`lint` and `check` run on every planned environment with a toolchain
(`cargo_toolchain`): Linux, macOS, and Windows. WSL2 has no such cell; the Linux
one answers for it. Without `--event` (a developer's
`just test-evidence --all`, or a smoke run) every environment is planned;
`just test-evidence` over a diff plans `pull_request`, as the hook does.

`cargo_toolchain` and `archive_only` are distinct questions that happen to
share an answer today. `archive_only` says *how* a cell executes;
`cargo_toolchain` says *what the guest holds*. A test binary runs perfectly
well from an archive — until it shells out to `cargo metadata` or a `just`
recipe, which is what `cargo_toolchain` governs.

A capability value is either a boolean or, for a **governed unavailability**, an
object carrying `available: false` plus `reason`, `owner`, `expiry`, and
optionally `closes` — the tracked work that ends the gap. A plain `false` is an
**ungoverned** absence — the `POLICY GAP` cell it produces is never excused and
blocks. The facts the eight per-area `policy_gaps` records used to restate —
Windows has no tmux, the WSL2 leg is archive-only, and the browser tier is
Linux-hosted — are now declared once, here, with full governance.

A cell whose gap is governed and unexpired is an **`ACCEPTED GAP`** in the
results: a distinct machine-readable state, decided by the planner before the
run and never inferred from a GitHub cancellation conclusion. It is neither a
pass nor a test failure, and the coverage audit renders its owner, expiry, policy entry,
`closes` link, and revocation instructions where a reader sees the cell. An
absent, incomplete, or expired acceptance is a blocking `POLICY GAP` instead.
The two current L2-backend gaps name
`features/_unscheduled/windows-l2-ci-leg` and
`features/_unscheduled/wsl2-l2-ci-leg` as what closes them.

**Published immediately, as a `neutral` check run per cell.** The audit's
grid arrives only after the area's producers finish, so `_area-ci.yml`'s
`accepted-gaps` job — which `needs` nothing — reads the plan the scope job
uploaded and runs `scripts/ci/publish_gaps.py`, which creates one check run
per accepted-gap cell on the pull request head (`POST
/repos/{owner}/{repo}/check-runs`; `github.sha` on a `pull_request` event is
the merge commit, and a check there never reaches the PR's checks list). The
check's name identifies the cell in plain words (`ACCEPTED GAP: <package>:
<action> on <environment>`, for example `ACCEPTED GAP: alpha-cli: run Level 2
tests on Windows`); its title and summary carry the `ACCEPTED GAP` marker with
the environment, package, gate, capability, owner, expiry, and reason; its text
carries the change/revoke instructions and the `closes` work; `details_url`
links the policy entry's line at the tested head. The conclusion is `neutral`
(Open Question 4, ruled 2026-09-12): it leaves the PR clean and never alters
the run's conclusion, and `cancelled` keeps its single meaning of
interruption. The publisher refuses — exit 2, job red — a cell whose record is
ungoverned, incomplete, or expired, because a `neutral` check for a cell the
coverage audit is about to block on would misrepresent it; an area with no accepted
gap skips the job on the scope job's `gap_areas` output. Presentation only:
nothing reads the check back.

`checks: write` is held by that job alone. A called workflow's token is
capped by its caller's, so `ci.yml`'s `area-ci` job carries the grant as a
cap; `_area-ci.yml` then confines it — `package-ci` declares `contents: read`
(which `_package-ci.yml` and `_wsl-ci.yml` inherit; neither uses the token)
and `coverage-audit` stays at `checks: read`. The workflow-contract suite pins all of
that.

### Build contracts

Each environment also declares a `build` contract — what it compiles, or what
it is checked against (`fixes/2026-09-12-single-os-compile/spec.md`).

A **native producer** (`ubuntu-latest`, `windows-latest`, `macos-latest`)
declares the compile-affecting inputs that enter every planned build key it
owns — `host`, `target`, `profile`, `rustflags`, `cargo_config`, `linker`,
`archive_format`, `nextest` — plus `executes`, the environments its archive may
run in, and `runtime`, the predicates that claim is checked against. The pinned
Rust toolchain is deliberately *not* here: `rust-toolchain.toml` is the one
place it lives, and a second copy could disagree with what CI installs.

Declaring `executes` is what makes an environment a producer, and every producer
owns the archive its consumers run. There is no held-back state: Task 6.5 of
`fixes/2026-09-12-single-os-compile/plan.md` removed the `archive_cutover`
migration switch together with the compile-in-place paths it guarded, and the
field is now refused by the closed contract vocabulary. A test cell that reaches
a tier without a build record refuses rather than compiling a replacement.

The runner label that selects an owner leg is never the authority on what it may
compile. `ci-build produce` asks the toolchain itself: a record whose `host` is
not this machine's `rustc -vV` host, or whose `target` this toolchain has no
standard library for, is refused at the `preflight` stage before anything is
compiled. A key names the toolchain it was computed for, so an archive built by
the wrong one would still *verify* — the consumer compares against the planned
key — while carrying binaries of a machine the plan never promised.

An **archive-only** environment (`wsl2-ubuntu`) compiles nothing, so it declares
only `nextest` and `runtime`.

Compatibility is declared, never inferred from an OS name. A producer may name
itself in `executes` and, beyond that, only an archive-only environment it is
already the `native_key` of — so `ubuntu-latest -> wsl2-ubuntu` is the only
cross-environment edge this table can express, and native Windows cannot be
paired with the WSL2 guest at all. Each such edge is additionally checked for
equal `arch`, `abi`, and `libc`, a `native_libraries` superset on the consumer,
and an equal `nextest` specifier; any mismatch fails the scope calculation
rather than moving compilation into a toolchain-free guest.

`nextest` is a version *specifier* both sides of an edge must share. It reads
`latest` today, matching what the workflows install and what the WSL2 guest
downloads from `get.nexte.st/latest/linux`; pinning an exact release is still
deferred, and a producer/consumer skew now shows up as a verification rejection
rather than a silent mismatch.

An L2 tier is hostable where ANY of its declared backends is: each backend is
looked up as a capability under its own name (`tmux` today; `wezterm`,
`kitty`, and `apple-terminal` get the same axis if they ever become
CI-hostable), and a backend with no capability entry is hostable nowhere.

Capability only: package policy decides *which* tiers are expected, so an
unsupported required tier becomes an explicit `POLICY GAP` in the grid rather
than disappearing. The planner's `load_environments`
(`ci-planner/lib/src/policy/environments.rs`) validates the schema loudly;
`package_ci_policy` (`ci-planner/lib/src/policy/package.rs`) cross-checks every package's
declared native packages against the runner labels the table defines.

## `[package.metadata.ci]`

Package policy lives in the package's own manifest, following the
`[package.metadata.benchmarks]` pattern already used across this workspace:

```toml
[package.metadata.ci]
gates = false
exclusion-class = "promotion-pending"
owner = "@yankeeinlondon"
reason = "…"

[package.metadata.ci.native]
ubuntu-latest = ["libasound2-dev"]

[package.metadata.ci.tests]
tiers = ["L1", "L2"]
l2-backends = ["tmux", "wezterm"]
features = ["playa"]
all-features = false
l1-include-slow = false
runner-tools = ["ai-provider-stubs"]
companion-suites = ["homelab-frontend"]
archive-includes = ["examples/discovery_probe"]
sidecars = ["darkmatter-md-fixture"]
```

A package with no CI metadata defaults to `gates = true` and the L1 tier —
non-gating is never inferred from zero observed tests (AC15), because that
would silently exempt a package and miss its first test.

### Fields

| Field | Type | Default | Meaning |
|---|---|---|---|
| `gates` | bool | `true` | whether the package fans out in CI |
| `exclusion-class` | string | when `gates = false` | `capability`, `promotion-pending`, or `time-bounded` |
| `owner` | string | when `gates = false` | GitHub handle accountable for closing the exclusion |
| `reason` | string | when `gates = false` | why it does not gate, and what would unblock it |
| `expiry` | ISO date | only with `time-bounded` (forbidden otherwise) | a **past** date fails the scope calculation |

`[package.metadata.ci.tests]`:

| Field | Type | Default | Meaning |
|---|---|---|---|
| `tiers` | string[] | `["L1"]` | CI-gating tiers this package owns. Must include `L1`; `L2`/`browser` are opt-ins |
| `l2-backends` | string[] | `[]` | L2 terminal backends this package's tests require; one of `tmux`, `wezterm`, `kitty`, `apple-terminal`. Required when `L2` is declared |
| `features` | string[] | `[]` | forwarded to check, archive, and the canonical recipe consistently. Conflicts with `all-features` |
| `all-features` | bool | `false` | run with `--all-features`. Conflicts with `features` |
| `l1-include-slow` | bool | `false` | keep `slow_` tests inside the L1 selection (darkmatter's contract) |
| `runner-tools` | string[] | `[]` | closed vocabulary of RUNTIME facilities the consumer provisions: `ai-provider-stubs`, `node-22`, `pnpm-10`, `l2-serial`, `neovim`, `zed-extension` |
| `l2-serial-reason` | string | — | why the L2 tier must run serially; required with the `l2-serial` runner tool and rejected without it |
| `companion-suites` | string[] | `[]` | non-Cargo suites this package owns; the closed vocabulary is the companion half of the planner's suite registry (`ci-planner/lib/src/tables/suite_registry.json`) plus the maintenance registrations compiled into the planner (`ci-planner/lib/src/maintenance/`), each of which is in force only while its owner names it here |
| `archive-includes` | string[] | `[]` | build outputs the producer must add to this package's archive, relative to the profile output directory |
| `sidecars` | string[] | `[]` | named build sidecars from [`sidecars.json`](sidecars.json) — another package's binaries, compiled by the producer |
| `source-inputs` | string[] | `[]` | another package's source files this package's tests execute or read, by exact repository path; a change to one adds a narrowed L1 cell on each environment for the tests that spell it. Must exist, be source, and lie outside this package. See [`docs/cicd/test-inputs.md`](../../docs/cicd/test-inputs.md) |
| `just-recipes` | table[] | `[]` | tests that examine only some recipes of a Just file: `path`, `binary`, `test`, and a nonempty `recipes`, all required. A change to the file runs the test only when it alters what those recipes do. See [a test of one Just recipe](../../docs/cicd/test-inputs.md#a-test-of-one-just-recipe-just-recipes) |
| `requires-toolchain` | bool | `false` | this package's L1 shells out to `cargo` or `just`, so its consumer provisions the pinned toolchain where the environment has `cargo_toolchain`, and an environment without it renders a governed `ACCEPTED GAP` rather than a red cell |
| `unimplemented` | string | absent | why a package that is not built yet has no tests. While its source holds no test, it gets no test cell; lint still runs. The first test schedules it normally, and the plan reports the marker as stale |

`unimplemented` exists because a run of zero tests fails completion
(`completion-expected-empty`): an empty test list looks exactly like a broken
filter. The planner checks the claim on every run by scanning the package's
own source (not `target/`) for `#[test]` and its path-qualified forms such as
`#[tokio::test]`, the `rstest`, `test_case`, and `wasm_bindgen_test`
attributes, `proptest!`, and any Rust file under `tests/`. Only a package that
declares the marker is ever scanned, so a test the scan cannot recognize never
drops coverage from an ordinary package.

```toml
[package.metadata.ci.tests]
unimplemented = "not implemented yet, so there are no tests to run"
```

The plan records `unimplemented: {reason, tests_found}` on the package. With
`tests_found: false` the package's tiers are empty; with `true` it runs its
declared tiers and the marker should be deleted. Until its first test, the
package's compile coverage is each environment's lint (`clippy --all-targets`)
alone.

`requires-toolchain` is for the minority of suites that test the repository's
own tooling — they open the workspace with `cargo metadata` or drive real
`just` recipes in a scratch tree. Declaring it is not a way to opt out of an
environment: the cell still appears, still names the capability it lacks, and
still carries an owner and expiry. Where the capability IS present, the
declaration is what makes the consumer run `rustup show` before the suite
(the cell's `requires_toolchain`, which `cell_contract.py` hands the job): the archive brings no
toolchain, and a hosted runner's rustup proxy would otherwise install the pin
from inside whichever tests reach `cargo` first — concurrently, which corrupted
rustup's download directory on run 35326800778. That toolchain is for the
suite to drive; the recipe still compiles nothing.

`[package.metadata.ci.native]`: a map of runner OS (`ubuntu-latest`,
`windows-latest`, `macos-latest`) → system packages needed to build/test. The
union of a selected package's `native` requirements across its dependency
closure reaches every job that compiles or runs it — a dependent job that
compiles `playa` needs ALSA even though it is not testing `playa` (R5).

Validation (the planner's `validate_package_ci`) rejects unknown fields,
invalid tier or tool names, conflicting `features`/`all-features`, expired
exclusions, an L2 tier without backends, l2-backends without L2, a companion
suite whose canonical recipe does not exist in its owning directory's justfile,
a sidecar outside the closed table, and a malformed archive include.

### `archive-includes` — build outputs the archive must carry

`cargo nextest archive` carries test binaries, non-test `bin` targets, build
script output directories, and linked paths. It does **not** carry a workspace
`dylib` or an example. Anything else a test needs at run time is declared here,
by the package that breaks without it.

Entries are relative to the **profile output directory**, so a package writes
`examples/discovery_probe` and `ci-build produce` supplies the
`<triple>/<profile>` prefix its own invocation created. Three placeholders cover
the producers' different spellings of one file: `{DLL_PREFIX}`, `{DLL_SUFFIX}`,
and `{EXE_SUFFIX}`.

An entry naming a direct child of `examples/` is a special case the producer
recognizes: an include only *copies* what the build produced, and `cargo nextest
archive` never builds an example, so `ci-build produce` builds each declared one
before archiving. A declaration naming no example target fails the record at
its `compile` stage rather than shipping an archive without it.

```toml
[package.metadata.ci.tests]
archive-includes = ["examples/discovery_probe", "{DLL_PREFIX}mylib{DLL_SUFFIX}"]
```

Validation refuses an absolute path, a `..` segment, a backslash spelling (one
path has to travel from a Windows producer to a Linux consumer's manifest
reader), an unknown placeholder, and an entry that names its own profile
directory. It is checked at scheduling time because a malformed include
otherwise surfaces as a failed producer minutes into a fan-out.

The producer implements these through a generated nextest **tool config**
declaring `[profile.ci-build-archive] archive.include`, merged with — never
replacing — the repository's own `profile.default.archive.include`.

### `sidecars` — binaries the producer compiles for the consumer

A sidecar is another package's compile-time tool that this package's tests
spawn: it is not in the archive, and a consumer with no Cargo cannot build one.
[`sidecars.json`](sidecars.json) is the closed vocabulary, mapping each name to
the package, features, and binaries that produce it, plus the reason it exists.
A package names a sidecar; it never says how to build one, and there is no
arbitrary shell-command field.

`ci-build produce` emits them into `<artifact>-sidecars/` and lists every file
in the manifest with its size and BLAKE3 digest; `ci-build verify` refuses a
missing or altered one before a consumer extracts anything.

An archive consumer takes every sidecar from `<artifact>-sidecars/`: the
directory goes on `PATH`, and the two tools with their own binding —
`MESSENGER_STUB_BIN_DIR` and `BISCUIT_HARNESS_BROKER_BIN` — are exported from
it. Nothing is built on the consumer.

`darkmatter-md-fixture` and `messenger-desktop-stubs` are sidecars, not runner
tools. Until Task 6.5 the planner also projected those two names back into the
plan's `runner_tools` list so the reusable workflow's legacy `cargo build` steps
kept firing for an environment that still compiled in place. Both the steps and
the projection are gone.

A package whose L2 tier runs on a CI runner — `tiers` includes `L2` and
`l2-backends` includes `tmux` — must declare `backend-proof` and
`harness-broker`. `just _test_l2` spawns both, they were recipe-time `cargo`
invocations before the cutover, and a consumer has no Cargo to rebuild them
with. Nothing in the Rust planner enforces this yet: the whole-workspace
audit that did was part of the retired Python planner's suite.

Which of a package's declared backends an L2 cell must *prove* is the plan's
decision, not the workflow's: each executing L2 cell carries `backends`, the
subset of `l2-backends` its environment hosts (`tmux` alone on every hosted
runner today). The job sets `BISCUIT_TEST_REQUIRED_BACKENDS` to that list
verbatim, `_expected_manifest` records it, `backend-proof verify` writes its
per-backend verdict to `backend-proofs.json` in the staging tree, and the
certify step hands that document to `completion.py --backend-proofs`, which
refuses a manifest requiring anything other than the cell's list. The
package-wide declaration is published separately (`declared_backends`) so the
job summary can still name the GUI backends that skip.

### `runner-tools` is a closed vocabulary

Implemented by the reusable workflow (`_package-ci.yml`), not an arbitrary
command surface:

- **`ai-provider-stubs`** — inert AI-provider CLI stubs for tests that require
  provider discovery (claudine-cli).
- **`node-22` / `pnpm-10`** — the JavaScript toolchain a companion suite runs
  under (homelab-frontend, owned by homelab-server).
- **`l2-serial`** — run the L2 tier on `_test_l2`'s shared-pane serial path
  (`-j 1`) instead of the default parallel self-spawn mode. Requires
  `l2-serial-reason` naming the resource the tests contend for. Every other
  L2 suite runs `_test_l2_threads` workers: `max(1, floor(logical_cores / 2))`
  on every host (2 on `ubuntu-latest`, 1 on `macos-latest`), because every
  worker drives a real terminal through one tmux server or WezTerm mux.
  An explicit `BISCUIT_L2_THREADS` takes precedence.
- **`neovim`** — provisions Neovim for packages whose L2 contract exercises
  the editor backend.
- **`zed-extension`** — provisions the digest-verified official Zed extension
  packager and the `wasm32-wasip2` target for a package-owned companion check.
  The packager is a Linux program, so only the `ubuntu-latest` lint cell gets it.
  It is a lint-producer verification tool, not an L2 backend, and never uses
  terminal backend-proof evidence.

Messenger and the three Rendezvous packages use the ordinary package grid as
their coverage authority. Their native and `wsl2-ubuntu` L1 evidence is keyed
by `{package, environment, tier}` and consumed from JUnit plus producer-status
artifacts by their area's coverage audit; no specialized workflow or job name stands in
for a package result.

### Companion suites

`companion-suites` names non-Cargo test suites this package owns, from the
closed vocabulary `SUITE_REGISTRY` declares. Each registered suite has one
owner, one canonical recipe, one declared environment, and one machine-readable
outcome; the registry — never the workflow — decides which recipe runs where:

| registry field | meaning |
|---|---|
| `recipe` | the command the owner's **test** job runs. A suite may omit it and declare only a `lint_recipe`: `archive-path-guard` is a source-policy scan with no test half, and giving it one would run the same scan twice on Linux |
| `lint_recipe` | the command the owner's **lint** job runs, when the suite has a lint half. A suite without one is absent from the lint cell rather than expected there and never run |
| `environment` | the ONE environment that runs it. Only that cell loses its reuse (R7); the owner's other L1 cells stay reusable |
| `counts` / `counts_args` | how `companion_suites.py` obtains machine-readable counts: `json` (this repository's own document, written by `suite_runner.py`) or `vitest` (`--reporter=json`) |
| `counts_reason` | why a suite reports no counts, for a gate with no test cardinality (`tsc --noEmit`). Rendered as `not recorded` with this reason — never `0` |
| `node` | the suite needs the Node + pnpm toolchain, which is what a cell's `requires_node` is derived from |

`_package-ci.yml` runs one step per job that invokes
`scripts/ci/companion_suites.py` for that cell's `{environment, gate}`; the
runner resolves the package's declared names against the registry, runs each
attached suite once, and records **one** outcome, count, and command duration
per suite. A green Rust JUnit report must never hide a failed OR SKIPPED
companion suite, and one suite's success can never cover another's: every
declared suite is answered for separately, an unreported suite fails its cell,
and an outcome for a suite the cell never declared fails it as a mis-wired
producer.

A **maintenance check** (the `sweep` and `sync-recipe` suites) is a companion with a different
shape. It is registered in the planner rather than in the JSON table, may run
on several environments, and is selected by exact changes to the script it
covers rather than by its owner's source. An L1 gate, if it has one, reports one result per
registered case, and `companion_suites.py --stage` writes the cell's case
listing and results under `companions/<gate>/<package>/` in the cell's report
directory, where completion reads them. See
[registered maintenance scripts](../../docs/cicd/test-inputs.md#registered-maintenance-scripts).

### Exclusions must be owned

`gates = false` requires `reason`, `owner`, and `exclusion-class`. Only a
`time-bounded` exclusion carries an `expiry`, and a **past** `expiry` fails the
scope calculation for every package, loudly.

- `capability` — excluded because the environment genuinely cannot host it.
  Permanent, so it must **not** carry an `expiry`.
- `promotion-pending` — a real package with real tests, blocked on identified
  work (named in `reason`). It stays excluded until someone works on the
  package, so it must **not** carry an `expiry`: a date on a package nobody is
  touching does nothing but fail every package's plan when it lapses.
- `time-bounded` — nothing to gate yet (zero or near-zero tests), and the
  one class that requires an `expiry`. No current
  package uses this class: a package with no tests gates and records
  `NOTHING TO RUN` instead (AC15), which makes its first future test run
  automatic.

A `gates = false` package still appears in the grid as `NOT SCHEDULED` with its
governance metadata — never a pass, never a silent absence, never conflated
with `NOTHING TO RUN` (R10).

## Native libraries

`native` has exactly one installer: the root `justfile`'s
`_ensure-native-libs`. CI runs `just _ensure-native-libs <packages...>` before
every build, test, and lint command so a `-sys` crate never fails to compile
for a missing system library, and `just init` runs the no-argument form (every
workspace package's declarations) to cover a developer host. The dependency
closure union is computed by the scope job and passed as an explicit list; the
WSL guest has no Cargo but receives that same list. Non-Debian Linux hosts need
the apt name mapped to `dnf` / `pacman` / `apk` in that recipe's table.

## The results baseline — `ci-baseline.toml`

`ci-baseline.toml` records the approved exact-test skip budget, keyed by
`{package, environment, tier}`. Test, lint, and compile failures always block;
schema version 3 rejects the former `[[failure]]` entries because a visibly red
producer has already reached `ci-gate` before the rollup runs.

Every entry needs `owner`, `reason`, and `source_run`. `expiry` is optional
but strongly encouraged. The file is currently **empty on purpose** — the
area-keyed predecessor recorded no skips, and inventing entries from an
unmeasured guess would defeat the mechanism.

An entry is applied by the area that owns its `package` and by no other.
Policy gaps are **not** baselined here — they are governed once in
`environments.json`.

The planner snapshots this file into the resolved plan (`skip_policy`), so a
producer never reloads a baseline that could differ from the one the plan was
made against. **An approval excuses only an observed skip.** A skip identity
comes only from a `<skipped/>` element in a report; an expected test that
reported nothing at all fails its cell as `completion-test-missing`, and no
entry here can excuse it — an observed skip is a decision, silence is a lost
test. The predecessor also let an expected-but-unreported test count as a
skip; that interpretation was removed on purpose
(`2026-09-19-direct-cell-execution`), which is why a test that should not run
has to be `#[ignore]`d or excluded by its tier, never simply left unreported.
An entry that names no `tests` approves any observed skip in its cell.

## Native build owners and archive consumers

Every executing L1, L2, and browser cell names one **build record** in the
resolved plan. The `build` matrix has one leg per native producer environment,
derived from `build_owners`; its runner and union of native prerequisites come
from that projection. An all-reused plan schedules no owner unless it keeps a
fresh-output guard, and that owner (`builds: []`) runs the guard and skips
archive transport, the producer tool, production, and publication.

Each owner runs `scripts/ci/artifacts/produce.cjs`, which invokes
`scripts/ci/produce-owner.sh --key` once per record in `(package, key)` order;
every invocation shares one Cargo target directory. After each record it uses
the pinned `@actions/artifact` client to upload
`build-<package>-<producer>-<key>` (that package's manifest, archive, sidecars,
and verifier) and its status, then deletes the uploaded archive and copied
sidecars before the next record starts. A local publication ledger keeps any
artifact from being uploaded twice; an always-run finalizer publishes whatever
is still outstanding, including statuses for records never reached. A failed
record or upload does not stop publication of unrelated records. No owner
bundle replaces package keys.

The Ubuntu owner writes storage samples (`scripts/ci/storage_sample.py`) around
the cache restore, the schematic guard, every record attempt, and publication,
and always uploads them as `build-diagnostics-<producer>`; see
`docs/topics/ci-cd.md` for the fields. A sample never changes a result.

With `measure-compiler-work: true`, the owner script enables the counter for
package compiles. Each package artifact carries its own compiler-work report;
the owner aggregate, including measured record count and owner wall time, is
published once by the finalizer as `compiler-work-owner-<producer>`.
Ordinary CI does not enable the counter. Hosted cold/warm comparisons and the
15% architecture decision remain required before rollout acceptance.

Manifest generation 3 requires a clean tracked producer checkout at the planned
commit, checks it again after production, and compares its Git tree with the
consumer checkout before tests. `--source-tree` is an assertion, never an
identity override. Dirty local trees cannot publish or consume these archives;
use an explicitly requested native diagnostic run for uncommitted changes.

**One revision, end to end.** Because `plan.head` decides which checkout may
produce or verify, every `actions/checkout` in `ci.yml`, `_area-ci.yml`,
`_package-ci.yml`, and `_wsl-ci.yml` is pinned. `pull_request` otherwise checks
out GitHub's merge branch, which is neither stable nor the commit the plan
names. `ci.yml` resolves the revision once, as
`github.event.pull_request.head.sha || github.sha`, for the two jobs that run
before a plan exists; the scope job then publishes the plan's own `head` and
every later job — and every called workflow, through its required
`tested-revision` input — checks that out.

`scripts/cross-check.sh` satisfies the same contract locally. It commits the
working tree (tracked edits and untracked, non-ignored files) as one throwaway
commit over the base each host can fetch, ships that commit as a `git bundle`,
and names it as the plan's head. Every host checks out that exact revision,
clean; nothing is applied on top. The developer's branch, index, and stash
stack are untouched, nothing is signed, and the temporary ref the bundle is cut
from is deleted when the run ends.

Runtime requirements come from the emitted binaries and sidecars: Linux uses
`ldd -v`, macOS uses `otool` and `dyld_info` (including shared-cache libraries),
and Windows inspects PE imports and the API-set schema. External library builds
are identified by their content hashes or Mach-O UUIDs. Consumers inspect their
own resolved libraries and require identical identities. This is deliberately
more restrictive than a general ABI-version compatibility test: an upgraded
library can require rebuilding even when it would have been compatible.
Linker provenance records the probed linker version and pins the compiler's
linker selection; GNU targets disable implicit bundled LLD selection.

**A build is never a result cell.** It has no `{package, environment, tier}`
identity, publishes no JUnit and no `status-…` artifact, and is never
baselined. What it publishes is
`build-status-<package>-<producer>-<key>/build-status.json`, under `always()`,
for success, compile failure, upload failure, and cancellation alike — with the
realized digest and stage timings when the producer got far enough to have
them. A runner-lost owner leaves none, and `runner_loss.py attribute --plan`
synthesizes it from the plan's own record, saying the per-record production
and publication outcome is unknown; a real status always wins.

A consumer reads its record's status **before** downloading the archive:
"Download this cell's build status" (the one `continue-on-error` step), then
`scripts/ci/build_status.py`, then the archive download. Native cells do this
when they consume an archive; WSL2 does it on the Windows host before any guest
is provisioned. A `failure` or `cancelled` status stops the cell with `not run:
producer failed: build <key> for <package> on <producer> concluded <result> at
the <stage> stage`; no status stops it with `not run: producer outcome unknown`
and names the owner job; a malformed or mismatched document stops it naming the
file and field. A missing archive after a successful status is an
artifact-publication failure. Nothing compiles in its place and no completion
record is written, so the audit sees the cell as `MISSING`, which blocks and
which the skip baseline (test identities only) can never excuse.

`ci-rollup` renders a cell with no results as `not run: producer failed; build
<key> (<package> on <producer>) concluded …`, and a cell that did run tests
keeps its own result with `producer failed; build …` as context. An absent
status is never read as a compilation failure. An unrelated area or environment
proceeds untouched.

**Consumers verify, then run.** A tier whose `{environment, gate}` appears in a
record's `consumers` installs no toolchain (except the one a
`requires-toolchain` suite drives itself), restores no Cargo cache, downloads
the artifact, and runs `ci-build verify` — plan key, realized digest, source
identity, producer/execution compatibility, archive and sidecar checksums,
expected binaries, and the host's own runtime ABI — *before* anything is
extracted. A rejection is a stable infrastructure verdict and stops the cell;
nothing compiles a replacement. The tier then runs the canonical recipe in
archive mode (`--archive-file`, `--workspace-remap`), and its status records the
planned key, producer, and realized digest it executed.

**The verifier is also exported as the key helper.** After verification succeeds,
`_ci_build_verify` reports the shipped verifier (`<build>/tools/ci-build[.exe]`)
as its `key_helper` output, and the `gate` step exports it as
`BISCUIT_CI_BUILD_BIN` before the canonical recipe runs (a missing value stops
the cell). The Rust planner computes build keys in-process with
`biscuit-hash`, so planning runs no helper; `ci-build key` remains the
command-line contract for the same keys. The helper runs without
compiler-wrapper mode (`BISCUIT_CI_BUILD_WRAP` removed, `RUSTC_WRAPPER`
empty). The `expected` step gets no binding. A
`requires-toolchain` suite that runs the planner avoids the helper build but
keeps its own deliberate Cargo calls. `just cross-check` binds the same
variable in its archive mode on Unix and Windows hosts.

```sh
# gate step, archive branch (after verification, before the test recipe)
: "${ARCHIVE_KEY_HELPER:?verification did not report the ci-build key helper}"
export BISCUIT_CI_BUILD_BIN="$ARCHIVE_KEY_HELPER"
```

**One Linux build, two environments.** `wsl2-ubuntu` downloads the same
artifact, checksum, and realized digest as native Linux and keeps its own JUnit
and status cell. `_wsl-ci.yml` owns no producer job any more. Verification runs
*in the guest*, because the predicates that matter are the guest's — a verifier
run on the Windows host would report `msvc` and prove nothing. The guest clones
to its own `GUEST_ROOT`, a path no producer uses. It used to recreate the
manifest's `producer_workspace`, because `--workspace-remap` rewrites only the
run-time `CARGO_MANIFEST_DIR` while ~160 test sites read the compile-time
`env!("CARGO_MANIFEST_DIR")`. Those sites now resolve through
`biscuit_test_harness::manifest_dir!()`;
`tools/test-toolkit/tests/archive_path_guard.rs` fails the run if a new one
appears, and the `slow_` relocation fixtures in
`scripts/ci-build-archive-tests.rs` prove a real package's archive runs with the
producer's checkout deleted and its target directory renamed away.
`producer_workspace` remains in the manifest as provenance — it is inside the
realized digest — and no consumer executes by it.

### What each stage cost

Seven windows are reported, never folded into one another, so no measurement
can hide transfer or setup inside test time.

| Stage | Where it is measured | Field |
|---|---|---|
| queue | owner job, against the plan's publication | `stage_seconds.queue_seconds` |
| compile + archive | `ci-build produce` | `timings.compile_archive_ms` |
| upload | owner job, around `upload-artifact` | `stage_seconds.upload_seconds` |
| download | consumer, around `download-artifact` | `timings.download_seconds` |
| verify | consumer, around `ci-build verify` | `timings.verify_seconds` |
| extract | `ci-build verify`, its own `--extract-to` | `timings.extract_ms` |
| execute | consumer, around the gate command | `timings.execute_seconds` |

Three of those are windows no tool can see from inside itself. Queueing closes
before `ci-build` starts and the upload opens after it exits, so the owner job
observes both and merges `stage_seconds` into the status document; an artifact
download is an action rather than a command, so a marker step opens the window
and the verifier closes it.

**Compile and archive are one number on purpose.** `cargo nextest archive`
compiles and archives in a single command and the two are not separable from
outside it, so the field is named for what it measures.

**Extraction is the verifier's.** `cargo nextest run --archive-file` extracts
inside the run, so a consumer cannot time that extraction apart from its tests.
The verifier already performs a full `--extract-to` of the same archive on the
same host — listing the inventory requires it — and that window is what
`extract_ms` reports: the stage has a measured cost instead of an invisible one.

**Seconds or milliseconds, spelled in the name.** A workflow's only portable
clock is `date +%s` (macOS and Git Bash have no `%3N`), so workflow-observed
windows are whole seconds and tool-measured ones are milliseconds. An
**absent** measurement is absent: the summary renders `—`, never `0s`, because
a guest that died before its numbers crossed the 9p mount did not have an
instant transfer.

The WSL2 guest cannot write `$GITHUB_OUTPUT`, so it leaves `wsl-timing/` in the
9p workspace — `verify.seconds`, `l1.seconds`, and a copy of the verdict — and
the host's status step reads them.

`ci-rollup` renders both halves under **Build provenance** (one row per
executing cell: planned key, realized digest, producer, and its four consumer
stages) and **Build records** (one row per planned key: producer, result,
queue, compile+archive, upload). Neither is an identity. Result artifacts,
receipts, baselines, and JUnit records stay keyed on
`{package, environment, tier}`, and no gate outcome is derived from either
table.

## The area fan-out

The tested half of a run is one top-level entry per selected package **area**.
`ci.yml`'s `area-ci` job fans out over `scheduled_areas`, hands each area its
dispatch rows (`area_rows`), and calls `_area-ci.yml`, which calls
`_package-ci.yml` **once for the whole area**, which delegates each WSL2 row to
`_wsl-ci.yml`. That is four levels including the caller. GitHub documents ten;
the repository's contracts hold the chain at four and add no fifth.

**The unit of dispatch is a plan cell.** The planner emits one row
`{package, gate, environment, runner}` per *executing* cell — never for a
reused, accepted-gap, prohibited, or event-deferred one — and groups each
area's rows into four disjoint sets: `test` (native L1, L2, and browser),
`check`, `lint`, and `wsl`, plus the scalar flags `has_test_rows`,
`has_check_rows`, `has_lint_rows`, and `has_wsl_rows`. `_area-ci.yml` skips
the execution call entirely when all four are false; otherwise
`_package-ci.yml`'s `check`, `test`, `lint`, and `wsl2` jobs each expand one
set as an `include:` matrix with `fail-fast: false`, behind a scalar
`inputs.<set>-rows != '[]'` guard. `wsl2` passes each row whole to
`_wsl-ci.yml`'s single `row` input. No workflow accepts a list of environments.

A row carries dispatch identity and nothing else. Every job resolves the rest
— recipe, profile, test and check arguments, runner tools, backends, companion
suites, native prerequisites, toolchain and Node needs, the build record, and
its own artifact names — from the run's `ci-resolved-plan` through
`scripts/ci/cell_contract.py`, which joins the row back to its cell and refuses
an unknown, duplicated, non-executing, or mismatched row with a
`cell-contract-*` code before anything runs. Every area record in the plan
states `execution_path: "rows"`, the only value the schema admits: there is no
per-area switch, and rolling this layout back means reverting the change.

The planner refuses, before emitting anything, a row set over GitHub's 256-job
matrix limit, one area's rows over 16 KB, or all areas' rows together over
512 KiB (`TOTAL_ROW_SET_BUDGET` — they travel as the one `area_rows` job
output). It refuses the whole plan rather than truncating it.

A called workflow's jobs render as `<caller job name> / <called job name>`, and
GitHub builds a matrix job's label from every value in its row in key order, so
a producer reads `area-ci (playa) / Run package work / test (playa-cli, L1,
macos-latest, macos-latest)`: area first, then the whole cell with its runner.
A WSL2 row rides on the delegating job, `… / wsl2 (playa, L1, wsl2-ubuntu,
windows-latest) / Run guest tests`, because the delegated job's name is
static. No display name is parsed for identity, which still comes from each
artifact's `manifest.jsonl` and `status.json`; `runner_loss.py` parses the
label only to attribute a lost runner to its cell, and `reuse_validation.py`
finds each area's audit job (`Check required results`, historically
`coverage-audit`) by its label.

**Area is a grouping; package is the identity.** Nothing is re-keyed by area.
The one place an area name appears in a stored name is the per-area result
slice `ci-results-<slug>`, where the slug spells `/` as `--` because GitHub
rejects `/` in an artifact name. The slice holds the area's
`ci-results-<slug>.json` and its `coverage-proof.json`. A scoped `main` run
(a push or a re-check) can be rerun, so there the slice is named by the
attempt that audited it, `ci-results-<slug>-<attempt>`, and carries a
`binding.json` (written by `scripts/ci/artifact_binding.py`) naming the run,
attempt, admitted head, the SHA-256 of the exact plan bytes, and each
member's SHA-256. Each producer status (`status-*`, `build-status-*`) of
such a run carries one too, and a rerun attempt's coverage audit deletes
every downloaded status whose binding does not name a job of that attempt's
GitHub job listing that ran in the attempt that uploaded it, so a stale
status reads as MISSING rather than filling a rerun job's absent one.

**Every matrix comes from the planner.** `ci-planner` emits
`scheduled_areas` and `area_slugs`, derived from the plan's gating packages,
and `area_rows`, derived from its executing cells. Grouping in the planner
rather than in workflow `jq` is what gives the shape test coverage.

**No job name contains an expression.** GitHub never evaluates the matrix
context for a job it skips, so a declared `name:` containing `${{ matrix.… }}`
reaches the Checks tab as raw expression text — 63 such labels in run
34638047631. Jobs that own no result cell carry a literal descriptive name
(`Verify build prerequisites`, `Run package work`, `Check required results`).
The cell-carrying matrix jobs (`area-ci`, `build`, and `_package-ci.yml`'s
`check`, `test`, `lint`, `wsl2`) omit `name:` and let GitHub fall back to the
job id, which is static when the job is skipped and gains the row's values when
it runs — which is how `lint`'s environment stays visible too. See
`docs/topics/ci-cd.md`, "Reading job and check names", for the full name map.

## Each area audits its planned coverage

**Each producer proves its own cell first.** A test job lists its expected
tests on its own execution target before the gate runs — after provisioning,
because listing executes the test binaries — with `just _expected_manifest`
(the version-2 expected-test manifest: `tests`, `ignored`, and `excluded`
identities plus the listing's provenance). After the gate,
`scripts/ci/completion.py` compares that listing with the job's staged reports
as identities, not counts, and writes the cell's completion record only when
they agree: no missing or malformed report, no expected test absent, no
unexpected or duplicate identity, no unapproved skip, no failed companion
suite, and every required backend proven. The job then uploads it as
`completion-<package>-<gate>-<environment>`; that upload has no
`continue-on-error`, so a producer that cannot publish its proof fails. Check
and lint jobs write a record too, with no expected manifest. A refusal names
its `completion-*` reason and leaves no record behind.

`_area-ci.yml`'s `coverage-audit` job runs `if: always()` behind that area's
producers and always renders `ci-rollup rollup --area`. It enforces
`ci-rollup verdict --area --producers <result>` when the area's producer call
succeeded **or was skipped**. A producer failure already makes the area and
`ci-gate` red, so the audit does not emit a second red check for the same
failure. A skipped call is correct for an all-reused or gap-only area, which is
still judged; over executing cells it blocks as `producers-skipped`. When it
enforces, the audit fails closed on missing or unscheduled evidence, an
executing cell without a valid completion record (`completion-unproven`), a
record for a cell the plan did not execute (`completion-unplanned`), invalid
governed gaps, and exact-skip violations on legacy cells. It recomputes no
expected test identity and no skip for an executing cell: that cell's producer
did both before writing its record (see
[the completion record](schemas/README.md#expected-manifest-and-completion-record)).
Another area's evidence or exception cannot affect it.
It also narrows runner-loss attribution to its own packages
(`runner_loss.py attribute --package`), because a job name carries no area.

Its step summary is where a reused cell becomes visible: the grid's "Reused
results" table names the receipt's evidence ref, counts, duration, and host. No
setup, build, archive, or test step runs for such a cell — the planner emits
no row for it. The audit takes the area's package membership from the plan,
not from the rows, which is what lets an all-reused or gap-only area keep its
blocking audit with no execution call at all.

## `ci-gate` — the single required check

`ci.yml`'s `ci-gate` job is the **only** check branch protection should
require. It applies no policy: it `needs` every blocking top-level job
(`validation`, `scope`, `preflight`, `area-ci`), runs `if: always()`, and its
one step folds `needs.*.result`,
passing only when every result is `success` or `skipped`. `skipped` is
accepted by design — an unselected area's job is skipped through its `if:`,
and on a reused validation every downstream job is — while `failure` and
`cancelled` block. Because `needs` names static job ids, a cell the plan
scheduled and no job produced (`MISSING`) is invisible to the fold; each
area's own coverage audit catches it. `continue-on-error` turns a failed job's result
into `success` for the fold, so it is reserved for advisory `ci-reporting` and no
blocking job may carry it. All of this was measured in a scratch repository:
`fixes/2026-09-11-cicd-cleanup/fixtures/scratch-2026-09-12.md`.

A producer — `_package-ci.yml`'s `check`, `test` (L1, L2, and browser rows),
and `lint`, and `_wsl-ci.yml`'s `wsl` — fails visibly when its gate command
fails. The command keeps an `id:` and the job's
`always()` status step still publishes the cell result, while JUnit and status
uploads remain reachable through explicit status predicates. Every matrix uses
`fail-fast: false`, so one red cell does not cancel any other OS cell still
scheduled after evidence reuse. The area's coverage audit remains
authoritative for missing cells, completion records, legacy skip budgets, and
governed gaps when producers are green or were never called; ordinary failures
reach `ci-gate` directly through the producer's truthful job result.

**Required context.** Ruleset `protect-your-bacon` (id 19747338) requires
`ci-gate`. It named `ci-verdict` until 2026-09-13, when that job no longer
existed in `ci.yml` and every pull request sat on a `ci-verdict — Expected`
check that could never arrive; the swap was taken as specification Validation
and Rollout step 6. The admin `pull_request` bypass actor on that ruleset was
left untouched by it. `just ci-diff` reads a run's `ci-results-<slug>`
slices (there is no whole-run `ci-results` artifact any more) and
`.claudine/scripts/ci-watchdog.ts` waits for the `ci-gate` job.

### The result document

`ci-results.json` and the skip-only baseline are independently versioned:
the result document is at `schema_version: 5` and the baseline at 3. Identity is still
`{package, environment, tier}`; each cell also
carries its derived `area`, its `origin` (`ci`, `local`, `prior-local`, or
`none`), the `evidence` behind a reused result, its measured `duration_s`, and
the `target_kinds` and `compile_coverage_from` the plan assigned it. Version 4
made `counts` optional alongside `duration_s`, so a cell nobody measured omits
the field rather than reporting a zero that reads as a suite which found
nothing. Version 5 adds `completion` to every cell the plan executed — the
artifact its record came from, the attempt that wrote it, and every reason it
does not certify the cell — and `unplanned_completions` to the document. The document carries `accepted_evidence`, one entry per reused cell —
the same set that was accepted for *scheduling*, so the scheduler and the
report cannot disagree. A document from an earlier generation is refused by its
version, before any cell is interpreted, with the migration that applies named;
the fix is to re-run the rollup that produced it.

`rollup` and `verdict` both take `--area`, which narrows the document, its
scope, its scheduled set, and its accepted evidence together: an area then
applies its own baseline, gaps, and missing-cell rule and nobody else's.
`ci-rollup summarize --results <slice>…` folds those slices into one view and
applies no policy at all.

### Artifact contract

Four artifact families, all walked by `ci-rollup rollup --artifacts`:

```
junit-<package>-<tier>-<environment>/
    manifest.jsonl            one JSON record per nextest invocation
    <tier>/<package>.xml      that invocation's verbatim JUnit document
    expected-<tier>.json      the cell's expected-test listing (version 2),
                               which completion.py compared the reports with

status-<package>-<job>[-<environment>]/
    status.json               {"package","job","environment","result"[,"detail"]
                               [,"duration_s"][,"companions"][,"build"][,"timings"]}

build-status-<package>-<producer>-<key>/
    build-status.json         {"key","package","producer","artifact","result","stage",
                               "consumers"[,"digest"][,"detail"][,"timings"]
                               [,"stage_seconds"]}

completion-<package>-<gate>-<environment>/
    completion.json           the cell's completion record, written only when its
                               producer's validation succeeded
```

`timings` on a consumer is `{download_seconds, verify_seconds, extract_ms,
execute_seconds}`; on a build status it is `ci-build produce`'s own
millisecond stages, and `stage_seconds` is the pair the owner *job* observed
(`{queue_seconds, upload_seconds}`). All are optional and all are reporting
only — see [What each stage cost](#what-each-stage-cost). A job that measured
nothing omits the object rather than publishing zeros, and a job that measured
some stages omits each stage it did not: a whole-second stage that finished
quickly is a measured `0`, so `{"download_seconds": 0}` means "under a
second" and a missing `verify_seconds` means "not measured".

The completion record is the executing cell's proof, and the audit requires
one for every cell the plan executed — check and lint included. Its fields and
the audit's binding rules are in
[the schema README](schemas/README.md#expected-manifest-and-completion-record).

The build-status family is the build plumbing, not a result: it carries no
`{package, environment, tier}` identity, creates no cell, and is never
baselined. `ci-rollup` reads it only to explain a cell that could not run, and
a cell's own `build` field records the key, producer, and realized digest it
executed.

Every test job uploads the whole `target/nextest/ci-reports` **staging
directory**, not `target/nextest/ci/test-results.xml` — that single path is
overwritten by each nextest invocation. **The manifest is the identity
source.** Artifact-name parsing was retired with the area model: a staged XML
with no covering manifest record has no trustworthy identity and is dropped.

`result` is the cell's conclusion. A failed gate command also fails its
producer job visibly; the status document preserves the exact cell identity
and diagnosis. The status step and its upload carry `if: ${{ always() }}`, so
a job that failed in setup or was cancelled still reports itself; a job that reports nothing at all is
`MISSING`, never a pass. A package that declares companion suites records one
`companions` entry per suite on every run — not only on failure — because a
*skipped* companion leaves no other evidence, and the rollup downgrades a green
cell whose declared companion produced no success evidence (R12). Each entry
carries that suite's own `outcome`, its `counts` or the `reason` it has none,
and its command `duration_s`.

A gate with no JUnit report to carry its duration records it here instead:
`lint` times the `just _lint` invocation itself, not the job, which also
includes checkout, toolchain setup, cache restore, and provisioning (R14). An
unmeasured duration is **absent**, never `0`. A measured one is never `0`
either: the step reads a monotonic nanosecond clock and publishes seconds
with nine decimals, and a run shorter than one clock tick is published as one
nanosecond (`0.000000001`). A 0.4 ms lint, for example, is `0.000400000`,
not the `0.0` that rounding to milliseconds once produced.

### `job` is read as a tier

`ci-rollup` parses `status.json`'s `job` field with the same vocabulary as
`tier`. That is why the test jobs publish `L1` / `L2` / `browser` rather than
their GitHub job names. Publishing `test` would manufacture a phantom
`<package>/<environment>/test` cell beside the real L1 one and count the same
failure twice.

## The cache key — per package

`Swatinem/rust-cache` is keyed per package and per job kind:
`package-ci-<package>-check-<os>`, `package-ci-<package>-lint-<os>`,
and `build-<package>-<producer>` for the native build owner. The owner's entry
covers both the workspace and `scripts/` in one action invocation, because
`scripts/` has no cache anywhere else in the workflow and a second `rust-cache`
step would race the first's post-job save.

**No test tier has a cache key at all.** A cell that consumes an archive
restores no Cargo cache and installs no toolchain for the recipe's own use: it
has nothing to compile, and a restored cache is the one thing that can make a
silent rebuild look fast. (A `requires-toolchain` package's L1 cell installs
the pin for its suite to drive, still without a cache.)
Task 6.5 deleted the `package-ci-<package>-test-<environment>` key with the
toolchain setup it accompanied; check and lint keep theirs, because they are
deliberately separate compile configurations.

The L1 job used to prepare both nested test-cache directories before the cache
action's post-job cleanup, because rust-cache v2 opens `target/tests/target`
even where only `target/tests/trybuild` exists (ENOENT annotations on all three
platforms, run 34510204615). That workaround went with the tier's cache: with no
cache action in the job there is no post-job cleanup to appease. Should a test
tier ever restore a cache again, the workaround comes back with it.

The per-package unit made the old per-directory key wrong, and the choice is
the single biggest influence on whether this work reduces runtime at all:
compilation is ~85% of a test job. **The package-scoped key has not been
measured against a real run yet** — doing so needs an authorized full trigger.
The known pressure is the cache quota: ~5 keys × 63 packages against GitHub's
10 GB repository limit means one full run saves more caches than the quota holds
and evicts its own predecessors, so only intra-run reuse is reliable today. Do not
diagnose a cold build as a cache-key bug until that measurement exists.

## Compile-check

A compile-check job exists for the target kinds no test gate produces and for
the seam with unchanged direct reverse dependents. The planner reads each
package's declared Cargo targets from `cargo metadata` and records them on its
plan record; the L1 build is credited with `lib`, `bin`, and `test`, so a
check cell is scheduled on each environment with a toolchain where `example` or
`bench` targets exist. Every cell states which gate its compile coverage came from, and
an archive-only environment names the runner that built its archive rather than
claiming to have compiled anything.

A changed package's unchanged direct reverse dependents (workspace members
that gate something and are not themselves selected) are compiled inside that
package's own check cell on each of those environments (Open Question 1,
Option B). A package with no example or bench kinds therefore still owns check
cells when it has such dependents. The plan record's `dependent_seam` carries the sorted names and one
`cargo check` argument string — one `-p` per dependent plus the explicit
`--lib`/`--bins`/`--tests` selectors their declared kinds need (the kinds that
consume the public API; never their examples or benches, never
`--all-targets`, no feature flags). `_package-ci.yml` runs it as a second gate
step, `Compile unchanged dependents`, and the cell's status records
the names plus which half failed; the rollup renders "also compiled N
dependent(s): …" on the cell. Only Linux needs system packages for the
dependents. `just ci-local` runs its own environment's planned check cells, this
half included.

The check job runs `cargo check -p <package>` with an explicit selector per
uncovered kind — `--examples`, `--benches`, or both — plus the declared feature
flags, never `--all-targets`; the planner renders that string as `check_args`.
Like lint, it runs on each environment with a toolchain, because each compiles
different code. The WSL2 guest, which compiles nothing, names the
`ubuntu-latest` archive build as its compile coverage. There is no per-package canonical
check recipe. The job
deliberately does **not** deny warnings; `lint` does, through clippy, where
`just lint` enforces the same bar locally.

## Adding or changing a package's CI

1. Add/adjust the `[package.metadata.ci]` block in the package's own manifest.
2. Tier/backend/native/feature changes require evidence (measured durations,
   real backend/native requirements, the actual tier-test ownership) — not
   guesses.
3. `just test` in `ci-planner/` and
   `cargo nextest run -p test-toolkit --test ci_workflow_contracts` must pass.

## Contract schemas

The resolved plan and the validation receipt are defined and validated in
`scripts/ci/schema.py` and documented in [`schemas/README.md`](schemas/README.md).
`schemas/contract.json` is the field contract dumped from that module for Rust
tooling; regenerate it with `python3 scripts/ci/schema.py`.

Published selections are carried by their own documents, each at version 1
and versioned independently of the resolved plan: the planning context
(`ci_planning_context`, whose canonical SHA-256 is the lookup key), the
producer's selection claim (`plan_selection_claim`), the lookup record
(`plan_context`, at `rb/plans/context/sha256/{context-digest}.json`), the
conflict marker (`plan_conflict`), and the planner's compatibility report
(`ci_planner_compatibility`), which a pinned install is checked against. The
lookup snapshot (`ci_planner_lookup_snapshot`) that `evidence-client plan
candidates` hands to `ci-planner resolve --candidates` is version 1 too. All
are defined in Rust by `evidence-client` (`plan_contract::transport`), not in
`schema.py`. Publishing selections did not change the resolved plan's version
(10) or the build-key version (1). See
[plan transport](../../evidence-client/docs/plan-transport.md).

### `change_inventory`

Plan schema version 3 added the required `change_inventory`: the changed paths
the calculator already received, normalized to one repository-relative spelling,
sorted, de-duplicated, and bucketed exhaustively into `configuration`,
`documentation`, `source`, and `other` with per-bucket and total counts. A
rename contributes one logical path. A full-scope request (`--all`,
`workflow_dispatch`) has no diff, so it records that explicitly rather than an
empty list that would read as "nothing changed".

Version 5 added `deleted`, the subset of those paths the diff reported as
removed. A deleted path is still in its bucket — it changed — and the extra
list is what lets a reader tell it from a path that is simply absent, which
`git diff --name-only` cannot express. Every boundary therefore takes
`git diff --name-status -z` and renders it into
`--deleted <path>... --renamed-from <path>... -- <changed path>...`: the
scope step of `ci.yml` and `just/ci-local.just` (which unions untracked files,
never deletions) through `scripts/ci/diff_scope.py`, and the pre-push hook's
`ci-push` (`scripts/ci-push/git.rs`), which diffs the committed trees itself
and writes the same tail byte for byte. A rename's destination is the
changed path; its source is neither a declared removal nor a file left to read,
so it enters neither list and is passed as `--renamed-from` for the test-input
search alone.

It is a sibling of `change_class`, not a replacement: `classify_preflight()`
still returns `change_class` and that is still what sets preflight breadth.

Both readers consume that one field and neither re-derives it — `ci-plan`
renders it in the terminal through the `TerminalRenderable` components, and
`ci-reporting` renders it as GitHub Markdown. When version 3 landed, a scope
receipt written against version 2 was refused once with the `scope-schema`
reason and one fresh calculation followed; it was never upgraded in place.
The scope receipt has since been retired.

## CI's own tooling

CI's own suites are owned by two ordinary workspace members. `repo-deps`
(`scripts/`) owns the merge-gate and plan binaries' Nextest suites and the
`scripts/ci/test_*.py` contracts; `test-toolkit` (`tools/test-toolkit/`) owns
`ci_workflow_contracts` and the `tools/test-audit` typecheck/Vitest pair. Both
gate, so a change to CI's own tooling reaches CI as an ordinary package job.

The planner's suite registry, `ci-planner/lib/src/tables/suite_registry.json`
(read by `ci-planner` and `companion_suites.py`), is the one
declaration site: suite name → owner, canonical recipe, environment, kind (`cargo` or `companion`), and how
that suite reports counts. The planner merges its compiled maintenance
registrations (`ci-planner/lib/src/maintenance/`) into the same registry as
`kind: "maintenance"` entries. `validate_suite_registry` rejects an unknown,
unowned, doubly-owned, recipe-less, or undeclared suite, and a companion that
neither reports counts nor says why it cannot. The planner runs that
ownership audit against every package's real `companion-suites` claims before
every plan, for companion and maintenance entries alike: a suite that is
unclaimed, claimed by another package, or claimed twice refuses planning,
naming the suite and packages, and no plan is written. An unclaimed companion
is judged whenever its owner is a workspace member (an unclaimed maintenance
entry, when the checkout holds its record file), so only a checkout without
the owner, or one that predates the maintenance record, is not refused for
it. "Recipe-less" means *neither*
half: a lint-only companion is the deliberate shape of a source-policy scan.

### The archive-path guard

One registered suite is selected by the source it CHECKS rather than by its
owner. `archive-path-guard` scans repository Rust source for compile-time paths
that no archived run resolves, so package ownership would schedule it almost
nowhere and violations accumulated until an unrelated change happened to select
`test-toolkit`.

The scan is always a **full-tree scan** of the checkout:
`test_toolkit::archive_guard::scan` checks every eligible `.rs` file on disk,
and the plan carries no scan scope for it to narrow (see
[the schema README](schemas/README.md#resolved-plan)). A file is eligible
unless it is a `build.rs`, one of `GUARD_OWN_SOURCES` (the matcher, its fixture
corpus, and the driver, which must spell the forbidden forms), or under a
`SKIPPED_DIRS` component (see [below](#what-the-scan-does-not-cover)). A file
that Git's needle search or the tokenization prefilter rules out still counts
as checked, though the matcher never tokenizes it. Git's search rules out only
regular tracked files whose working-tree bytes it read; a symlinked `.rs` file
is always read. The run prints one summary line,
`archive-path guard: mode=full-tree files-checked=N violations=N`. The driver
test `no_archive_executed_target_bakes_in_a_producer_path` fails
when zero files were checked, so a scan that silently found nothing cannot
pass, and `every_allowlist_entry_still_names_a_live_site` keeps each `ALLOWED`
exemption pointing at a site that still exists.

Whether the scan runs is the planner's question. Its triggers are two narrow
rules in the planner's tables (`ci-planner/lib/src/tables.rs`), plus a
full-scope request:

| changed input | selects |
|---|---|
| any `.rs` file the scanner would read — outside workspace members, rename destinations, and deletions included | the guard |
| `ARCHIVE_GUARD_OWN_INPUTS`, source half: the matcher, its fixture corpus, the driver, `tools/test-toolkit/justfile`, `scripts/ci/cell_contract.py` | the guard |
| `ARCHIVE_GUARD_OWN_INPUTS`, the planner's registry entry: `ci-planner/lib/src/tables/suite_registry.json` (the planner's `.rs` sources are scanned, so they select the guard already) | the guard |
| `ARCHIVE_GUARD_OWN_INPUTS`, configuration half: `tools/test-toolkit/Cargo.toml`, `.github/workflows/_package-ci.yml` | the guard |
| anything else — documentation, lockfiles, and every other manifest or workflow file | nothing |

A deletion triggers on its own because exemption maintenance must run when an
exempted file disappears, even though nothing of it is left to scan. The
selection reason is `full-scope request` or `changed path <path>`, naming the
first triggering path in sorted order.

An input is owned when it carries configuration whose **only** consumer is the
guard, so a change to it can alter whether the scan runs or what it covers
while every other check stays green. That is what keeps the list narrow rather
than "every workflow, manifest, or lockfile edit selects the guard".

| owned configuration | what it decides |
|---|---|
| `tools/test-toolkit/Cargo.toml` | its `[package.metadata.ci.tests] companion-suites` is the only declaration binding `archive-path-guard` to an owner; drop the entry and the scan silently never runs again |
| `.github/workflows/_package-ci.yml` | the companions-only status fold that makes a guard-only cell's verdict its companion's |
| `scripts/ci/cell_contract.py` | the sole conduit for a cell's `companions_only`, read by the lint job as `steps.cell.outputs.companions_only` |

The two configuration inputs already select `test-toolkit` through `SUITE_OWNER_PREFIXES` /
`SUITE_OWNER_PATHS`, so the lint cell and its attached companion exist either
way and these entries add **no** cell. What they add is the plan's account of
the run: a cell whose selection reason says the guard was selected, rather than
a scan that ran incidentally.

Deliberately **not** owned: `.github/workflows/ci.yml` carries no
guard-specific configuration and the resolved-plan artifact it uploads is read
by every area, so losing it is loud and general; `.github/ci/environments.json`
decides whether Linux is scheduled at all, and when it is not the guard can run
nowhere; `scripts/ci/schema.py` and its generated `contract.json` validate the
cells and companions the selection is recorded in but no guard-specific field,
and the selection rule itself (`archive_guard_selection_reason`) is already
owned; `just/ci-local.just` is the local driver that no CI guard execution ever
runs.

`ci_workflow_contracts` asserts the whole list from the Rust side, including
that every entry still exists on disk — a renamed owned input is a selection
rule that matches nothing.

`ARCHIVE_GUARD_SKIPPED_DIRS` mirrors `test_toolkit::archive_guard::SKIPPED_DIRS`,
and `ci_workflow_contracts` fails when the two disagree: a path the planner
selects and the scanner then refuses is a cell that ran nothing.

A selected guard reaches the plan by one of two routes:

```mermaid
flowchart TD
    trigger{"trigger fired?"} -->|no| none["no guard work"]
    trigger -->|yes| linux{"event schedules<br/>ubuntu-latest?"}
    linux -->|no| none
    linux -->|yes| owner{"test-toolkit<br/>otherwise selected?"}
    owner -->|yes| ordinary["ordinary lint cell<br/>carries the companion"]
    owner -->|no| only["one guard-only cell<br/>companions_only: true"]
```

When `test-toolkit` *is* selected normally, its ordinary `ubuntu-latest` lint
cell carries the guard companion from manifest policy and `companions_only` is
absent. When the guard triggers and `test-toolkit` is not otherwise selected,
the plan carries exactly one new cell — `{test-toolkit, ubuntu-latest, lint}` —
with `companions_only: true`, meaning its required work is the guard and not
the package's Clippy. No check cell, no test tier, no second operating system,
and no dependent compile seam.

The guard is Linux-hosted and never forces Linux into an event that does not
schedule it: unless the event's environments (`events` in
[`environments.json`](environments.json)) include `ubuntu-latest`, nothing is
selected, whatever changed. A push whose Linux work its pull request already
proved schedules no such cell.

#### How the cell executes

`companions_only` reaches the workflow the way every other execution input
does: the lint job downloads the `ci-resolved-plan` artifact, resolves its row
against the plan through `cell_contract.py`, and reads the cell's
`companions_only` and `companion_suites` from `steps.cell.outputs`. No workflow
input carries it, and a missing artifact fails the job before any lint runs.
The `lint` job uses those outputs three times:

1. the **Lint source** step — Clippy — carries
   `if: ${{ steps.cell.outputs.companions_only != 'true' }}`.
   A guard-only cell lints a package no change selected, so it skips Clippy
   rather than doing work nothing asked for. The step is gated, never deleted:
   every ordinary lint cell runs it exactly as before. A skipped Clippy records
   no `duration_s`, which the status step already spells as an absent
   measurement rather than a `0`.
2. **Install cargo-nextest (archive-path guard)**, gated on the guard being
   attached, followed by **Run companion lint suites**, which runs
   `companion_suites.py --suites "$COMPANION_SUITES"` over the cell's
   `companion_suites`.
3. the **Record producer status** fold. On a companions-only cell the
   companion's outcome **is** the cell's outcome and only `success` passes.
   Reading the skipped Clippy as a failure would block every pull request that
   touches a Rust file; reading it as a pass would let a cell that ran nothing
   go green.

Failure reaches `ci-gate` through the existing fold — `lint` →
`_package-ci.yml` → `_area-ci.yml`'s `package-ci` → `ci.yml`'s `area-ci` →
`ci-gate` — and the guard adds **no** top-level job. A planned guard cell that
never ran is the owning area's `coverage-audit` to catch: `status_cells`
reports it `MISSING`, and a companions-only cell whose sole companion went
unreported is `Fail`, because such a cell evidenced nothing at all.

#### What the scan does not cover

The scan is a bounded source-policy check, not a proof that every archived
target is portable. `SKIPPED_DIRS` excludes `target`, `.git`, `node_modules`,
`.gitnexus`, `examples`, `fuzz`, `features`, `fixes`, and — the broad one —
`scripts`. Each entry carries its reason in
`test_toolkit::archive_guard::SKIPPED_DIRS`.

**`scripts` is not unexecuted.** `repo-deps` runs from an archive like every
other member; its baked `CARGO_MANIFEST_DIR` sites happen to resolve on the
hosted native consumers because those share the producer's checkout path.
Tightening that gap and repairing the affected script tests is separate work.

#### Evidence

**Guard execution is not reusable.** Lint cells are already `reusable: false`,
so no receipt machinery was added. Reuse would need the cell's identity to
include every scanned file's contents, the exemption-maintenance inputs, and
the guard's own implementation, and package-local source identity cannot
represent a repository-wide scan.

`just ci-local` runs the guard only when the plan has an *executing*
`ubuntu-latest` lint cell for the package carrying the `archive-path-guard`
companion — a prohibited cell never launches it — through the same
`companion_suites.py` entry point CI uses, and skips the package's own Clippy
on a companions-only cell exactly as CI does. On a host that is not
`ubuntu-latest` it prints that the planned `ubuntu-latest` execution **remains
outstanding**: a local pass proves the source policy holds in that tree and is
not the Linux execution the plan scheduled. Both local plan displays
(`scripts/ci-plan-render.rs` and the `jq` fallback in `ci-local.just`) state
the guard's intent from the dispatch cells in one of three sentences — a
full-tree scan planned, prohibited, or no guard execution planned — and
describe the plan, never a scan result.

Selection follows ownership. `scripts/**` and `tools/test-toolkit/**` are their
owners' package directories, so ordinary source ownership already selects them.
`SUITE_OWNER_PREFIXES` / `SUITE_OWNER_PATHS` carry only what lies outside a
member directory, plus the two owners' own manifests:

| changed input | selects |
|---|---|
| `.github/ci/schemas/contract.json` | `repo-deps`, `test-toolkit` |
| `.github/ci/**` (otherwise) | `repo-deps` |
| `scripts/Cargo.toml` | `repo-deps` |
| `docs/deployment.yaml`, `dist-workspace.toml`, `about.toml`, `.github/distribution/build-images.json`, `.github/distribution/rollout.json` | `repo-deps` (its `distribution` companion suite reads them) |
| `just/distribution.just`, when the change alters what `distribution-test` runs | `repo-deps` |
| `.github/workflows/**` | `test-toolkit` |
| `tools/test-audit/**`, `pnpm-lock.yaml`, `pnpm-workspace.yaml` | `test-toolkit`; `tools/test-audit/justfile` only when the change alters what `test` or `typecheck` runs |
| `tools/test-toolkit/Cargo.toml` | `test-toolkit` |

`contract.json` names two owners because it is read by a Rust test
(`ci_workflow_contracts`) as well as by `test_schema.py` — its field contract
exists for exactly that cross-language assertion, so a change selecting the
Python half alone would leave the agreement it encodes unverified where it is
consumed. It is named exactly rather than by a `schemas/` prefix: the directory
also holds its own `README.md` and is where an unrelated future schema would
land, and neither is an input the Rust suite reads, so those keep the
`.github/ci/**` selection of `repo-deps` alone.

A trigger selection is narrower than a source change: the changed path says
nothing about the owner's public API, so it contributes no reverse
dependencies and no dependent seam, and the owner's area reports
`changed suite input owned by package(s) …` rather than a source change.
No path selects the full workspace; `workflow_dispatch` / `--all` remains the
only full-scope route.

The build owner's artifact publisher is not in that table because it needs no
row: it is a Node module under `scripts/`, so a change to it selects
`repo-deps` by ordinary source ownership, and its `SUITE_REGISTRY` entry
`artifact-publisher` (with the Node toolchain the `tools/test-audit` suites
declare) is what schedules its suite, `node --test
'scripts/ci/artifacts/*.test.cjs'`. That suite covers the per-record
coordinator, the publication ledger, and the owner aggregate AC8 is read from.
The consumer's build-status check is likewise a `repo-deps` companion,
`test_build_status.py`, run through `scripts/ci/suite_runner.py`.

### CI helper runtime floors

The Python CI helper suite supports Python 3.9 and later. macOS cross-host
orchestration supports `/bin/bash` 3.2, including empty argument lists under
`set -u`. Native Windows script generation quotes arguments for PowerShell;
Unix script generation quotes them for Bash.

## Evidence authority and retirement

Use [evidence ingestion and recovery](../../docs/cicd/evidence-ingestion.md)
for main re-checks and protected recovery. The
[cutover guide](../../evidence-client/docs/cutover.md) covers notes bootstrap,
pausing, R2 activation, and rollback. The
[retirement guide](../../evidence-client/docs/retirement.md) covers exact
inventory and apply dispatches for the legacy demonstration service.
