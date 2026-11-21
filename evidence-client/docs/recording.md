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
    collection,        // the producer's bytes, unchanged
    run_root,          // absolute; relative report paths resolve against it
};
let recorded = recording::record(&request, &git, &NativeFiles, &pending).await?;
println!("tests: {:?}, bundle {}", recorded.test, recorded.bundle.id());
```

Recording does this, in order, and stages nothing until every step passes:

1. Checks the request: the collection is valid, its head and tree are the
   source's, every cell it names is in the plan, the run root is absolute,
   and a branch scope is the digest of the source branch.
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

### Test outcome and publication outcome are separate

A run's **test outcome** (`Passed`, `Failed`, or `Incomplete`) is fixed when
it is recorded. Publishing is a second, advisory step whose result never
changes the test outcome:

```rust,ignore
let outcome = recording::publish(&client, &recorded).await;
// outcome.test is the run's result; outcome.publication says whether the
// evidence reached the bucket. A failed publication leaves the bundle
// pending for a later replay.
```

So a passing run on a host that cannot reach the bucket is still a passing
run; its evidence waits on disk.

## From a staged hook run to a collection

The pre-push hook does not write a collection itself. It leaves a
**staging directory** and `evidence-client record-cells` turns that into
one (`recording::staged`):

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

A rig leg (`publish-receipt --kind rig`) builds a one-cell receipt the same
way with `staged::rig_receipt`, after the leg's captured facts (the remote
capture's before and after sessions) have ruled out another cell, plan, or
tree, a smoke capture (such as a filter other than the plan's narrowing of
the cell), and a checkout that changed during the run.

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
one it recorded, under that identity. Hosted ingestion is the producer that
uses this today (see [hosted.md](hosted.md)).

`recording::main_retry_predecessor` reads back the `main/` record of a
cell's exact tree and returns the observation a new run at the same head
retries, which is what `retry-predecessor` prints.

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
    filter: None,                     // the run's test filter, if any
    features: None,                   // Cargo feature arguments overriding the plan's
    outputs: vec!["target".into()],   // where ignored build output is expected
    staging,                          // new, absolute, outside the checkout
}, &GitCheckout, &host_facts)?;
for line in session.preflight() {
    eprintln!("{line}");
}
```

`begin` writes nothing until the request is valid. It refuses (as
`InvalidInput`, exit 2 on the command line) a cell the plan does not hold,
cells of more than one environment, an archive run of `lint` or `check` or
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
| `tracked` | no tracked file differs from the index |
| `untracked` | there is no untracked file |
| `ignored` | every ignored path lies inside a declared output directory |

A declared output must be the ignored directory itself: with `outputs:
["target"]`, `target/debug/x` passes, a stray `generated.log` fails, and
declaring `build/out` does not cover an ignored `build/` directory.

The preflight prints the cells, the mode, and either `capture: reusable` or
one `capture: smoke: <code>: <detail>` line per reason the attempt cannot
earn reuse. A smoke run still runs and is still recorded; it just never
proves a pass.

| Smoke code | Why |
| --- | --- |
| `dirty-checkout` | a before check failed (the detail names the paths) |
| `shared-checkout` | `Isolation::Shared`: matching status checks are not isolation |
| `isolation-unavailable` | a checkout named as a private snapshot is not a linked worktree |
| `filter-mismatch` | the filter is not exactly the planner-narrowed filter of every selected cell |
| `feature-override` | feature arguments other than the plan's |
| `native-on-archive-only` | a native run of a test cell on an archive-only environment |
| `contract-unknown` | the plan has no execution contract for the environment |
| `host-mismatch` | this host's OS, WSL2 status, or architecture is not the environment's |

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
writes; they pass `Isolation::DisposableCheckout`.

### After the run: `finish`

```rust,ignore
let finished = capture::finish(&FinishRequest {
    staging, session: session.id().to_owned(),
    context, scope, reference,        // as for recording::record
    collection: Some(collection),     // the version-3 collection; None for commands only
    commands,                         // CommandCapture { observation, argv } for lint/check
    run_root,                         // where the run's relative references resolve
    outcome: AttemptOutcome::Completed,
    tools,                            // rust, nextest (required with a collection), others
    build,                            // ActualBuild: target, profile, flags, config_sha256, linker
    archive: None,                    // Some(ArchiveProof) exactly in archive mode
    companions,                       // CompanionOutcome per companion activity and its reports
    writes: ProofWrites::Legacy,
}, &GitCheckout, &git, &NativeFiles, &pending).await?;
```

`finish` reads the session back and refuses it unless its bytes still have
the session ID, then refuses observations of cells, an environment, a head,
or a tree the session did not bind, and a command observation that retries
an observation neither in the same run nor named in `predecessors`. It runs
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
backends the observation records, and the companion activities. A test
observation with no expected listing in the run root gets no proof, and
`finished.unproved` says so.

Proofs record facts, never verdicts. Each smoke reason is something the
verifier refuses: a failed check, a shared checkout, the filter, features,
or mode the run actually used. An attempt whose outcome is `Failed` or
`Cancelled` records its after checks as `unchecked`, because nothing ran
through to a completion that could be checked, and its test outcome is
never `Passed`. Failed, cancelled, and incomplete attempts are staged like
any other, so they stay visible and replayable; none can prove a pass.
`finished.reusable` is true only for a reusable session whose attempt
completed with every after check passing.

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
| `cells` | non-empty list of `{package, environment, gate}`, sorted, unique, one environment |
| `mode` | `native` or `archive` |
| `filter` | optional non-empty string |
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
Protected commands require the complete writer family.

Without variables, the host file
`<home>/.rusty-biscuit/evidence-client/config.json` is read:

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

Host files require `access: read-only`. The endpoint must be `https://` with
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
  `icacls config.json /inheritance:r /grant:r "%USERNAME%:F"`.

An insecure file is an `InvalidInput` error saying what is wrong with it
(for example its mode) without quoting any of its contents. A configuration's
`Debug` output redacts the secret.

## Planned

These are decided but not built yet:

- reading a producer's line-per-observation JSONL output directly;
- reading JUnit XML report contents in `recording::record` itself (today a
  collection's report is attached by digest; only the staging step above
  parses JUnit).

See [input-validation.md](input-validation.md#operational-state) for every
field rule of the bundle, acknowledgment, configuration, and staging
documents.
