# Hosted cells: artifacts and their protected import

A **hosted cell** is a `{package, environment, gate}` cell that ran on a
GitHub-hosted runner during a run of `.github/workflows/ci.yml`: a pull
request's run, or a run of `main` (the post-merge `push` run, the nightly
`schedule` run, or a manual `workflow_dispatch` run). This page explains how
such a cell's result becomes bucket evidence without the job that produced it
ever holding a bucket credential. Read it
before you change `hosted emit`, `hosted ingest`, the `evidence_client::hosted`
module, or the workflow jobs that call them.

Some background terms:

- An **artifact** is a zip archive a workflow job uploads with
  `actions/upload-artifact`. GitHub keeps it with the run and lists it, with
  its size and (for newer uploads) its SHA-256 `digest`, through the REST API.
- An **envelope** is the one JSON document `hosted emit` writes for a cell:
  the cell's observation plus the environment and head it was observed at.
- The **protected import** is `hosted ingest`, run by a job on the default
  branch (for example one triggered by `workflow_run`), which is the only
  place the writer credential (`EVIDENCE_R2_*`) exists.

## How a hosted result reaches the bucket

```mermaid
sequenceDiagram
    participant PR as CI job (no credential)
    participant GH as GitHub Actions
    participant Ingest as protected ingest job
    participant R2 as evidence bucket
    PR->>PR: run the gate, stage JUnit and completion
    PR->>PR: hosted emit (writes observation.json; in proof mode with its attempt proof)
    PR->>GH: upload observation-, junit-, completion-, status- (and attempt-proof-) artifacts
    GH-->>Ingest: run completed
    Ingest->>GH: read the run, its pull request or main's tip, its commit, its artifacts
    Ingest->>Ingest: check every binding and digest
    Ingest->>R2: append accepted evidence under prs/<n>/ or main/
```

The CI job never writes to the bucket and never decides what is
trusted. Everything the import accepts is checked against what GitHub's own
API reports about the run, never against what an artifact claims about
itself.

## Writing a cell's envelope: `hosted emit`

```sh
evidence-client hosted emit --plan plan.json --cell alpha/ubuntu-latest/L1 \
  --stage target/junit --completion completion.json --gate-outcome success \
  --run-id "$GITHUB_RUN_ID" --attempt "$GITHUB_RUN_ATTEMPT" \
  --workflow "$GITHUB_WORKFLOW_REF" --out observation.json
```

The envelope is byte for byte what `scripts/ci/hosted_observations.py emit`
wrote (the frozen copies under `tests/fixtures/hosted/emit/` prove it). It
needs no credential and reads no evidence authority. A refusal is exit 1,
removes any file already at `--out`, and never changes the cell's own
verdict: the gate step already passed or failed on its own.

A cell earns **no** envelope when:

| Situation | Why |
| --- | --- |
| the gate step ended other than `success` or `failure` (cancelled, skipped, empty) | interrupted work is not an observation |
| the gate is not `L1`, `L2`, or `browser` | other gates produce no report |
| the checkout's `HEAD` is not the plan's `head` | an observation binds to the revision the plan names |
| a `success` has no completion record, or one for another cell, run, or attempt | a pass must be proven complete |
| a `success` whose report records a failure, or a `failure` whose report records none | the outcome would be contradictory or not attributable to a test |
| the staged report is missing, unreadable, or the cell is partial | there is nothing to cite |
| a maintenance-bearing cell stages no case results (`companions/<gate>/<package>/companions.json`), or results that do not match the plan | its maintenance checks are unproved, whatever Cargo or Bash exited with |

A maintenance-bearing cell (see
[Maintenance cells](qualification.md#maintenance-cells)) cites its staged
case results among its reports, after any nextest report, and its cell's
`report` names them. Its proof depends on what the cell runs:

| Cell | `proof` |
| --- | --- |
| ordinary or mixed (Cargo plus cases) | `nextest_version` and `target` together, the nextest `expected_listing_digest`, and the `completion_record_digest`; the completion record must name a nextest version |
| companion-only (cases, no Cargo) | no `nextest_version` or `target`; `expected_listing_digest` is the digest of the staged case listing `companions/<gate>/<package>/companions-expected.json`, and the completion record needs no nextest version |

Import retains whichever listing the proof names, so both shapes keep their
listing and completion bytes.

`--workflow` takes `GITHUB_WORKFLOW_REF` (`owner/repo/.github/workflows/ci.yml@ref`)
and records only the path, `.github/workflows/ci.yml`. `--host-os` and
`--host-kernel` default to this host's description.

### Envelope versions

`hosted emit` writes a **version 1** envelope unless it is given
`--envelope-version 2`. A **version 2** envelope adds an `attempt_proofs`
map holding the cell's attempt proof: what the run established beyond its
observation, such as the clean checkout it ran in, how it executed, and what
it covered (see [contracts.md](contracts.md#attempt-proofs)). A version-2
envelope with no proof has an empty map.

The proof comes from a **capture**: `capture begin` binds the cell and the
checkout before the gate (see [recording.md](recording.md)), and
`hosted emit` finishes it after the gate, against the same reports,
completion record, and producer status the job uploads. A capture is
carried only by a version-2 envelope, so these flags are refused with
version 1:

```sh
evidence-client capture begin --plan plan.json --cell alpha/ubuntu-latest/L1 \
  --mode native --checkout "$PWD" --isolation disposable-checkout \
  --output target --staging "$RUNNER_TEMP/capture/staging"     # prints {"session": …}

evidence-client hosted emit --envelope-version 2 --plan plan.json \
  --cell alpha/ubuntu-latest/L1 --stage target/nextest/ci-reports \
  --completion completion.json --status status.json --gate-outcome success \
  --run-id "$GITHUB_RUN_ID" --attempt "$GITHUB_RUN_ATTEMPT" \
  --workflow "$GITHUB_WORKFLOW_REF" --out observation.json \
  --capture-staging "$RUNNER_TEMP/capture/staging" --capture-session "$SESSION" \
  --rust "$(rustc --version)" --nextest 0.9.100 \
  --target x86_64-unknown-linux-gnu --profile test --linker cc
```

A capturing workflow sets `PYTHONDONTWRITEBYTECODE: "1"` in its
workflow-level `env:`, so no step writes `__pycache__` into the checkout the
capture checks; the WSL2 workflow also lists it in `WSLENV`, the only way a
host variable reaches the guest (see
[recording.md](recording.md#before-launch-begin) for why). A
`tools/test-toolkit` contract test fails when any step of a capturing job
could write bytecode.

The compiler, target, profile, flags, Cargo configuration, linker, and
runner tools passed to `hosted emit` are what
[`capture observe`](cli.md#capture-observe) printed on the runner after
its provisioning steps, never copied from the plan's environment record
(see [recording.md](recording.md#observing-the-execution)). The test job
observes with `--profile test` and the capabilities it provisions
(`--provides ai-provider-stubs --provides l2-serial`); when the observation
is withheld, the step fails and the cell's envelope is written without a
proof.

An archive run adds `--archive-build-key`, `--archive-sha256`, and
`--archive-verdict verified|rejected` (all three or none). Its build
settings are the verified manifest's `identity`, and it observes only its
runner tools (`capture observe --tools-only`), as the WSL2 guest does. A gate that
failed finishes a **failing** proof, which is kept like a passing one. When
the capture cannot finish (for example the checkout changed), the envelope
is still written, without a proof, and the reason is printed as a
`::warning` annotation: the observation is never lost to its proof, though
under a reporting plan (version 11, 13, or 15) a pass without one is unproved.

A cell of any test tier that the plan narrowed to some of its tests is emitted
the same way. The job passes `--filter` with the cell's `test_filter` to
`capture begin`, and the observation and proof carry that filter with the
plan's `filter_kind`, so ingestion files the result under the narrowed cell's
own key and it never stands for the whole tier. For example, a job that ran
two of an L2 cell's tests stores under `narrowed-test-code/<filter
digest>/tree-<tree>`; see [Object keys](input-identity.md#object-keys).

A **companion-only** cell (a Bash-only row: cases, no Cargo) gets a
[toolchain-free](contracts.md#attempt-proofs) attempt proof. It ran no Rust
toolchain, target, or nextest, so its producer passes only
`--capture-staging`, `--capture-session`, and its runner tools (`--tool`).
`--rust`, `--target`, `--profile`, and `--linker` are given together or not
at all. The proof's selection names the staged case listing
(`companions/<gate>/<package>/companions-expected.json`) as its expected
listing, and its companions cite the staged case results. It still binds the
cell's platform (including WSL2), checkout, and cases, so a Bash-only row
on WSL2 is proved by the guest's native run of those cases and by nothing
else. Qualification refuses the same proof for any cell with Cargo work
(`execution-build`).

The emitter refuses a proof that does not fit its envelope:

- its binding's cell, head, and tree must be the envelope's. Its original
  collection is set to `envelope_collection_id(...)`, the identity of the
  one-observation collection the envelope holds, because the run's own
  collection does not exist until import;
- each reference names a top-level file of the cell's `junit-` artifact
  (`junit-{package}-{gate}-{environment}/{name}`), exactly one of its two
  staged case files (`junit-…/companions/<gate>/<package>/companions-expected.json`
  or `…/companions.json`, the only nested members admitted), its completion record
  (`completion-{package}-{gate}-{environment}/completion.json`), or its
  producer status (`status-…/status.json`, which is what a companion suite's
  outcome cites), and the staged bytes must have the recorded digest and
  size.

The import reads both versions. For a version-2 envelope it checks every
proof as the emitter did, reads each cited file from the named artifact, and
then binds the proof to the run's assembled collection. Two envelopes of one
run that hold the same proof for an observation give one proof; different
proofs are rejected.

### A lint or check cell's proof: `hosted command-proof`

A lint or check cell writes no envelope, so its proof travels in its own
artifact, `attempt-proof-{package}-{gate}-{environment}`, holding one
`attempt-proof.json`. It is a separate artifact because the proof cites the
completion record, which is written after the status artifact is uploaded.

```sh
evidence-client hosted command-proof --plan plan.json --cell alpha/ubuntu-latest/lint \
  --status status.json --completion completion.json \
  --command-argv '["just","_lint","alpha"]' \
  --run-id "$GITHUB_RUN_ID" --attempt "$GITHUB_RUN_ATTEMPT" \
  --workflow "$GITHUB_WORKFLOW_REF" --out attempt-proof.json \
  --capture-staging … --capture-session … --rust … --target … --profile … --linker …
```

The check and lint jobs observe with `--profile dev`, the profile
`cargo check` and `cargo clippy` build; the lint job also passes the pinned
`zed-extension` commit with `--tool`, and its `RUSTFLAGS: "-D warnings"` is
what the verifier adds to the environment's flags for a lint cell.

The proof is of the command observation the import will assemble from the
status (and the completion record, when given; a passing command needs one).
Without a capture, or when the proof is refused, it writes nothing, removes
any file at `--out`, and exits 1 with the reason as a `::warning`.

### Proof mode in the workflows

`_package-ci.yml` and `_wsl-ci.yml` take one input, `evidence-proof`. No
caller chooses it: `ci.yml`'s scope job reads the
[activation decision](cutover.md#activate-the-attempt-proof-generations)
once and passes its `proof_writes` value down through `_area-ci.yml`, so it
is `attempt-proof` only when canonical main's authority is `r2` and its pin
advertises the attempt-proof generations.

| Value | What each producer records |
| --- | --- |
| `legacy` (default) | exactly what it recorded before: the Python emitter's version 1 envelope, and no capture |
| `attempt-proof` | the pinned client captures every check, lint, and test cell; a test cell uploads a version 2 envelope, a check or lint cell an `attempt-proof-` artifact |

In proof mode a native cell's capture binds the runner's checkout; a WSL2
cell installs the pinned **Linux** client inside the guest (no Cargo there)
and captures the guest's own clone, so its proof describes the machine that
ran the tests. If the client cannot be set up, the producer falls back to
the version 1 envelope. Every capture step is advisory: none can change a
cell's verdict, and none holds a credential. The Git-note publisher
(`hosted_observations.py publish`) reads only version 1, so proof mode is
for runs whose evidence authority is `r2`.

A second input, the required boolean `evidence-writes`, is the scope job's
`evidence_writes` output. When it is `false` (the decision is `refused`, or
it could not be read), no producer records an envelope or an attempt proof,
installs the client, or begins a capture, in either mode. Status and
completion records are still uploaded, because the area's coverage audit
reads them, and the scope job uploads a `ci-evidence-writes-refused`
artifact, which makes `hosted ingest` refuse the run (below).

## Importing a run: `hosted ingest`

```sh
evidence-client hosted ingest --repository yankeeinlondon/rusty-biscuit --run-id 123456 --repo .
evidence-client hosted ingest --repository yankeeinlondon/rusty-biscuit --recent 20 --repo .
```

`--run-id` imports one run (its latest attempt, or `--attempt N`);
`--recent N` (1 to 100) is recovery: of the newest `N` completed `ci.yml`
runs, each pull-request run and each `push`, `schedule`, or
`workflow_dispatch` run of `main`, imported independently. The command reads GitHub at
`GITHUB_API_URL` (HTTPS only) with `GITHUB_TOKEN` or `GH_TOKEN`, and writes
only when the evidence authority is `r2`.

Protected manual recovery supplies `--expected-main SHA`. The client
checks the full current main commit before writing. The protected workflow
keeps the per-attempt ingestion summary and the client stores an immutable
audit under `rb/runs/<run-id>/<attempt>/audit/`. Its environment and job
outcomes include a failed build or lost runner even if they uploaded no
test report. An expired artifact is reported as missing proof.


### What refuses a whole run

Nothing of the run is written (exit 1) unless GitHub reports all of this:

- the run is the requested ID and, with `--attempt`, that attempt;
- it is a completed run of `.github/workflows/ci.yml` in this repository
  (matched by repository ID, not name), and its event is `pull_request`, or
  `push`, `schedule`, or `workflow_dispatch` with `main` as its branch; a
  push to any other branch is refused;
- its head repository is this repository: **a fork's run is never imported**;
- for a pull-request run: it names exactly one pull request of this
  repository, whose head is the run's head SHA and branch, and `/pulls/<n>`
  agrees;
- for a `main` run: `/git/ref/heads/main` names `main`'s current tip, and
  the local `--repo` objects show the run's head is that tip or one of its
  ancestors. A head that is not, or that the objects cannot place because
  `main`'s history is missing, is refused, so `main/` receives observations
  only at a verified commit of `main`'s history;
- `/git/commits/<head>` names the tree the local `--repo` object database
  has for that head (when it has the commit at all);
- the run lists no `ci-evidence-writes-refused` artifact
  (`hosted::WRITES_REFUSED_ARTIFACT`): its scope job withheld evidence
  writes, so its status and completion records are audit records, not
  evidence. Only an artifact GitHub lists under this run and head counts.

```sh
# a post-merge run of main: the checkout needs main's full history
git fetch --no-tags origin +refs/heads/main:refs/remotes/origin/main
evidence-client hosted ingest --repository yankeeinlondon/rusty-biscuit --run-id 812 --repo .
```

#### A `main` run that tested a later tip

A post-merge or nightly run waits in a queue, and when it starts it tests
`main`'s tip at that moment, which can be newer than the commit GitHub
reports as the run's head. The run's resolved plan then names that later
head. The import accepts it only for a `main` run, and only when the local
objects show the planned head descends from the run's head and is still
`main`'s tip or one of its ancestors; GitHub's tree for the planned head
must match the local one. Every envelope must then be at the planned head.
A pull-request run whose plan names another head than its own is rejected.

```mermaid
flowchart LR
    H[run head H] -->|ancestor of| T[planned head T]
    T -->|ancestor of or equal to| M[main's tip from GitHub]
    T --> W[evidence written to main/ at T]
```

#### Which plan a rerun `main` run is read with

A pull-request run, and any run that lists it, keeps its plan in the
artifact `ci-resolved-plan`. A scoped `main` run (a push or a manual
re-check) can be rerun, so its scope job uploads the plan once per attempt
as `ci-resolved-plan-<attempt>`. When a `main` run lists no
`ci-resolved-plan` but does list a `ci-resolved-plan-<k>`, the import asks
GitHub which attempt the scope job (`Choose required work`) last ran in,
using the job listing of the attempt being imported (`--attempt`, or the
run's latest):

| Scope job in the imported attempt | Plan read |
| --- | --- |
| ran in this attempt | `ci-resolved-plan-<this attempt>` |
| retained from attempt `k` (a partial rerun) | `ci-resolved-plan-<k>` |
| ran in this attempt, but only an older attempt's plan is listed | none: rejected, never the older plan |
| retained from attempt `k`, but a plan of an attempt after `k` and no later than this one is listed | none: rejected, the job facts and artifacts disagree |
| absent, listed twice, or its plan listed twice or expired | none: rejected |

A plan uploaded by an attempt after the imported one is ignored, so
importing attempt 1 after attempt 2 ran reads `ci-resolved-plan-1` as
before.

```text
ci-resolved-plan: the producer ran again in attempt 2 and ci-resolved-plan-2 is missing; an earlier attempt's upload is stale
```

#### Which plan a rerun pull-request run is read with

A pull-request run keeps the single name `ci-resolved-plan`. When GitHub
reruns only failed jobs, the scope job succeeded and is retained, so the
plan is uploaded once. Rerunning *all* jobs runs the scope job again, and
the run then lists `ci-resolved-plan` once per attempt. The import reads the
upload that the attempt being imported is verifiably bound to:

1. If every upload holds the same plan bytes, they are one plan and it is
   read.
2. Otherwise the import collects what the attempt's own artifacts say about
   their plan. Only claims made by this run and this attempt count:
    - each observation envelope whose producer is this run and attempt names
      the plan's value (`scope_identity`);
    - each `status-*` upload whose `binding.json` names this run and attempt,
      lists the upload's members exactly, and names a producer job that
      GitHub's job listing for this attempt shows ran in it, names the
      plan's exact bytes (`plan_sha256`).
3. The plan read is the upload every one of those claims accepts. The claim
   only selects it; every artifact is then checked against that plan in
   full, as for a plan uploaded once.

The import refuses the plan, and so imports nothing of the run, when:

| Case | Rejection names |
| --- | --- |
| the attempt left no envelope or bound status, so nothing names its plan | `no verified binding of attempt <n> names one of its plans` |
| the claims accept no upload | `attempt <n>'s bindings accept none of its uploads` |
| the claims accept uploads with different bytes (for example, only envelopes, which bind the value, separate them) | `…; they cannot be told apart` |
| an upload cannot be downloaded or holds no `resolved-plan.json` | the download failure or the missing member |

For example, attempt 1 of a pull-request run planned from one merge base and
the rerun of all its jobs planned from a newer one, so the two uploads of
`ci-resolved-plan` differ. Importing attempt 2 reads attempt 2's plan,
because attempt 2's envelopes and lint status name it, wherever GitHub lists
it. Importing attempt 1 afterwards (`--attempt 1`) reads attempt 1's plan
the same way. Neither import picks an upload by listing order or age.

```text
ci-resolved-plan: the run lists it 2 times and no verified binding of attempt 2 names one of its plans
```

A rejected plan leaves nothing of the run to import. A plan that is read
still passes every head check above, which is what binds a retained plan
to this run.

#### An artifact name a rerun uploads again

Most producer artifacts carry no attempt in their name: `observation-*`,
`junit-*`, `completion-*`, `status-*`, and `attempt-proof-*`. When an
attempt is rerun, every producer that runs again uploads them again, and
GitHub lists the uploads of every attempt together. The import reads the
upload that belongs to the attempt it is importing, decided by what the
upload's content proves. It never picks one by listing order or age, and an
earlier attempt's upload is left to that earlier attempt's import.

| Artifact | How the imported attempt's upload is found |
| --- | --- |
| `observation-` | the producer attempt its envelopes name; uploads naming another attempt are passed over, and the chosen one is then checked in full |
| `junit-`, a test cell's `completion-`, and each file an attempt proof cites | the upload holding the bytes (SHA-256 and size) the chosen observation or proof recorded; uploads holding identical bytes are the same evidence |
| `status-` (lint and check) | its `binding.json`: this run, this attempt, the tested head, the exact plan bytes, and a producer job that GitHub's job listing for this attempt shows ran in it |
| a lint or check cell's `completion-` | the run and attempt the record names |
| `attempt-proof-` (lint and check) | the run attempt the proof is bound to |

For example, attempt 1 of a `main` run failed `alpha`'s Windows tests and
attempt 2 passed them. Both attempts uploaded
`observation-alpha-L1-windows-latest`, `junit-…`, and `status-…`. Importing
attempt 2 records attempt 2's passing observation with attempt 2's report;
attempt 1's failing observation was recorded when attempt 1 was imported and
is kept. The two are separate collections, and qualification orders them by
their verified attempt numbers: attempt 2 is a later attempt of the same run
and cell, so its pass supersedes attempt 1's failure and Windows can certify
on attempt 2 (see
[the resolver](qualification.md#the-resolver)).
Importing attempt 1 again after attempt 2 ran still reads attempt 1's own
uploads; attempt 2's `ci-resolved-plan-2` is not attempt 1's business and is
ignored.

A lint that failed on the rerun wrote no completion record; the earlier
attempt's record names attempt 1, so it is not paired with attempt 2's
failure, and the command is recorded as a failure without one. Likewise an
earlier attempt's command proof is not read as proof of the rerun's command.

The uploads are refused, never chosen between, when no verified identity
separates them:

- two uploads are attributed to the imported attempt;
- an upload's attempt cannot be read: an envelope that names no single
  producer attempt, or a status without a valid binding (every event's
  producers bind their statuses, so this is a run from before they did, or
  a tampered upload);
- none of a repeated observation's or status's uploads belongs to the
  imported attempt;
- no upload holds the bytes an observation or proof recorded.

```text
observation-alpha-L1-ubuntu-latest: 2 of its 2 uploads are attributed to attempt 2; they cannot be told apart
status-alpha-lint-ubuntu-latest: the run lists it 2 times and an upload cannot be attributed to an attempt, so attempt 2's is unknown: an upload holds no binding.json
```

An artifact listed once is read as before. A retained producer's single
observation therefore still names its own earlier attempt and is rejected as
`belongs to another attempt` in the later attempt's import.

### What rejects one artifact

Each artifact is then checked on its own. A rejected artifact (exit 3) is
reported and skipped; the run's other artifacts are still written.

| Check | Example rejection |
| --- | --- |
| GitHub lists the artifact under this run ID and head SHA | `observation-alpha-L1-ubuntu-latest: GitHub lists it under another run or head` |
| the archive is not expired, is the imported attempt's upload ([above](#an-artifact-name-a-rerun-uploads-again)), and is within 512 MiB | `…: has expired and cannot be imported` |
| the downloaded bytes have GitHub's recorded SHA-256 | `…: the archive's SHA-256 … is not GitHub's recorded digest …` |
| every member is a plain file with a relative path inside the archive, at most 4096 members, none over the member limit | `…: ../x is not a relative path inside the archive` |
| the envelope is version 1 or 2, of a known environment, at the run's tested head, produced by `hosted` for this run, attempt, and workflow | `…: belongs to another attempt, not 1` |
| the envelope's `scope_identity` and `base` are the run's resolved plan's (`ci-resolved-plan`) | `…: is not bound to the run's resolved plan` |
| the envelope's cell is a cell of that plan, and the one its artifact name says | `…: … is not the cell its artifact names` |
| each report the envelope cites is in the matching `junit-` artifact with the recorded digest | `…: differs from the digest the observation recorded` |
| the expected listing and completion record are the bytes the envelope's proof names | `…: differs from the proof` |
| a version-2 envelope has exactly the version-2 fields, and each `attempt_proofs` key is its observation's ID with a proof bound to it | `…: not a version-2 observation envelope: it needs exactly attempt_proofs…` |
| each file a proof references is in the named artifact with the recorded digest and size | `…: is absent or differs from the attempt proof` |
| a proof of an observation agrees with every other envelope's proof of it | `…: holds an attempt proof of … that differs from another envelope's` |

When GitHub recorded no digest for an archive (older uploads), the digest
computed here is used and recorded with `verified_by_github: false` in the
summary, so the gap is visible rather than hidden.

### Lint and check results

A `lint` or `check` cell has no report. Its `status-` artifact
(`status.json`, and the cell's `completion-` record when one exists) becomes
a **command observation**: `success` is a pass, `failure` a fail, and any
other result (cancelled, skipped) records nothing. The status must name the
cell's package, job, and environment.

When the run also uploaded the cell's `attempt-proof-` artifact for this
attempt, its proof must be of exactly that command observation (this run, attempt, cell, head,
and tree, with a non-empty argv), and every member it cites must be in the
named artifact with the recorded digest and size; otherwise the artifact is
rejected and the command is recorded without a proof.

### A trusted run's pristine selection

A post-merge scope run can share the selection it calculated, so later
planners with the same planning context reuse it (see
[storage.md](storage.md#shared-selections)). The scope job uploads it as
its own artifact, once per attempt: `ci-pristine-selection-<attempt>`
(`hosted::PRISTINE_SELECTION_ARTIFACT` with the attempt appended), holding
exactly two members:

| Member | Contents |
| --- | --- |
| `selection-claim.json` (`PRISTINE_SELECTION_CLAIM`) | the `plan_selection_claim`: the planning context, the selection's digest and length, and the policy snapshot |
| `selection.json` (`PRISTINE_SELECTION_MEMBER`) | the selection's canonical bytes, before reuse and bans are applied |

`ci.yml`'s scope job uploads it for a `push` run on the R2 path whose
activation allows writes, from `ci-planner resolve --claim-out` and the
pristine `--plan-out` bytes. A re-check uploads none: it plans as the `push`
event but runs as a `workflow_dispatch`, so its claim could not name the
run's event. `evidence-ingest.yml` reports each published selection in its
summary, and says so when its pinned client predates plan transport. After
a run passes the checks above,
`hosted ingest` reads the attempt's artifact with
`plan_publication::collect_run_selection` and publishes it only when all of
this holds:

- the run is a completed same-repository `ci.yml` run of `main`, either a
  `push` or a `workflow_dispatch`, whose head is `main`'s history and
  whose activation did not withhold writes;
- the claim names this repository, `refs/heads/main`, the run's event, and
  a request mode exactly when the run is a dispatch;
- the claim's head is GitHub's run head, or a later `main` tip that
  descends from it (a run that admitted `main`'s tip when it started), and
  its tree is GitHub's tree of that head;
- the selection bytes pass the same claim check inbox ingestion uses.

The producer it publishes with is the run itself, never the claim:
`{"kind": "workflow_run", "id": "<run_id>/<attempt>", "started_at": <run_started_at>}`.

A pull-request run's upload is refused: a pull request's selection plans
only its own run and is never shared. A `schedule` run's upload is refused
too. A refusal is reported like a rejected artifact (exit 3) and the run's
evidence is still written. An attempt that uploaded no selection has
nothing to publish, and an upload by another attempt is left to that
attempt's ingestion.

### Where accepted evidence goes

Accepted evidence is recorded through the ordinary recording path (see
`recording.md`), with the run's branch as the source ref, then appended. A
run that carried no attempt proof writes exactly the records it always did.
A run with proofs writes version 2 cell records instead, each citing its
proof and binding every file the proof references with an
`attempt-proof-member` attachment, so the qualification reads the same
records whether the work ran hosted, on a rig, or locally:

| Run | Scope written | Source ref |
| --- | --- | --- |
| `pull_request` | `prs/<n>/` | `refs/heads/<pull request branch>` |
| `push`, `schedule`, or `workflow_dispatch` of `main` | `main/` | `refs/heads/main` |

A pull-request run is never written to `main/`; a merged pull request's
evidence reaches `main/` through promotion (`promotion.md`). A `main` run's
cells, such as the Windows and WSL2 cells only post-merge and nightly runs
execute, have no pull request to promote from, so their evidence is written
to `main/` directly; `anchors certify` and release readiness read it there.
An append that cannot finish leaves the bundle pending on the ingest host
for protected ingestion replay and is exit 7.

Gate-input identity keys need the pull request's head commit in `--repo`'s
object database (for example `git fetch origin refs/pull/<n>/head`). Without
it each cell is recorded under its exact tree only, and a command
observation whose cell declares input paths is rejected.

### Output and exit status

Stdout is one JSON document; progress and every rejection reason go to
stderr, prefixed `hosted ingest:`.

```json
{"kind":"hosted_ingest","runs":[{"archives":[{"artifact":"observation-alpha-L1-ubuntu-latest","sha256":"…","verified_by_github":true}],"attempt":1,"commands":["…"],"pull_request":9,"rejected":[],"run_id":123456,"scope":"prs/9","written":["…"]}]}
```

`scope` is where the run's evidence was written (`prs/<n>` or `main`);
`pull_request` is present for a pull-request run only. `selection` is
present when the attempt's pristine selection was published:
`{"context_sha256": "…", "selection_sha256": "…", "producer": "<run>/<attempt>", "outcome": "published"}`,
with `outcome` one of `published`, `already_published`, or `conflicted`. A run that could not
be imported has an `error` field instead of the counts.

| Exit | Meaning |
| --- | --- |
| 0 | every artifact was written, or there was nothing to write |
| 1 | a run was refused (fork, other event, branch, workflow, repository, or attempt, mismatched pull request, a `main` run's head not verified as `main`'s history, withheld evidence writes); nothing of it was written |
| 2 | invalid flags, or `--repository` is not this repository |
| 3 | at least one artifact was rejected (including a pristine selection that may not be shared); the others were written |
| 5 | a run, its artifact list, or its pristine selection could not be read from GitHub (with `--recent`, such a run counts as 3) |
| 7 | storage, Git, or GitHub could not answer for a write, a bundle stays pending, a selection could not be published durably, or the authority is not `r2` |

When several runs end differently, the highest-priority status wins:
7, then 5, then 3, then 1.

### Storing the attempt's run records

A post-merge or re-check run can fail before any cell writes evidence: a
compile error, a cancelled job, a scope job that never planned. Its
`ci-admission-<attempt>` and `ci-post-merge-record-<attempt>` artifacts
describe what happened, but GitHub deletes them after 90 days. With
`--source-receipt-out FILE`, `hosted ingest` copies them, with the plan
they cite, into the bucket as the attempt's **run records**, so the failure
can still be reported later. Only the protected ingestion workflow passes
the flag; every other caller writes exactly what it wrote before.

```sh
evidence-client hosted ingest --repository yankeeinlondon/rusty-biscuit \
  --run-id 123456 --attempt 2 --source-receipt-out run-record-receipt/receipt.json --repo .
```

The flag needs `--run-id` and `--attempt` and cannot be combined with
`--recent`: run records belong to one exact attempt. After the usual
collection and publication, the client:

1. reads the attempt's admission the way certification does (the attempt's
   own `ci-admission-<attempt>`, or the earlier attempt's when the
   admission job was retained) and verifies it against GitHub and `main`'s
   history;
2. reads `post-merge-record.json` from the `ci-post-merge-record-<k>`
   upload the same exact-attempt rule selects (the record job's own
   attempt); the record must name this run, this attempt, and the
   admission's heads and mode;
3. takes the plan collection validated, and stores it only when the record
   cites its SHA-256 and it tests the admitted head;
4. stores the set as [storage.md](storage.md#run-records) describes and
   writes the receipt.

The receipt (`ci_run_record_receipt`) is written atomically to `FILE`
whatever happened, including when the run is refused, the authority is not
`r2`, or the writer credential is missing. Its `state` says what the bucket
holds for the attempt:

| `state` | Meaning |
| --- | --- |
| `complete` | every member and the final reference are stored |
| `incomplete` | the admission verified and the start marker is written, but a member is missing, invalid, or could not be written; each member says why |
| `not-admitted` | the attempt admitted nothing (for example it was cancelled first); nothing was written, not even an index entry |
| `refused` | the admission did not verify, belongs to another repository or run, or ingestion could not start; nothing was written |

Each of the six members (`started`, `admission`, `record`, `plan`,
`manifest`, `reference`) is `stored` with its SHA-256, or `missing`,
`invalid`, `unavailable`, or (the plan of a run that failed before
planning) `absent` with a reason. The summary document gains a
`run_records` object for the run:

```json
{"admitted_head":"…","members":{"admission":"stored","manifest":"stored","plan":"stored","record":"stored","reference":"stored","started":"stored"},"reasons":[],"receipt_sha256":"…","state":"complete"}
```

A bucket write that fails, or conflicting bytes already stored at a run
record's key, makes the command exit 7; a member the source attempt does
not have (an expired artifact, a record job that never ran) leaves the set
`incomplete` without changing the exit status. Running the same command
again later is the repair: it rewrites nothing that is stored, fills what
is missing (from the bucket's own copy when GitHub's artifact is gone),
and writes the final reference once the set is finished.

### The ingestion source receipt: `hosted source-receipt`

The failure reporter runs after each ingestion run. It needs to know which
CI attempt that ingestion run read, even when ingestion failed before it
wrote anything. The ingestion workflow's `receipt` job publishes that as
`source.json` (`ci_ingestion_source`) in the artifact
`ci-ingestion-source-<ingestion attempt>`:

```sh
evidence-client hosted source-receipt --repository yankeeinlondon/rusty-biscuit \
  --source-run-id 123456 --source-attempt 2 \
  --ingestion-run-id 777 --ingestion-attempt 1 --ingestion-event workflow_run \
  --ingest-outcome failure --certify-outcome success \
  --receipt run-record-receipt/receipt.json --out ingestion-source/source.json
```

It reads GitHub only, never the bucket:

- the source attempt's facts from `/actions/runs/{run}/attempts/{attempt}`
  (workflow path, event, head, branch); a run of another repository or a
  fork is refused (exit 1);
- the attempt's admission, selected as above and checked against GitHub's
  facts of the attempt that wrote it. A valid one proves the scoped mode
  (`push` or `recheck`, `mode_proof: admission`); without one the mode is
  `unknown` and `admission_state` says why (`absent`, `invalid`, or
  `unavailable`);
- the `--receipt` file, when given: it must be a valid receipt of the same
  repository, run, and attempt (exit 2 otherwise), and must not contradict
  the admission's admitted head (exit 1). `source.json` cites its SHA-256
  and state.

`--ingest-outcome` and `--certify-outcome` are the protected jobs' results
(`success`, `failure`, `cancelled`, `skipped`, or `unknown`). An invalid
argument or receipt is exit 2 before any request; GitHub unreachable is
exit 5. On any failure nothing is written and a stale `--out` is removed.

## Field rules

The GitHub response fields, archive members, envelopes, and status
documents the import reads are listed with their validators in
[input-validation.md](input-validation.md#hosted-ingestion).
