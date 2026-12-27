# Operating the CI planner

This page is for whoever keeps CI planning healthy. It explains how a
calculated selection is looked up, reused, and published, why a lookup can
miss and what each miss costs, how to find and repair a conflict, how stored
selections are swept, what each caller does with selections, how the
planner binary that hosted CI runs is pinned, updated, and recovered, and how
to read and review the report's candidate selections.

For the library calls and command flags behind each step, see
[Reusing a selection](plan-reuse.md). For the install step itself, see
[Installing the planner in CI](installation.md). For how the planner picks
cells, see [How the CI planner works](overview.md).

> **Not yet live: the first planner release and its pin.** Everything on
> this page is built and tested. One production rollout step has not
> happened yet: no `ci-planner-cli` release has been published, so
> `.github/ci/ci-planner-pin.json` does not exist. Until the first release
> is published and its pin is committed to `main`, the `ci.yml` scope job
> builds the planner from the checkout it is planning and prints a warning
> saying so. The other hosted jobs that install the planner (promotion and
> release publication) fail at their install step. Once `main` has a pin,
> nothing is built from source: a broken pin fails the scope job. See
> [Pin the first release](#pin-the-first-release).

## Terms used on this page

- A **selection** is the resolved plan the planner calculated for one
  request: every `{package, environment, gate}` cell the change requires.
  The **pristine selection** is that plan before any evidence is applied
  and before any host's local bans are checked.
- The **runnable plan** is what a run actually dispatches: the selection
  with current evidence applied, so some cells are reused and the rest
  execute.
- A **planning context** is a small JSON document that names everything a
  selection depends on (repository, base, head, tree, the changed paths, the
  event, overrides, the planner and policy identity, and more). The SHA-256
  of its canonical text is the **lookup key**.
- A **lookup record** (`rb/plans/context/sha256/<key>.json` in the evidence
  bucket) says which stored selection answers one key. The selection bytes
  themselves are stored by content at `rb/plans/sha256/<selection sha256>`.
- A **conflict marker** (`rb/plans/conflicts/sha256/<key>.json`) records that
  two producers published different selections for the same key.
- A **candidate** is a selection a reader found for a key: the published
  lookup record, or a matching submission still waiting in the public inbox.
- The **public inbox** is the set of create-only Git refs under
  `evidence/inbox/` that hosts push their submissions to. A
  **selection-only submission** carries a selection and its claim and no
  test outcome.
- **Protected ingestion** is the set of GitHub Actions jobs that hold the
  bucket's writer credential (the `evidence-operator` environment). They are
  the only writers of selections, lookup records, and conflict markers.
- The **evidence authority** (`notes`, `paused`, or `r2`) is read from
  canonical `main` and decides where evidence lives. Selections are shared
  only under `r2`; under `notes` or `paused` every caller calculates and
  nothing is published.
- The **pin** (`.github/ci/ci-planner-pin.json`) names the one published
  planner release hosted CI installs.

GitHub Actions terms: a **job** is one machine's worth of steps in a
workflow run; an **artifact** is a file bundle a job uploads to its run so a
later job or workflow can download it; a **dispatch** is a run started by
hand (or by `gh workflow run`) rather than by a push or pull request.

## What you can do

| Task | Where |
| --- | --- |
| Understand why a run calculated instead of reusing | [When a lookup misses](#when-a-lookup-misses) |
| Find and repair a conflict | [Conflicts](#conflicts-find-and-repair) |
| See what a change to the planner does to a real pull request | [Replay a real change](./overview.md#replay-a-real-change) |
| Check what a sweep did with stored selections | [How stored selections are swept](#how-stored-selections-are-swept) |
| Know what a push publishes in each hook mode | [What the pre-push hook does with selections](#what-the-pre-push-hook-does-with-selections) |
| Know which runs look up or publish | [Which callers look up and publish](#which-callers-look-up-and-publish) |
| Pin, update, or roll back the hosted planner | [The pinned planner](#the-pinned-planner) |
| Read or review the run report's candidate selections | [Candidate selections](#candidate-selections) |

## How an ordinary lookup flows

The flow below is one scope job under the `r2` authority, followed by what
protected ingestion does with a selection a producer hands over. The lookup
branch runs on pull requests; the handoff branch runs for the producers (a
push run on `main`, or the pre-push hook), never for a pull request's own
run. Every arrow that can fail falls back to calculating, never to running
less.

```mermaid
flowchart TD
    Request["Request: change, event, overrides"] --> Context["ci-planner context<br/>writes the planning context"]
    Context -->|unpublishable| Calculate
    Context -->|lookup key| Lookup["evidence-client plan candidates<br/>R2 lookup record and open inbox"]
    Lookup --> Admit{"ci-planner resolve<br/>admits a candidate?"}
    Admit -->|hit| Reuse["Reuse the stored selection bytes"]
    Admit -->|miss| Calculate["Calculate: cargo metadata and select"]
    Reuse --> Verify["evidence-client verify<br/>current evidence per cell"]
    Calculate --> Verify
    Verify --> Apply["ci-planner apply --verification<br/>bound evidence decisions"]
    Apply --> Bans["Local bans<br/>developer hosts only"]
    Bans --> Project["Projection: rows and dispatch"]
    Calculate -.->|pristine selection and claim| Handoff["Selection handoff:<br/>push-run artifact or hook inbox submission"]
    Handoff --> Ingest["Protected ingestion"]
    Ingest --> Record{"Lookup record<br/>for this key?"}
    Record -->|none| Publish["Publish the lookup record"]
    Record -->|same selection| Already["Already published"]
    Record -->|another selection| Marker["Write the conflict marker"]
```

Step by step:

1. **Context.** `ci-planner context` writes `context.json` and prints the
   key, or says why the request may not share (for example, a manual `full`
   run). It reads a fixed list of policy files and the head's Git objects;
   it runs no Cargo and no toolchain.
2. **Candidates.** On a pull request with a key, `evidence-client plan
   candidates` reads the lookup record, its selection bytes, and the
   conflict marker from the bucket (read-only credential), plus every
   eligible open inbox submission for the same key, and writes them to one
   snapshot file. A source it cannot read is recorded in the file, not
   treated as empty.
3. **Resolve.** `ci-planner resolve` checks every candidate and either
   reuses one candidate's exact bytes (a **hit**) or calculates (a **miss**,
   with a named reason). The scope job installs the Rust toolchain only when
   it has to calculate.
4. **Verify and apply.** `evidence-client verify` decides, per cell, whether
   qualifying evidence exists now. `ci-planner apply --verification` applies
   that decision only after checking it was made for these exact selection
   bytes, this context, and this scope.
5. **Local bans.** A developer host's execution bans
   (`<home>/.rusty-biscuit/ci-constraints/`) are checked against what the
   host would still execute. Hosted CI never reads them.
6. **Projection.** The runnable plan is projected onto dispatch rows and
   uploaded as `ci-resolved-plan-<attempt>`, which every later job reads.
7. **Handoff and publication.** A trusted producer hands its pristine
   selection to protected ingestion, which stores the bytes first, then
   creates the lookup record only if none exists. A disagreeing selection
   leaves the first record in place and writes the conflict marker.

The pre-push hook does the same in process, except that it skips step 2: it
never looks anything up, so every selection it plans is a calculation
([why](#which-callers-look-up-and-publish)). Its handoff is a selection-only
inbox submission.

## The stored selection and the runnable plan

What is stored and shared is always the **pristine selection**. What runs is
the **runnable plan**, derived again in every run from the pristine
selection and that run's current evidence.

They are kept apart because they change for different reasons:

- A selection depends only on the planning context: the same commit, diff,
  event, and policy always need the same cells. Sharing it is safe because
  its key names every input.
- Evidence changes between runs. A cell that was reusable yesterday may
  have a failing result today; a cell that had no proof an hour ago may have
  one now. If the stored selection already had yesterday's evidence baked
  in, a reader would inherit a stale decision.
- Local bans are one host's policy (for example, "never run Windows tests
  from this laptop"). They are never shared scheduling policy, so they must
  never reach a stored selection.

So evidence can **remove** a cell from execution (it is reused) or
**restore** it (a later failure or rejection makes it execute again) without
the stored selection changing by a byte. For example, a pull request reuses
a published selection that plans `sniff`'s L1 cell on `macos-latest`. The
first run finds a qualifying pass and reuses the cell. A later run of the
same head, after that pass was rejected, gets the same selection bytes from
the same lookup record, but its verify step returns no acceptance, so the
cell executes. The applied plans differ; the stored selection does not.

A hit therefore never means "skip this work". It only means "skip
recalculating which work there is".

## When a lookup misses

A miss means the planner calculates the selection itself. It never removes
work: the calculated selection is the same one a hit would have supplied,
and current evidence is applied to it the same way. The cost is time:
installing the pinned Rust toolchain on the runner, then running `cargo
metadata` and the full selection.

The planner reports the miss in three places:

- one stderr line from `ci-planner resolve`, for example
  `ci-planner: selection calculated: absent: no selection is recorded for this context`;
- the `miss` member of `resolution.json` (`ci_planner_resolution`), with a
  `code` and a `detail`;
- the scope job's summary, whose scope-source row ends with
  `selection calculated (<detail>)` or `selection reused from <source>`.

When that line ends with `it is not shared (analysis-unavailable)`, the search
for affected tests did not finish and
[ordinary scope](../../docs/cicd/test-inputs.md#when-a-package-never-narrows)
was planned. The line before it says why. Usually nothing is wrong with the
plan, and the run only does more than it had to. The exception is a line that
begins `not every package that compiles a changed file is known`: Git could not
supply a commit's files, so a package that
[compiles a changed file from another directory](docs/cicd/test-inputs.md#a-file-that-a-package-compiles)
may be missing. Fetch the base commit and plan again. If either repeats, look at
the scope job's duration, or at whether its checkout has the base commit.

Every code, what it means, and the order the planner checks them in is in
[Miss reasons](plan-reuse.md#miss-reasons). Most misses are normal and need
nothing from you:

| Code | Normal? | What to do |
| --- | --- | --- |
| `unpublishable` | yes: the request never shares | nothing |
| `post-merge-fresh` | yes: every push and re-check calculates | nothing |
| `absent` | yes, usually: no producer published for this key yet | if it is constant, see [Why hook selections can miss](#why-hook-selections-can-miss) |
| `stale-policy` | yes: an approval or exclusion changed since the record was made | nothing; the next publication for a new head is current |
| `unavailable` | yes, when rare: a source could not be read | if it repeats, check the bucket read credential and the inbox listing ([evidence operations](../../evidence-client/docs/operations.md)) |
| `invalid` | no: a candidate failed a check | read the `detail`; a damaged or missing object under `rb/plans/` is swept or replaced by the next publication |
| `disagreement` | no: candidates for one key name different selections | treat as a conflict ([below](#conflicts-find-and-repair)) |
| `conflict` | no: the key is fenced by a marker | [repair the cause](#conflicts-find-and-repair) |

### Why hook selections can miss

The key binds the planner's **implementation digest**: a hash of the
planner's own sources, compiled into the binary. Hosted CI runs the pinned
release; the pre-push hook links the planner built from the developer's
checkout. A selection the hook submits is only found by CI when the two were
built from the same planner sources. After a planner source change lands on
`main` and before the pin moves to a release containing it, hook
submissions and CI use different keys, and every pull request lookup is
`absent`. That costs a calculation per run and nothing else.

To compare, read `implementation_sha256` from both sides: the pin's
`compatibility` member holds the pinned one, and on a developer host
`bash scripts/ci/ci-planner.sh calc compatibility --json` builds the same
planner sources the hook links and prints theirs.

## Conflicts: find and repair

A conflict means two trusted producers calculated **different** selections
for the **same** key. Because the key names every input, that should be
impossible; when it happens, one of them is wrong, and reusing either could
schedule the wrong work. So the protected writer keeps the first lookup
record untouched, writes an immutable conflict marker at
`rb/plans/conflicts/sha256/<key>.json` naming both selections and both
producers, and from then on every reader treats that key as a `conflict`
miss and calculates.

Readers also refuse to reuse when the candidates they can see disagree with
each other before ingestion has run (for example, two open inbox
submissions): that is the `disagreement` miss, and ingestion turns it into a
marker when it publishes the second one.

### Find one

| Where | What it shows |
| --- | --- |
| Evidence ingestion run, job log | `hosted ingest: selection conflict for context <key>: …` or `inbox-conflict: <ref>: context <key> already names selection …` |
| Evidence ingestion run, summary | the **Shared selections** list, with outcome `conflicted` |
| The `inbox-ingest-<attempt>` artifact | an entry with `"publication": "conflicted"` |
| A pull request's scope summary | `selection calculated (conflict: producers disagreed on this context; reuse is disabled)` |

To read the marker and both candidates for a context, with the bucket's read
credential configured, collect the snapshot yourself:

```sh
evidence-client plan candidates --context context.json --snapshot-out snapshot.json
jq '.conflict' snapshot.json
```

`context.json` is the scope job's own `ci-planner context` output, or one
you produce with the same flags.

### Repair it

1. **Do not delete the marker.** It is the only record that the two
   producers disagreed, and the maintenance sweep never deletes it.
2. **Find why the two selections differ.** Download both selections (the
   marker names their digests; the bytes are at `rb/plans/sha256/<digest>`)
   and compare them. Typical causes are a planner that reads an input its
   key does not bind, or a host-dependent behavior (one producer is a
   developer host, the other a hosted run).
3. **Fix the planner or the policy.** A planner fix changes the
   implementation digest, and a policy fix changes the policy digest; either
   gives every corrected request a **new key**, which the marker does not
   fence.
4. **Nothing waits for the repair.** Each caller still calculates from
   trusted inputs, so CI keeps planning correctly in the meantime.

A marker fences one exact context: one base, head, tree, and event. The next
commit on the same pull request has a new key and is not affected. A
conflict that recurs on new commits is the signal that the planner or
policy needs the fix in step 3.

## How stored selections are swept

The retention sweep that a dispatch of **Evidence maintenance** runs also
cleans `rb/plans/`. In short:

- a **lookup record** is deleted 14 days after a later lookup in its group
  (same repository, integration ref, event, request mode, and exact base)
  names a descendant head;
- **selection bytes** are deleted only after two complete sweeps at least
  24 hours apart found nothing citing them. Coverage anchors, historical
  anchor certifications, run records, promotion boundaries, release
  manifests, and every remaining lookup record cite plans, so a plan any of
  them names is preserved;
- a **conflict marker** is never deleted;
- any unreadable or unexpected object under `rb/plans/`, or in a citing
  area, withholds **every** plan deletion in that sweep (cell records and
  blobs are still swept).

The sweep's certificate (`rb/maintenance/certificates/<sha256>.json`)
carries a `plans` block saying that `plans/` was covered, the lookup, byte,
and conflict counts, and any `withheld` reasons; the
`retention-sweep-<attempt>` artifact holds the same summary. The workflow
refuses to sweep with a pinned evidence client that does not classify
`plans/`, so an old client can never delete what it does not understand.

A deleted lookup or plan costs the next request one calculation, never
work. One consequence to know: lookups supersede each other only within the
same exact base, and each push to `main` usually has a different base (the
previous tip), so `main`'s push lookups mostly stay. Nothing looks them up,
so they cost storage and nothing else.

The full rules, with examples, are in
[Retention: plans](../../evidence-client/docs/retention.md#plans).

## What the pre-push hook does with selections

The hook (`ci-push`) reviews every branch update a push carries and
calculates each one's selection in process. After a successful review, and
before any gate runs, it submits **HEAD's pristine selection** as a
selection-only inbox submission, in every mode:

| `RUSTY_BISCUIT_PRE_PUSH` | Selection submission | Then |
| --- | --- | --- |
| `auto` (default) | submitted | `strict` when the push starts a CI run, otherwise stops |
| `strict` | submitted | runs the gates and blocks on failure |
| `warn` | submitted | runs the gates; an ordinary test failure does not block |
| `scope-only` (and the deprecated `off`) | submitted | stops: no gate runs and no outcome is published |

In `scope-only` the selection-only submission is the push's whole
contribution: it carries no test outcome and proves nothing by itself, but
it lets the pull request's scope job reuse the selection instead of
calculating it.

The hook **withholds** the submission, and prints one line saying why
(`No selection is submitted for <head>: <reason>.`), when:

- the evidence authority is `notes` or `paused`;
- the authority is `r2` but the activation decision does not write;
- the planning context is unpublishable, which for the hook means the remote
  is not this repository on GitHub (`anonymous`);
- the search for the tests a change affects ran out of time or could not read a
  commit, so another host might plan less
  (`its selection may differ on another host (analysis-unavailable)`);
- the selection's claim cannot be built;
- the checkout was planned in place and changed while it was planned (an
  edit may have reached the selection), for example
  `the checkout changed while it was planned (the checkout has uncommitted changes)`;
- the host's operating system has no CI environment.

Nothing is submitted when the review is blocked (the push is refused), or
when the push does not update a branch to the checkout's HEAD. When a push
has several contexts (for example, one per open pull request), only the
first context's selection is submitted, and CI calculates the others.

A failed submission is advisory: the hook prints
`Selection SUBMISSION failed for …; CI will calculate scope itself.` and the
push continues.

The hook does not look up selections. Every context it plans is a push
event's, which always calculates (`post-merge-fresh`), and looking up would
need the verified inbox batch that only its evidence evaluation builds.

## Which callers look up and publish

| Caller | Looks up? | Publishes? | Notes |
| --- | --- | --- | --- |
| Pull request scope job (`ci.yml`) | yes, under `r2` with evidence credit | no | a pull request's own run never supplies a shared selection |
| Push to `main` scope job | no (`post-merge-fresh`) | yes, under `r2` when the activation writes | uploads `ci-pristine-selection-<attempt>`; `hosted ingest` publishes it as the `workflow_run` producer |
| Re-check dispatch (`mode: recheck`) | no (`post-merge-fresh`) | no | see below |
| Full dispatch (`mode: full`) | no (`unpublishable`) | no | validates the revision without reuse |
| Pre-push hook | no | yes, via the inbox, as above | `inbox ingest` publishes it as the `inbox_submission` producer |
| `just ci-seed` | no | no | proves evidence, not selections |
| `just ci-local`, `just cross-check` | no | no | plan locally through `scripts/ci/ci-planner.sh` |
| Release publication | no (`release`) | no | release requests never share |

**Re-checks do not upload their selection.** A re-check is a
`workflow_dispatch` that plans as a `push`. Protected ingestion admits a
run's selection only when the claim's event equals the run's event, so the
scope job hands over a selection only in `push` mode. A re-check still
calculates, verifies, and runs exactly like a push.

**`just ci-seed`** plans with an explicit selection, `ci-planner select
--all --environment windows-latest --environment wsl2-ubuntu`, built from
the local checkout. That request has no planning context, so it neither
looks up nor publishes. What it publishes is Level 1 **evidence** from the
test rigs, which the next push or re-check reuses through its verify step
([seeding](../../docs/topics/ci-cd.md#seed-windows-and-wsl2-level-1-proof)).

Selections reach the bucket at two points: the inbox drain that runs after
every completed CI run (`evidence-ingest.yml`), and the inbox ingestion at
the start of every post-merge run's promotion job. A selection-only
submission is published as soon as it is verified; it does not wait for its
commit to land on `main`. A failed publication leaves the inbox ref for the
next drain; a run's handoff can be replayed by dispatching **Evidence
ingestion** with `source_run_id` and `source_attempt` while the run's
artifact has not expired
([recovery](../../docs/cicd/evidence-ingestion.md#recover-publication-or-retention)).

## The pinned planner

Hosted jobs never build the planner. They install the exact release the pin
names, check it, and stop if anything is wrong. This section covers the
operator's side: making the pin, what failure looks like, and recovery. The
install step itself is in [installation.md](installation.md).

### Which pin a job uses

| Job | Pin it installs |
| --- | --- |
| `ci.yml` scope job | **canonical `main`'s**, from a separate checkout of `refs/heads/main`, even on a pull request |
| `ci.yml` promotion job | the admitted `main` tip's |
| `release-publication.yml` | the default branch's, from its own checkout of `main` |

So a pull request cannot choose the planner that plans it, and a pin edit
takes effect only once it is on `main`.

### How the pin is made and checked

The pin is generated, never hand-written, from a published release's
documents. `scripts/ci/ci_planner_pin.py generate` cross-checks the
release's provenance, the GitHub Release, the four downloaded archives, and
the binary's `compatibility --json` report, and refuses unless they all
agree and the report's plan and transport versions are the ones this
checkout's planner advertises. `check` validates a pin file:

```sh
python3 scripts/ci/ci_planner_pin.py check            # .github/ci/ci-planner-pin.json
python3 scripts/ci/ci_planner_pin.py check other.json
```

The full `generate` command line is in
[Pin a newly published release](installation.md#pin-a-newly-published-release).

### When the pin is absent or wrong

The setup action (`.github/actions/setup-ci-planner`) fails the job at the
install step, before any plan exists, and nothing is built instead. With no
pin committed, as today, the step prints:

```text
setup-ci-planner: invalid pin: .github/ci/ci-planner-pin.json: does not exist; the pin is generated from the published release by scripts/ci/ci_planner_pin.py
```

A pin that names a deleted asset fails with `asset unavailable`; changed
bytes fail with `size mismatch` or `digest mismatch`; a binary that reports
another version or compatibility report fails with `version mismatch` or
`compatibility mismatch` ([all messages](installation.md#failure-messages)).
The scope job then fails, so `ci-gate` blocks the merge; no run dispatches
work from an unverified planner.

Because the scope job installs `main`'s pin, a pull request that adds or
repairs the pin is itself planned with `main`'s current pin. While `main`'s
pin is broken, that pull request's own scope job fails as well.

### Pin the first release

This is the production rollout step that has not happened yet:

1. Publish the first `ci-planner-cli` release through the normal release
   process. It is an assets-only release with four targets (macOS and GNU
   Linux, on x86_64 and arm64) and no Windows asset. Release publication in
   this tree also installs the pinned planner, so the first release has to
   come from a `main` whose release workflow does not yet require a pin.
2. Generate the pin from that release
   ([commands](installation.md#pin-a-newly-published-release)) and run
   `ci_planner_pin.py check`.
3. Run the installed binary on Linux, macOS, and inside WSL2.
4. Commit the pin to `main`.

Until step 4, hosted scope builds the planner from its own checkout, so a
pull request is planned by its own planner.

### Update the pin after a new release

1. Wait for `ci-planner-cli-v<version>` to be published.
2. Generate and check the pin from it, as above, and smoke-test the binary.
3. Commit the new pin to `main`.

What changes once it lands:

- the implementation digest usually changes, so every key changes and the
  first pull request runs after the update are `absent` misses until new
  selections are published;
- selections published under the old digest are never found again, and the
  sweep ages their lookups out;
- hook submissions match CI again only for checkouts whose planner sources
  equal the new release's ([why](#why-hook-selections-can-miss)).

A planner source change on `main` does not move the pin by itself; hosted
CI keeps planning with the pinned release until the pin is regenerated.

### Recover from a bad release or pin

| Symptom | Recovery |
| --- | --- |
| The install step fails (`asset unavailable`, a digest mismatch, a corrupt pin) | regenerate the pin from a release whose assets are intact, usually the previous one, and commit it to `main` |
| The planner installs but plans wrongly | pin the previous good release the same way; `generate` accepts it as long as its plan and transport versions match the checkout |
| Conflicts appear after a release | see [Conflicts](#conflicts-find-and-repair); the fix is a corrected release, which changes the digest |

Moving the pin back is safe for stored data: the older release has its own
implementation digest, so it never reuses a selection the bad release
published, and whatever the older release published earlier is still
correct for it. Because the scope job installs `main`'s pin, the repairing
pull request's own scope job fails until the repair is on `main`; how such a
change reaches `main` is decided by the repository's branch protection, not
by the CI code.

## Candidate selections

When a pull request changes code that ships, CI runs every test of the changed
package. The planner can also search for the tests that *use* the changed code,
and one day a pull request might run only those. This section is about finding
out whether that would be safe. Today the search result, the **candidate
selection**, is only compared with what the full run found. It never decides
what runs, and no failure in it can fail a run.

```mermaid
flowchart LR
    plan[Resolved plan is published] --> full[Every test of the<br/>changed package runs]
    plan --> search[The scope job searches<br/>for tests that use the change]
    search --> doc[ci-candidate-selection<br/>artifact]
    full --> report[Run report]
    doc --> report
    ledger[candidate-misses.toml<br/>reviewed misses] --> report
```

### Read the report

A pull request's run report (the `Report CI results (advisory)` job's
summary) ends with a **Candidate selections (advisory)** section. It has two
parts: what the search proposes, and how that compares with what failed.

**Proposed selections** says which tests would run if only the proposed ones
did. It is there for every run, including one where every test passed or a
build failed, because it comes from the search alone. For example, a pull
request edits `half()` in a package `alpha`:

| package | tier | environments | tests the search named | what would run after widening | why |
| --- | --- | --- | --- | --- | --- |
| alpha | L1 | macos-latest, ubuntu-latest | `alpha::l1` `cases::halves` | every test in `alpha`<br>`alpha::l1` `cases::halves` | every L1 test of alpha: no test of it was found that uses \`half\` (alpha/lib/src/lib.rs:8)<br>tests of alpha::l1 use \`half\` (alpha/lib/src/lib.rs:8) |
| alpha | L2 | macos-latest, ubuntu-latest | no test | every L2 test (whole tier) | the whole L2 tier: no test of it was found that uses \`half\` (alpha/lib/src/lib.rs:8), and no L2 test of alpha is certain to run in every environment |
| alpha | browser | macos-latest, ubuntu-latest | no test | no test | no change was found to reach this tier |

Read a test as its test binary followed by its name: `alpha::l1`
`cases::halves` is the test `cases::halves` in the package's `l1` test
binary, and `alpha` alone is the library's own unit tests.

**Widening** is the safety margin. When the search cannot follow part of a
change, the proposal grows from single tests to a whole test binary, or to
every test of the tier. The last column says why, widest first. A change to a
manifest, `Cargo.lock`, or a shipped file that is not Rust always proposes the
whole tier. So does an edit no test was found for. A proposal with too many
tests for one test filter names their whole binaries instead, and says so.

The lines above the table name each package that could not be searched, with
the reason (the search has 120 seconds for the whole change), and each package
whose search was limited. A package that could not be searched has no row. The
sentence before the table names the revision and the plan the proposals are
for, and the artifact that holds all of them: a cell lists 10 tests and the
table 40 rows before the rest become a count. When no shipped code changed,
one sentence says so and both parts are absent.

**Compared with this run's failures** puts each failed test of a changed
package in one state:

| State | What it says about running fewer tests |
| --- | --- |
| inside candidates | the search named the test, so it would have run |
| caught by widening | the search did not name it, but the planner would have added it because the search could not account for everything |
| possible miss | it would not have run; nobody has said yet whether the change caused the failure |
| confirmed miss | a possible miss that a review attributed to the change |
| not comparable | there is no result to compare: a test report is missing, a build failed, a test left no result, the environment cannot run the tier, or this run reused the cell |

For example, suppose three tests fail after the edit to `half()`:

```text
| possible miss      | alpha/ubuntu-latest/L1 | alpha::l1::other::fails    | not reviewed |
| caught by widening | alpha/ubuntu-latest/L1 | alpha::tests::unit         |              |
| inside candidates  | alpha/ubuntu-latest/L1 | alpha::l1::cases::halves   |              |
```

Only the first needs attention.

A run with no failed test is evidence too, but weak evidence: it shows only
that nothing was missed because nothing failed.

### Review a possible miss

A possible miss is a question: did this change cause the failure? A flaky test
or a broken runner is not a miss.

1. Read the failure in the run, and check whether the test passes on the base
   commit.
2. If the change caused it, find what the search could not see. Common causes
   are a call through a trait object, a value registered at run time, or a call
   made only inside a macro.
3. Add an entry to `.github/ci/candidate-misses.toml`:

   ```toml
   schema_version = 1

   [[miss]]
   run = "31000000000"
   package = "alpha"
   environment = "ubuntu-latest"
   gate = "L1"
   binary = "alpha::l1"
   test = "other::fails"
   cause = "half() is called through a trait object"
   attributed = true
   ```

   `run` is the number in the run's URL. `binary` is the part of the failed
   test's name before the test's own path. Set `attributed = false` when the
   change did not cause the failure: the report then keeps the test a possible
   miss and shows your cause, so nobody reviews it again.

Every field is required. If the file cannot be read, the report prints the
problem and marks nothing as confirmed; the other states are unaffected. An
entry that matches nothing in a run is ignored.

The report reads the file from the commit it tested, so an entry added later
does not change an old report. To see the effect, render the report again
while the run's artifacts exist (3 days):

```sh
gh run download 31000000000 --dir run     # one directory per artifact
plan=run/ci-resolved-plan/resolved-plan.json
cargo run -p repo-deps --no-default-features --bin ci-rollup -- summarize \
  --plan "$plan" --plan-sha256 "$(shasum -a 256 "$plan" | cut -d' ' -f1)" \
  --candidate-selection run/ci-candidate-selection/candidate-selection.json \
  --results run/ci-results-alpha/ci-results-alpha.json   # repeat for each area
```

`--candidate-misses FILE` reads another ledger than the committed one.

### Search a change yourself

Add `--candidate-out` to any pull-request selection:

```sh
bash scripts/ci/ci-planner.sh calc select --candidate-out candidate-selection.json \
  --base "$(git merge-base origin/main HEAD)" --head "$(git rev-parse HEAD)" \
  --event pull_request --plan-out plan.json -- alpha/src/lib.rs
```

The plan, its digest, and the command's output are the same with and without
the option. List every changed path: a difference that is not listed makes
every package `unavailable`. To describe a plan you already have instead of
selecting again, pass it as `--candidate-plan plan.json` with the same base,
head, and paths; the scope job does this, so that the document names the plan
the run dispatched.

The document lists, for each package whose shipped code changed:

| Field | Meaning |
| --- | --- |
| `unavailable` | why the package could not be searched; the other fields are then absent |
| `binaries` | every test binary the package has |
| `search_limits` | what the search could not follow |
| `tiers[].gate`, `tiers[].environments` | the plan's cells the proposal is for |
| `tiers[].candidates` | the tests the search named |
| `tiers[].whole_tier`, `tiers[].selection` | what would run after widening: every test of the tier, or these |
| `tiers[].reasons` | why each part was chosen, the widest first: whole tiers, then whole binaries, then single tests. The first 12 are listed and the rest counted |

`plan_sha256` and `head` tie the document to one plan. The report refuses a
document that names another.

### What a proposal to run fewer tests must show

Do not let a candidate selection decide what runs because the report has been
quiet for a while. A proposal to do so must answer these three questions with
recorded evidence.

1. **How are silent gaps found?** The dangerous error is a search that finds
   nothing and reports no limit, because it looks like an answer. It has
   happened: for commit `5a62dca7d`, the search for a new function in
   `simplified-schema` reached no test and reported no limit. Widening now runs
   the whole test binary that compiles such a function, but that guards only
   the binaries that compile the file, not integration tests that call it
   through the library. Waiting for an unlucky failure is too slow a way to
   find the rest. Show a method that looks for them, such as breaking changed
   functions on purpose and checking that every test that then fails was
   selected, and report how many it found.
2. **How are callers in other packages counted?** The search stops at the
   changed package, and the comparison covers only that package's own tests. A
   pull request does not run the tests of unchanged dependents either, so a
   break there appears in neither. Show how often a change breaks a dependent's
   tests, and which run catches it.
3. **How are macOS failures covered?** The push that merges a change
   restores the Linux tests its pull request left out, and runs Windows and
   WSL2. No macOS cell runs there. A macOS-only failure in a test
   the pull request left out would be seen by nobody. Show what runs those
   tests on macOS, and when.

State the number of runs, packages, and failures behind each answer, and how
many cells were not comparable: a cell without results supports neither side.
