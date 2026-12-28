# Recording and publication

This page covers what happens to a finished test run on the host that ran
it: how its evidence is **recorded** into a pending bundle on local disk, how
that bundle is **published** to the R2 bucket, what happens when publication
is interrupted, and how the client finds the bucket's credentials. Read it
before you call `recording::record`, `EvidenceClient::append`, or
`pending::replay_all`, or before you write a host configuration file.

Some background terms:

- A **collection** is the version-3 JSON document a test producer writes
  after a run: one observation per cell it ran, each naming its report files.
- A **cell record** is the bucket document that holds every observation of
  one cell (`{package, environment, gate}`) under one input key.
  [storage.md](storage.md) explains how one is appended.
- A **pending bundle** is a directory on the host holding everything one run
  needs to publish: the original collection, the canonical bytes of each cell
  record, and every report or proof file those records cite.
- **Replay** is publishing a pending bundle again, after a failure or a crash.
  It is always safe: a replay that finds its work already done changes
  nothing.

## Recording a run

`recording::record` turns one finished run into a pending bundle. Everything
it needs is passed in; it never looks at the current directory or the
process environment.

```rust,ignore
use evidence_client::pending::PendingStore;
use evidence_client::recording::{self, NativeFiles, RecordingRequest};

let pending = PendingStore::open(&evidence_dir, &context)?;
let request = RecordingRequest {
    context,
    scope,             // main, a pull request, or a branch
    source,            // the source repository, ref, head, and tree
    plan,              // the plan the run executed
    collection,        // the producer's bytes
    run_root,          // absolute; relative report paths resolve against it
};
let recorded = recording::record(&request, &git, &NativeFiles, &pending).await?;
println!("tests: {:?}, bundle {}", recorded.test, recorded.bundle.id());
for cell in &recorded.outside_plan {
    eprintln!("not recorded: {cell:?}");
}
```

Recording does this, in order, and stages nothing until every step passes:

1. Checks the request: the collection is valid, its head and tree are the
   source's, the run root is absolute, and a branch scope is the digest of
   the source branch. Results of cells the plan does not hold are then
   [left out](#results-outside-the-plan).
2. Works out each cell's input keys with the same function the reader uses to
   look evidence up, so a recording is always stored where a later lookup
   probes. A cell gets one record under its exact tree and, when its gate
   inputs are provable, one under its gate-input identity.
3. Reads each report and proof file the observations cite. A file that is
   present with the recorded digest is attached; a missing file or one with
   different bytes is recorded as **unavailable** with a reason. An
   unavailable report keeps a failure as history but can never prove a pass.
4. Writes the bundle to disk and returns it with the run's test outcome.

Report paths resolve natively. A relative path resolves against the run
root and may not leave it; an absolute path for this host is read as is; an
absolute path native to another operating system (for example `C:\...` on
Linux) is never translated and is recorded as unavailable.

### Results outside the plan

A run can produce results its plan never asked for. Every macOS push does:
the pre-push hook's archive-path guard stages results of a package named
`archive-portability`, which no plan holds. Such a result does not fail the
recording, and it is not stored:

- The plan is what says which inputs a result proves (a closure, or a test
  filter), and those inputs are its storage key. Without a planned cell there
  is no truthful key, and recording never invents one.
- The bundle's collection is written again without those observations, in
  canonical JSON; the others keep their bytes and IDs. No record, index, or
  report of a left-out result exists anywhere, so it can never satisfy a
  cell, now or under a later plan. When every result is planned, the
  collection is stored exactly as the producer wrote it.
- `Recorded::outside_plan` (and `Finished::outside_plan` of a
  [capture](cli.md#capture-begin-and-capture-finish)) names each left-out
  cell, sorted. The CLI prints them on stderr and as `outside_plan` in its
  JSON line.

For example, a push that ran `sniff/macos-latest/L1` under a plan holding
only that cell stores one record and reports
`archive-portability/macos-latest/L1`, `…/L2`, and `…/browser`.

A result of a *planned* cell gets no such leniency: a test filter the plan
does not name, or a planned cell the capture session did not bind, still
refuses the whole recording. A run whose every result is outside the plan
stages a bundle with no targets, and storing it is refused
because it holds nothing.

### Test outcome and publication outcome are separate

A run's **test outcome** (`Passed`, `Failed`, or `Incomplete`) is fixed when
it is recorded. Publishing is a second, advisory step whose result never
changes the test outcome. It describes the whole run, results
[outside the plan](#results-outside-the-plan) included, so a failure there
is still a failed run:

```rust,ignore
let outcome = recording::publish(&client, &recorded).await;
// outcome.test is the run's result; outcome.publication says whether the
// evidence reached the bucket. A failed publication leaves the bundle
// pending for a later replay.
```

So a passing run on a host that cannot reach the bucket is still a passing
run; its evidence waits on disk.

When the authority is `r2`, `publish-receipt` stores the bundle **directly**
in the bucket with this machine's [writer key](#the-writer-key-of-a-host), so
its results can be read as soon as the command ends. A machine without the
key, or a write that fails, leaves the bundle pending and is reported as
local only, never as published. Retry it with
`evidence-client publish-bundle --bundle <id>`.

The pre-push hook stores its bundle the same way. There a failed write is not
advisory: the push is refused, and the bundle waits for the same retry command.

## From a staged hook run to a collection

The pre-push hook does not write a collection itself. It leaves a
**staging directory** and `staged::record_cells` turns that into one: the
hook calls it in-process, and `evidence-client record-cells` is the same
recorder on the command line (`recording::staged`):

```text
<stage>/
├── manifest.jsonl            one JSON object per gate invocation
├── L1/alpha.xml              the JUnit reports the records name
├── expected-L1.json          the expected test listing (optional)
├── backend-executions.jsonl  which terminal backends ran (L2 only)
└── gate-backends.jsonl       which backends each L2 cell requires
```

A manifest line looks like this; `report_present` may be omitted (it reads
as `true`), and records of other tiers than `L1`, `L2`, and `browser` are
skipped:

```json
{"tier":"L1","package":"alpha","xml":"L1/alpha.xml","exit_code":0,"environment":"macos-latest","duration_s":12.5}
```

1. `staged::record_cells` reads every record and counts its JUnit report
   (`junit_counts`). A report that is missing, not well-formed XML, or
   whose counts are not integers makes the cell `partial`, and so does a
   failure that names no failing test case.
2. It assembles a version-2 **receipt**, merging a compatible same-head
   prior receipt (`--prior-receipt`) for cells this run did not execute,
   and refuses one that names a complete cell's report the report
   directory does not hold.
3. The receipt is adapted to a version-3 collection
   (`contracts::adapt_receipt_with`) and recorded as above.

Before adapting, the hook stages a **public projection** of the receipt's
reports (`public_staging::project_hook`) and records from it, keeping the
private originals. A Cargo cell's JUnit report and selected test listing
are projected to their public fields. A maintenance-bearing cell's case
results (`companions.json`) and case listing are copied unchanged, because
they hold only the plan's case names, outcomes, durations, and identities.
A checks-only cell has no nextest listing to project. The hook keeps the
case listing in the pending bundle with the selected listings
(`public_staging::save_listings`). An active client's attempt proof cites
it; a legacy client writes no attempt proof, so the version-1 inbox
submission names it in the manifest cell instead (see
[inbox](inbox.md#maintenance-case-files)). A mixed cell's JUnit report
is projected like a Cargo cell's, so its observation cites both reports, the
way a hosted mixed observation does. When the projection fails, the hook
prints why and records from the private reports.

The projection also drops report entries that are not selected tests,
such as the `@setup-script:exec-preflight` suite nextest writes into every
macOS report. The private receipt still counts them, because
`junit_counts` (and Python's `local_evidence.junit_counts`) counts every
suite of the original report. So each projected cell's `counts`,
`failed_tests`, and `failure_detail_truncated` are recounted from the
public reports, with the same tally the inbox checks them against
(`staged::PublicCounts`). A mixed cell's cases count once, read through
its case listing:

| Cell | Private receipt `counts.total` | Public `counts.total` |
| --- | --- | --- |
| Cargo, 82 tests plus a setup suite | 83 | 82 |
| Mixed, 82 tests, 2 cases, a setup suite | 85 | 84 |
| Companion-only, 2 cases | 2 | 2 (copied unchanged) |

The projection fails, so the hook records from the private reports, when
a mixed cell has no case listing, when `cargo_reports` is present but is
not a non-empty list of report paths, and when a failing cell's public
reports name no failing test (only its setup script failed).

A rig leg (`publish-receipt --kind rig`) builds a one-cell receipt the same
way with `staged::rig_receipt`, after the leg's captured facts (the remote
capture's before and after sessions) have ruled out another cell, plan, or
tree, a smoke capture (such as a filter other than the plan's narrowing of
the cell), and a checkout that changed during the run.

### Checks-only and mixed cells

Some cells run registered **maintenance checks**: focused Bash cases for a
repository script (for example the `sweep` cases for `scripts/sweep.sh`),
attached to a companion record as `maintenance` in the plan. A
**checks-only** L1 cell (`companions_only: true`) runs those cases and no
Cargo build at all; a **mixed** cell runs them beside its ordinary nextest
selection. The case runner stages its results beside the JUnit reports:

```text
<stage>/
└── companions/L1/repo-deps/
    ├── companions-expected.json   the planned cases, written before any case runs
    └── companions.json            one entry per suite, written when the run ends
```

An L1 entry in `companions.json` names its `cell` and the plan record's
`identity` (the SHA-256 of the canonical companion record exactly as the
plan carries it), and holds `counts` and one `cases` entry per planned case:

```json
{"sweep":{"cell":"repo-deps/macos-latest/L1","identity":"9f2c…","outcome":"success",
  "counts":{"total":14,"passed":14,"failed":0,"skipped":0,"errored":0},
  "cases":{"space_above_floor":{"outcome":"pass","duration_s":0.41}}}}
```

The recorder (`staged::maintenance_cell`) turns those results into the
cell's receipt entry:

- **A checks-only cell has no `manifest.jsonl` record.** The recorder finds
  it from the plan instead: every executing checks-only L1 cell of the
  receipt's environment whose `companions-expected.json` or
  `companions.json` is staged. A run that staged neither did not perform the
  cell, and records nothing for it.
- Its `report` is `companions/L1/<package>/companions.json`, its counts come
  from the cases, and each failing case is listed in `failed_tests` as
  `<suite>::<case>` (for example `sweep::space_malformed`).
- **A mixed cell** keeps its manifest record and its `test_filter`. Its
  counts, durations, and failing names are the nextest report's and the
  cases' added together, it passes only when both halves pass, and its
  `report` names `companions.json`. Its receipt entry also lists its JUnit
  report in `cargo_reports` (for example `["L1/repo-deps.xml"]`). That field
  exists only on a receipt: the adapter cites each `cargo_reports` path
  before `report`, and leaves the field out of the observation's `cell`, so
  the observation has the same shape a hosted mixed observation has.
- Either kind records the cell's maintenance identity as its
  `gate_input_identity` (see
  [qualification](qualification.md)), never the ordinary closure identity.
- **Missing results** (the listing was staged, `companions.json` was not)
  leave the cell `partial` and failing: the run happened, and it proves
  nothing.
- **Malformed results** stop recording with an error that names the file
  and the first bad member, and no receipt is written. Results are malformed
  when they are not strict JSON, a planned suite is absent, `cell` or
  `identity` is not the plan's, the case set is not exactly the planned
  cases, a case's `outcome` is not `pass` or `fail` or its `duration_s` is
  not a non-negative number, `counts` disagree with the case outcomes, or an
  entry or case holds a field the runner never writes (an entry: `outcome`,
  `duration_s`, `cell`, `identity`, `counts`, `cases`, or `reason` on lint; a
  case: `outcome` and `duration_s`):

```text
companions/L1/repo-deps/companions.json: /sweep/cases/space_malformed is absent; the plan lists this case
```

A checks-only `lint` cell (the `bash -n` syntax check) is not a receipt
tier; its `companions.json` entry carries no counts or cases, only the
reason `a syntax check reports no test count`, and the cell is proved by its
completion record like any other lint.

## Recording `lint` and `check` results

A `lint` or `check` cell has no test report, so it is recorded as a
**command observation** instead (see [contracts.md](contracts.md)).
`recording::record_with_commands` stages command observations in the same
bundle as a run's test observations:

```rust,ignore
let command = CommandEvidence { observation, status, completion };
let recorded = recording::record_with_commands(&request, &[command], &git, &NativeFiles, &pending).await?;
```

Each command observation must be of the request's repository, head, and
tree, of a plan cell, and its `status` and `completion` bytes must be the
ones it cites; otherwise nothing is staged. It is recorded under the cell's
exact tree and, when its gate-input identity is provable and equal to the
one it recorded, under that identity. Hosted ingestion and the pre-push
hook are the producers that use this today (see [hosted.md](hosted.md) and
[Local commands](#local-commands)).

### Local commands

A developer's machine can prove a lint, so CI need not run Clippy again. A host
that runs a lint or check inside a capture session records it with
`capture::local_command`. The observation's run is the capture session itself,
never a CI workflow run:

```text
run = { workflow: "local:capture", run_id: <session ID>, attempt: 1 }
```

`local:capture` (`staged::LOCAL_COMMAND_WORKFLOW`) is the only run a public
inbox submission admits for a command observation, so a local producer can
never claim a hosted run's identity. Hosted ingestion builds its command
observations from the hosted run's own identity and never goes through the
inbox.

```rust,ignore
let local = capture::local_command(
    &session, &context, &git, &cell,   // a lint or check cell the session bound
    &status,                           // {package, job, environment, result[, dependents]}
    Some(&completion),                 // completion.py's record, written with --run <session ID> --attempt 1
    argv,                              // what ran, e.g. ["just", "_lint", "alpha"]
    Some(build),                       // what it built: `dev`, and for lint CI's `-D warnings`
).await?;
for (name, bytes) in &local.members { /* write each into the run root */ }
let request = FinishRequest { commands: vec![local.capture], /* ... */ };
```

The status must record `success` or `failure`; a pass needs the completion
record. Record a failed lint too: it stops an older pass from being used. The observation cites the public projections of both under the
hosted artifact names (`status-{package}-{gate}-{environment}/status.json`,
`completion-{package}-{gate}-{environment}/completion.json`), so several
commands of one capture never collide in the run root. A `CommandCapture`
whose `build` is set is proved with that build instead of the run's test
build, which is how one capture holds both its test and its lint proofs.

**Each system lints for itself.** Bind the lint or check cell of this host's own
environment. A macOS lint proves `alpha/macos-latest/lint` and nothing on
Linux. WSL2 has no lint or check cell, because Linux's answers for it.

**A lint whose checks did not all pass.** A lint cell can carry *companion
suites*, such as a frontend's own linter. `completion.py --command-only` lists
only the ones that passed here, and CI then runs just the others.

**Where the hook puts them.** The [evidence authority](cutover.md) decides:

| Authority | What the pre-push hook records | Where |
| --- | --- | --- |
| `notes` | lints | the commit's Git note, beside any test results |
| `r2`, proofs enabled | lints and checks | the bundle it stores |
| `paused` | lints and checks, without attempt proofs | the pending bundle it keeps; nothing is stored, and it credits no cell |

**A lint without a test.** A command observation needs no test receipt. The
hook records what the run staged:

| The run staged | What is recorded |
| --- | --- |
| tests and a lint | both together |
| a lint alone, because prior evidence covers every test | the lint: a version-4 note with an empty `observations` list, or a bundle with an empty collection |
| tests the recorder refuses, and a lint | the lint, as above; the hook reports that the tests are not recorded |
| tests with no public listing, and a lint, under `r2` | a full bundle kept on this machine, and a second one of the lint alone, which is stored |
| the results of a lint cell's maintenance check, and no lint | nothing |

No row invents a test result. A receipt without a cell is invalid, so a run
without tests writes no receipt at all. A host without `cargo-nextest` can
record a lint, but not a nextest result, whose proof names the version. To
record the lint of a run again without its tests, call `capture::finish` a
second time on the same session with `collection: None`.

`capture::local_companions` turns the companion results a run wrote
(`companion_suites.py --out`) into one `CompanionOutcome` per planned suite
the results record, each citing the cell's public companion record
`companions-{package}-{gate}-{environment}.json`: the suites' names and
outcomes, nothing else. Write that record into the run root too. A planned
suite the results do not record gets no activity and stays unproved.
`capture::staged_companions` does both from a results file a producer
staged, and is what the pre-push hook and a `cross-check` rig leg call; a
missing file is no activity at all.

### Which scope a run records under

A run's `scope` and source `reference` describe where its tested commit is,
never which producer ran it. `recording::tested_scope(context, git, head,
main, branch)` makes that decision for a run that is not tied to one pushed
branch, such as a `just cross-check` rig leg:

| `main` (the verified `origin/main` commit) | `branch` | Scope and source ref |
| --- | --- | --- |
| reaches `head` | any | `main`, `refs/heads/main` |
| absent or does not reach `head` | `feature` | the branch digest of `feature`, `refs/heads/feature` |
| absent or does not reach `head` | `main` or none | refused (`InvalidInput`): the head has no scope it can claim |

The pre-push hook records the pushed branch's scope, so an unmerged
branch head and a rig leg of the same head are recorded alike. Either kind
of branch submission is still stored under `main/` by protected ingestion
once `main` reaches its commit ([the inbox](inbox.md#which-scope-a-submission-lands-in)).

`recording::recorded_retry_predecessor(store, context, scope, cell, head,
tree)` reads back `scope`'s record of a cell's exact tree and returns the
observation a new run at the same head retries, which is what
`retry-predecessor` prints. Pass the scope the retry will record under, so a
branch leg retries its branch's earlier failure.

### Recording a retry of an earlier run

A test observation's `retry_of` must name an observation of the same cell
and test filter *in its own collection*, and a record keeps each original
collection as its own group. A retry recorded as a collection of only its
new run would name an absent predecessor, and every reader refuses it. So a
retry in a later run carries its predecessor:

```mermaid
flowchart LR
    F["run 1: collection A<br/>f1 (fail)"] -->|appended| R["record in the run's scope<br/>group A: f1 + proof"]
    R -->|recorded_retry_chain| C["RetryChain<br/>f1, its attachments and bytes"]
    C --> N["run 2: collection B<br/>f1 (carried) + p2 (retry_of f1)"]
    N -->|appended| M["record in the run's scope<br/>group A: f1 + proof<br/>group B: f1, p2 + proof"]
```

1. Before the run, name the predecessor (`recorded_retry_predecessor`) and
   bind it in `BeginRequest::predecessors`.
2. Read its chain with `recording::recorded_retry_chain(store, context,
   scope, cell, head, tree, predecessor, filter)`, in the scope the retry
   records under. The chain is the predecessor and every
   observation its `retry_of` reaches, byte for byte as one collection of
   `head` holds them, with their report, listing, and completion
   attachments and the stored bytes of each. It is refused when the
   predecessor is not recorded at this head and tree, when an observation
   of the chain is of another cell or test filter, when one has producer
   metadata a public inbox submission refuses (a hosted run's), or when a
   cited file is unavailable or missing from the store.
3. Write the new collection with the chain's observations unchanged beside
   the run's own, which name the predecessor in `retry_of`, and pass the
   chain as `FinishRequest::retried`.

`finish` then requires each chain to be of a bound predecessor and of the
session's environment, head, and tree, and each carried observation to be
in the collection exactly as recorded. A run's own observation may retry
only a bound predecessor, not a deeper member of its chain. Carried
observations get no new attempt proof, and their bytes come from the chain,
never the run root (which holds only this run's files under the same
names). The original group, and the attempt proof bound to it, are never
rewritten; the stored record ends up holding the predecessor in both
groups, and its proof stays valid because it names the original group.
Compaction keeps a retained retry's predecessor in every group that holds
it, with its attachments and proof.

The rig leg of `just cross-check` and the pre-push hook do this. The hook
names no predecessor itself: the review's decision lists the results that still
block a cell, and `recording::recorded_failure_chain` returns the one that
failed at this same commit, with its chain. It returns `None` for a failure of an
earlier commit, which ancestry already orders. `RetryChain::link_collection` and
`RetryChain::link_command` then write the link into what the run recorded.

**Lints and checks** retry the same way. A record keeps their results by run, and
a `retry_of` link resolves anywhere in the record, so the retry's record holds
the earlier run beside the new one:

```text
alpha/macos-latest/lint
  run capture-1:  c1 (fail)
  run capture-2:  c2 (pass, retry_of c1)   -> the lint has passed
```

`finish` refuses a lint or check whose `retry_of` names a result that is neither
of its own run nor the predecessor of a carried chain of the same cell.

## Capturing a run

Recording on its own trusts whatever directory the run happened in. A
**capture** also proves where and how the run happened, so a later reader can
decide whether the pass may stand in for running the cell again. It wraps
one run in two calls, `capture::begin` before launch and `capture::finish`
after it, and stores what it learned as an **attempt proof** next to each
original observation (see [contracts.md](contracts.md) for the proof's
fields). The pre-push hook calls the library functions directly; shell and
hosted runners call the same code through
[`evidence-client capture begin` and `capture finish`](cli.md#capture-begin-and-capture-finish).

```mermaid
sequenceDiagram
    participant Runner
    participant Capture as recording::capture
    participant Staging as private staging
    participant Pending as pending store
    Runner->>Capture: begin(plan, cells, mode, checkout, isolation, ...)
    Capture->>Capture: check the selection, checkout, and host
    Capture->>Staging: plan.json + session.json (immutable)
    Capture-->>Runner: session ID + preflight ("reusable" or "smoke: ...")
    Runner->>Runner: run the tests or command
    Runner->>Capture: finish(session ID, collection, commands, tools, ...)
    Capture->>Capture: re-read the session by its ID, check the checkout again
    Capture->>Staging: copy each cited report once (members/)
    Capture->>Pending: stage the bundle from the copies
    Capture-->>Runner: bundle, test outcome, reusable, proofs
```

### Before launch: `begin`

```rust,ignore
use evidence_client::recording::capture::{self, BeginRequest, GitCheckout};

let session = capture::begin(&BeginRequest {
    plan: plan_bytes,                 // the resolved plan, exactly as the run reads it
    cells,                            // the selection; all of one environment
    mode: ExecutionMode::Native,      // or Archive
    checkout: snapshot_dir,           // absolute top level of the checkout the run reads
    isolation: Isolation::PrivateSnapshot,
    predecessors: Vec::new(),         // observation IDs this attempt retries
    native_environment: None,         // where the run executes, when not the cells' environment
    filters: BTreeMap::new(),         // each narrowed cell's test filter; absent: the whole tier
    features: None,                   // Cargo feature arguments overriding the plan's
    outputs: vec!["target".into()],   // where ignored build output is expected
    staging,                          // new, absolute, outside the checkout
}, &GitCheckout, &host_facts)?;
for line in session.preflight() {
    eprintln!("{line}");
}
```

`filters` binds each cell's actual selection, so one run may hold cells
selected differently: a narrowed reader (a cell the planner limited to the
tests that read a changed file) beside whole-tier cells. Each cell's proof
records its own entry, and the verifier compares it with that cell's planned
`test_filter`. The pre-push hook copies every selected cell's `test_filter`
from the reviewed plan, the same one `just ci-local` applies to that cell's
run; `capture begin --filter EXPR` applies one filter to every cell it names.
For a plan that narrows `beta`'s L1 to `test(=reads_the_fixture)`:

```rust,ignore
filters: BTreeMap::from([(beta_l1, "test(=reads_the_fixture)".to_owned())]),
// cells: [alpha_l1, beta_l1] -> alpha's proof: the whole tier; beta's: its filter
```

Binding `alpha_l1` to that filter as well, or leaving `beta_l1` out, makes
the run smoke with `filter-mismatch` naming that cell, and its proof states
what ran, so the verifier refuses it with `execution-filter`.

The caller gives only the filter's text. Why the tests were selected (the
filter's kind) is read from the plan, so a producer cannot record the wrong
reason.

#### Running another environment's cell

A result is recorded under the environment it ran on. Usually that is the
cell's own. The exception is a plan of version 10 to 13, whose one Linux cell
narrowed to the tests that read a changed file may run on any host. A
macOS host that does so names the planned cell and says where it is:

```rust,ignore
cells: vec![alpha_l1_on_ubuntu],                  // the planned cell the result may satisfy
native_environment: Some("macos-latest".into()),  // --native-environment macos-latest
```

The session and the record then say `alpha/macos-latest/L1` with the filter,
which is what happened. A later lookup for `alpha/ubuntu-latest/L1` finds that
record, because such a plan looks a `test-input` filter up in all four
environments.

`begin` refuses the request, and writes nothing, when the result could satisfy
nothing or would be mistaken for something else:

| The planned cell | Why it is refused |
| --- | --- |
| is a whole tier, narrowed to changed test code, or in a plan of version 14 or later | only its own environment can prove it |
| also carries maintenance checks | those prove only the environment they ran in |
| has a counterpart: the plan already has this package and gate on the named environment | that cell decides what a run here is; bind it instead |

`begin` writes nothing until the request is valid. It refuses (as
`InvalidInput`, exit 2 on the command line) a cell the plan does not hold,
cells of more than one environment, an empty filter or a filter for a cell it
does not select, an archive run of `lint` or `check` or
with a feature override, an output path that is absolute, contains `..`, or
is `.`, a staging directory that exists or lies inside the checkout, and a
checkout that is not a Git top level or does not hold the plan's `head`.
It then creates the staging directory owner-only (mode `0700` on Unix, a
private access list on Windows) and writes a copy of the plan and the
session document there. The **session ID** is the SHA-256 of the session
document's bytes; keep it for `finish`.

The checkout check runs six tests, before the run and again after it:

| Check | Passes when |
| --- | --- |
| `head` | `HEAD` is the plan's `head` |
| `tree` | `HEAD`'s tree is the plan head's tree |
| `index` | the index has no change against `HEAD` |
| `tracked` | no tracked file differs from the index, and the index hides none from status (an `assume-unchanged` entry, or a `skip-worktree` entry whose file is present, counts as differing) |
| `untracked` | there is no untracked file |
| `ignored` | every ignored path lies inside a declared output directory |

A declared output must be the ignored directory itself: with `outputs:
["target"]`, `target/debug/x` passes, a stray `generated.log` fails, and
declaring `build/out` does not cover an ignored `build/` directory. Nor
does a declaration cover a same-named directory elsewhere: `node_modules`
covers the root one only, so a run that installs into
`tools/test-audit/node_modules` declares that path too.

A cache an interpreter scatters beside its sources cannot be declared, so a
producer keeps it out instead. Python is the case that matters: tests and CI
helpers run `scripts/ci/*.py` in the captured checkout, and the
`scripts/ci/__pycache__/` they would write fails the `ignored` check:

```text
capture: smoke: dirty-checkout: ignored paths lie outside the declared outputs: scripts/ci/__pycache__/
```

Every producer in this repository therefore sets `PYTHONDONTWRITEBYTECODE=1`
for the whole captured run: the pre-push hook for each gate child,
`just cross-check` in its remote script, and the hosted workflows at workflow
level (forwarded into the WSL2 guest through `WSLENV`).

The preflight prints the cells, the mode, and either `capture: reusable` or
one `capture: smoke: <code>: <detail>` line per reason the attempt cannot
earn reuse. A smoke run still runs and is still recorded; it just never
proves a pass.

| Smoke code | Why |
| --- | --- |
| `dirty-checkout` | a before check failed (the detail names the paths) |
| `shared-checkout` | `Isolation::Shared`: matching status checks are not isolation |
| `isolation-unavailable` | a checkout named as a private snapshot is not a linked worktree |
| `filter-mismatch` | a selected cell's filter is not exactly its planner-narrowed filter (the detail names the cell) |
| `feature-override` | feature arguments other than the plan's |
| `native-on-archive-only` | a native run of a test cell on an archive-only environment |
| `contract-unknown` | the plan has no execution contract for the environment |
| `host-mismatch` | this host's OS, WSL2 status, or architecture is not the environment's |

For example, capturing a run in a checkout with an uncommitted edit (here to
`src/lib.rs`) still lets the run go ahead, and says before launch that it
cannot earn reuse:

```sh
evidence-client capture begin --plan plan.json --cell sniff/macos-latest/L1 \
  --mode native --checkout "$PWD" --isolation shared --output target \
  --staging "$TMPDIR/capture-sniff"
```

```text
capture: cells sniff/macos-latest/L1
capture: mode native
capture: smoke: dirty-checkout: tracked files differ from the index: src/lib.rs
capture: smoke: shared-checkout: a shared checkout is not isolation, whatever its checks say
```

Stdout then carries `"reusable":false` and both reasons in `smoke`. After
the run, `capture finish` stages the attempt with a proof that records the
failed `tracked` check and the shared checkout, so the verifier refuses it
with `execution-checkout`, while a failure it recorded stays visible as a
failure.

### Isolating a run: `snapshot`

A clean developer checkout is still a shared one: you can edit and restore a
file while tests run, and the before and after checks would both pass. A
standalone run therefore reads a **private snapshot**, a detached linked
worktree of the selected commit:

```rust,ignore
let snapshot = capture::snapshot(&repo, &head, &private.join("snapshot"))?;
// begin with checkout: snapshot.path(), isolation: Isolation::PrivateSnapshot
// ... run, finish ...
snapshot.remove()?; // removes exactly this worktree; keep it to inspect contamination
```

The hook, rig, and hosted runners already run in a checkout nothing else
writes; they pass `Isolation::DisposableCheckout`. A standalone
`just ci-local` takes no snapshot of its own: on a clean, committed branch
it hands itself to the pre-push hook, which validates the head in its own
private worktree and records it as that push would, and every other
standalone run is smoke, says why, and records nothing (see
[the CI evidence guide](../../docs/cicd/evidence.md)).

### After the run: `finish`

```rust,ignore
let finished = capture::finish(&FinishRequest {
    staging, session: session.id().to_owned(),
    context, scope, reference,        // as for recording::record
    collection: Some(collection),     // the version-3 collection; None for commands only
    commands,                         // CommandCapture { observation, argv, build } for lint/check
    run_root,                         // where the run's relative references resolve
    outcome: AttemptOutcome::Completed,
    tools,                            // rust, nextest (required with a Cargo collection), others
    build,                            // ActualBuild: target, profile, flags, config_sha256, linker
    archive: None,                    // Some(ArchiveProof) exactly in archive mode
    companions,                       // CompanionOutcome per companion activity and its reports
    writes: ProofWrites::Legacy,
    retried: Vec::new(),              // RetryChain per bound predecessor the collection carries
}, &GitCheckout, &git, &NativeFiles, &pending).await?;
```

`finish` reads the session back and refuses it unless its bytes still have
the session ID, then refuses observations of cells, an environment, a head,
or a tree the session did not bind, a test observation that retries an
observation neither of this run nor named in `predecessors`, a carried
retry chain it did not bind (see
[Recording a retry of an earlier run](#recording-a-retry-of-an-earlier-run)),
and a command observation that retries one neither of its own run nor of a
carried chain. It runs
the after check, then copies each report, expected listing, completion
record, companion report, and command status or completion the run cites
from the run root into `members/` in staging. The copy is read back and
compared with what was read, and recording then reads **only** those copies:
a report the run rewrites after the copy is never read again, and a
reference that is absolute or leaves the run root is unavailable. Recording
proceeds as in [Recording a run](#recording-a-run); a copy whose bytes are
not the ones the observation recorded is attached as unavailable.

Every observation then gets an attempt proof keyed by its **original** ID.
Its binding names the cell, head, tree, and original collection (a test) or
original run (a command); its checkout part carries the isolation and both
checks; its execution part the session's mode and host facts plus the
tools, build settings, and archive verdict given to `finish`, with the
features the run used (the override, or the plan's); its coverage the
filter, the expected listing `{package}-{gate}.expected.json`, the
backends the observation records, and the companion activities.

A checks-only L1 observation (a Bash-only maintenance cell) ran no Rust
toolchain, so its proof is [toolchain-free](contracts.md#attempt-proofs):
`native`, with no target, no `rust` or `nextest`, no build settings, and no
archive, whatever `tools` and `build` were given to `finish`. Its expected
listing is the staged case listing `companions/L1/<package>/companions-expected.json`
instead of a nextest listing, and it needs no nextest version. A mixed
cell's proof records its Rust build as usual. `begin` binds a checks-only
cell natively even on an environment whose Cargo work runs only from an
archive (WSL2), because it has no Cargo work there.

A test observation with no expected listing in the run root gets no proof, and
`finished.unproved` says so. So does every planned companion suite of a
proved cell that the run recorded no activity of, or whose activity did not
pass: an adapter that ran only the Rust suite (the native Windows rig leg,
for example) records the attempt, but never as reusable.

Proofs record facts, never verdicts. Each smoke reason is something the
verifier refuses: a failed check, a shared checkout, the filter, features,
or mode the run actually used. An attempt whose outcome is `Failed` or
`Cancelled` records its after checks as `unchecked`, because nothing ran
through to a completion that could be checked, and its test outcome is
never `Passed`. Failed, cancelled, and incomplete attempts are staged like
any other, so they stay visible and replayable; none can prove a pass.
`finished.reusable` is true only for a reusable session whose attempt
completed with every after check passing and every observation proved, so
an attempt with any `finished.unproved` line is never reported reusable. Its
staged record carries no proof for that observation, which a reporting
plan (version 11, 13, or 15) leaves unproved (`execution-unproved`): a run whose listing step failed
never earns reuse, however its checkout was isolated.

### Observing the execution

The tools and build settings `finish` records are what the run used, as the
host that ran it observed them, never the plan's values. Every producer
observes through one module, `recording::observe`, which the verifier's
comparison also reads, so a fact is spelled the same way where it is
recorded and where it is checked:

| Producer | How it observes |
| --- | --- |
| The pre-push hook | `just ci-local` records the compiler, nextest version, target, and the gate environment's Cargo-related variables (`CARGO_*`, `RUSTC*`, `RUSTFLAGS`, `HOME`, `USERPROFILE`) in `build-facts.json`; the hook observes the build from those variables and the worktree's Cargo configuration |
| A rig leg (`just cross-check`) | the remote runs [`capture observe`](cli.md#capture-observe) in the checkout its tests use and prints the result as a `cross-check-observed:` line, which the local side passes to `publish-receipt --kind rig --observed` |
| A hosted job | the job runs `capture observe` after its provisioning steps and passes the result to `hosted emit` or `hosted command-proof` |
| An archive consumer (WSL2, an archive rig leg, an archive test job) | its build settings are the verified manifest's; it observes only its runner tools (`--tools-only`) |

What is observed, following Cargo's own rules:

- **Compiler**: the release `$RUSTC -vV` (or `rustc -vV`) reports in the
  checkout, so `rust-toolchain.toml` and `RUSTUP_TOOLCHAIN` select it as
  they select Cargo's.
- **Flags**: the first of `CARGO_ENCODED_RUSTFLAGS`, `RUSTFLAGS`,
  `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS` that is set.
- **Linker**: `CARGO_TARGET_<TRIPLE>_LINKER`, else the last `-C linker=`
  flag, else rustc's default (`link.exe` for an MSVC target, `cc`
  elsewhere). With nothing set, a Linux host records `cc`, the spelling of
  the environment table.
- **Cargo configuration**: the `.cargo/config.toml` and `.cargo/config`
  files inside the checkout, recorded as the identity of their sorted
  relative paths (the spelling of an environment's `build.cargo_config`).
- **Runner tools**: the tools the cells require (see
  [qualification.md](qualification.md#execution-qualification)), each a
  capability the caller provides, a version the caller passes, or the
  program's own `--version`. A browser cell records the browser the headless
  recipe would launch: `$CHROME` when it names a file, then the
  conventional install paths, then the first `chromium-*` entry of
  Playwright's macOS cache (`~/Library/Caches/ms-playwright`) that holds
  its `Chromium` executable, the order the browser harness searches.

A setting a proof cannot spell is **withheld**: the producer records no
build settings, so the run carries no proof-bearing pass, rather than a
planned value that may match by accident. A hosted envelope is then written
without a proof, an attempt-proof rig leg is declined, and the hook stages
no attempt-proof bundle (a version-1 record carries no build settings, so
the hook and a rig leg still stage that). The build is withheld when any of
these is set: a `CARGO_PROFILE_*` or `CARGO_UNSTABLE_*` variable,
`CARGO_BUILD_TARGET`, a workspace wrapper, or `CARGO_TARGET_<TRIPLE>_RUNNER`;
a compiler flag contains whitespace; or a Cargo configuration file outside
the checkout (an ancestor directory, or the Cargo home) sets anything that
can change the build. Outside settings that only schedule, cache, or reach
the network are neutral: the `alias`, `cache`, `cargo-new`,
`credential-alias`, `future-incompat-report`, `http`, `install`, `net`,
`registries`, `registry`, and `term` tables, and `build.build-dir`,
`build.incremental`, `build.jobs`, `build.rustc-wrapper`, and
`build.target-dir`. For example, a developer's `~/.cargo/config.toml` that
holds only `[build] rustc-wrapper = "kache"` leaves the hook's proof
intact, and one that adds `[target.x86_64-unknown-linux-gnu] linker =
"clang"` withholds it:

```text
the build settings are withheld: Cargo configuration /home/me/.cargo/config.toml sets target, which can change what is built
```

### Which generation is written

`ProofWrites` keeps writers on the previous generation until the trusted
pin and the authority enable the new one:

| `writes` | Stages |
| --- | --- |
| `Legacy` (the default) | exactly what `record_with_commands` stages without capture: version-1 cell records, no proof |
| `AttemptProof` | version-2 cell records whose `attempt_proofs` hold each retained observation's proof, with every proof reference bound by an `attempt-proof-member` attachment whose bytes are a member of the bundle |

The pre-push hook and `cross-check.sh` take `writes` from the
[activation decision](cli.md#the-activation-decision): `AttemptProof` only
when it is `active`, and nothing is staged at all when it is `refused`.

Either way `finished.proofs` returns the proofs. An adapter that submits the
bundle (an inbox submission or a hosted envelope) takes the proof map from
the bundle's staged records (`bundle.record(target)?.attempt_proofs()`)
rather than from `finished`, so it carries exactly what was staged.

### The session document

`session.json` (`capture_session` version 1) is private local state; it is
never published and is not in the compatibility table. It is read with the
strict loader: a duplicate key, trailing content, an unknown field, or
`null` for any field is refused.

| Field | Rule |
| --- | --- |
| `kind`, `schema_version` | `capture_session` and the integer 1; another version is incompatible |
| `plan_sha256` | SHA-256 of `plan.json` beside it |
| `head`, `tree` | full Git object IDs |
| `cells` | non-empty list of `{package, environment, gate, filter?}`, sorted, unique, one environment |
| `mode` | `native` or `archive` |
| `filter` | optional non-empty string: the filter every selected cell ran; present only when all of them ran the same one |
| `cells[].filter` | optional non-empty string: that cell's own filter; present only when the cells' filters differ, and never beside a top-level `filter` |
| `features` | optional string; `""` is the default features |
| `predecessors` | sorted, unique SHA-256 observation IDs; may be empty |
| `isolation` | `private-snapshot`, `disposable-checkout`, or `shared` |
| `checkout` | non-empty absolute path; never copied into a proof |
| `outputs` | sorted, unique relative paths; may be empty |
| `before` | the six checks, each `pass`, `fail`, or `unchecked` |
| `host` | `{os, wsl2, architecture}`; `wsl2` only on `linux` |
| `smoke` | `{code, detail}` objects sorted by code and detail; may be empty |

## Where bundles live

The evidence directory is `BISCUIT_CI_EVIDENCE_DIR` when set (it must be an
absolute path; an empty value counts as unset), otherwise
`<home>/.rusty-biscuit/ci-evidence`. `pending::evidence_dir` takes the
environment and home directory as arguments, so callers decide where they
come from.

```text
<evidence dir>/pending-upload/rb/
├── <bundle id>/
│   ├── manifest.json          the bundle's manifest; its SHA-256 is the bundle id
│   ├── acknowledgments.json   which targets are already published
│   └── members/<sha256>       one file per member, named by its digest
├── <bundle id>.lock           held while a replay publishes the bundle
└── .staging-<nonce>/          a bundle being written (never read)
```

The bundle ID is the SHA-256 of the canonical manifest, so recording the same
run twice produces the same bundle. Recording a run whose ID already exists
with different bytes on disk is an `Integrity` error, and so is opening a
bundle whose manifest or members no longer match their digests.

The source report files are copied into the bundle, never moved, so the run
root is left as the producer wrote it.

## A bundle's lifecycle

```mermaid
stateDiagram-v2
    [*] --> Staging: record
    Staging --> Pending: rename into place
    Staging --> [*]: crash (cleaned up on next open)
    Pending --> Publishing: append / replay takes the lock
    Publishing --> Pending: a target failed (Retained)
    Publishing --> Removed: every target acknowledged (Published)
    Pending --> Pending: another replay holds the lock (Busy)
    Removed --> [*]
```

- **Staging.** The bundle is written into a `.staging-` directory, every file
  is flushed to disk, and the directory is renamed into place. A crash before
  the rename leaves no bundle; the next `PendingStore::open` removes the
  leftover staging directory unless a live writer still holds its lock.
- **Publishing.** `EvidenceClient::append` (or `pending::replay_all` for every
  pending bundle) takes the bundle's lock. If another process holds it the
  result is `Busy` and nothing is sent. Each target not yet acknowledged is
  appended as [storage.md](storage.md) describes: blobs first, then the
  revision, then the index, then a check that every blob still exists,
  restoring any that vanished from the bundle's own copy.
- **Acknowledging.** Only after a target's append returns successfully is it
  added to `acknowledgments.json`, which is replaced atomically (write a
  temporary file, flush, rename). A crash at any point leaves the previous
  complete state, so at worst a target is sent again, and sending again is
  harmless because every write is content-addressed or conditional.
- **Removal.** When every target is acknowledged the bundle is removed
  (`Published`). Otherwise it stays (`Retained`) with each failed target's
  error, and a later replay continues from the acknowledged state.

A merge that would make a cell record larger than the record limit fails that
target and leaves the bucket's index untouched; the bundle stays pending
rather than losing evidence.

## Configuring the bucket

`config::load(env, home)` finds the bucket and credentials. Like
`evidence_dir`, it takes the environment and home directory as arguments. It
never reads ambient AWS or Cloudflare credential files.

Variables come first. Each family is all four values or none:

| Writer (read-write) | Reader (read-only) |
|---|---|
| `EVIDENCE_R2_ENDPOINT` | `EVIDENCE_R2_READ_ENDPOINT` |
| `EVIDENCE_R2_BUCKET` | `EVIDENCE_R2_READ_BUCKET` |
| `EVIDENCE_R2_ACCESS_KEY_ID` | `EVIDENCE_R2_READ_ACCESS_KEY_ID` |
| `EVIDENCE_R2_SECRET_ACCESS_KEY` | `EVIDENCE_R2_READ_SECRET_ACCESS_KEY` |

Empty variables are unset. A partially populated family, two populated
families, or an invalid value produces an error naming the field.
Protected commands (promotion, retention, releases, ingestion) require the
complete writer family and never read a file.

Without variables, the host file
`<home>/.rusty-biscuit/evidence-client/config.json` is read, and without that
one the host's [writer key](#the-writer-key-of-a-host):

```json
{
  "kind": "evidence_client_config",
  "schema_version": 1,
  "access": "read-only",
  "endpoint": "https://<account>.r2.cloudflarestorage.com",
  "bucket": "rusty-biscuit-evidence",
  "access_key_id": "<key id>",
  "secret_access_key": "<secret>"
}
```

`config.json` requires `access: read-only`. The endpoint must be `https://` with
an optional port and no path. No file and no variables is no configuration
(`Ok(None)`), not an error.

The file holds a secret, so it is refused unless only its owner can read it:

- **macOS and Linux:** a regular file (not a symbolic link) owned by the
  current user with no group or other permission bits, for example
  `chmod 600 config.json`.
- **WSL2:** the same, and never on a Windows drive mounted under `/mnt/`
  (drvfs), which cannot enforce permission bits.
- **Windows:** owned by the current user, with an access list that grants
  nobody except the owner, `SYSTEM`, and `Administrators`, for example
  `icacls config.json /inheritance:r /grant:r "%USERNAME%:F"`. A file
  created from an elevated shell is owned by `Administrators`, which is
  refused; `icacls config.json /setowner "%USERNAME%"` makes it yours.

An insecure file is an `InvalidInput` error saying what is wrong with it
(for example its mode) without quoting any of its contents. A configuration's
`Debug` output redacts the secret.

### The writer key of a host

A machine that stores its own results or lists of tests holds the bucket's
writer key in `<home>/.rusty-biscuit/evidence-client/writer.env`: the four
`EVIDENCE_R2_*` variables above as `NAME=value` lines, each once. Blank lines
and lines starting with `#` are ignored. This is the file
`evidence-client operator provision apply` writes, so adding the key to a
machine is a copy:

```sh
cd ~/.rusty-biscuit/evidence-client
cp operations/secrets/writer.env writer.env                       # the machine that provisioned
scp writer.env build-linux:.rusty-biscuit/evidence-client/writer.env   # another machine
ssh build-linux chmod 600 .rusty-biscuit/evidence-client/writer.env
```

It is protected by the same rules as `config.json`. `config::direct_writer`
finds the key: the writer variables, else this file. Only direct writes use
it (`publish-receipt`, `publish-bundle`, `plan publish`, and `open-work start-at`). When it is
missing, the error names the file, the variables, and where to copy it from.

## Planned

These are decided but not built yet:

- reading a producer's line-per-observation JSONL output directly;
- reading JUnit XML report contents in `recording::record` itself (today a
  collection's report is attached by digest; only the staging step above
  parses JUnit).

See [input-validation.md](input-validation.md#operational-state) for every
field rule of the bundle, acknowledgment, configuration, and staging
documents.
