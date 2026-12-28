# The evidence authority

The evidence client reads the authority from the canonical repository's
current `refs/heads/main`. The value selects the Git-note path, pauses reuse
and publication, or enables inbox reuse and durable R2 evidence. Every
reader and producer uses the same source.

## Sample the authority

```sh
evidence-client operator cutover --output json
```

The client verifies GitHub repository ID `1131837348`, resolves the exact
main ref to a full commit SHA, and reads
`.github/ci/evidence-authority.json` pinned to that commit. A pull request's
copy of the file has no authority. Protected merges change the signal.

```mermaid
flowchart TD
    A[Resolve canonical main and read its committed file] -->|notes| N[Use Git notes]
    A -->|paused or unreadable| P[Schedule work and keep proof locally]
    A -->|r2| R[Check the inbox and optional R2 reads]
    A -->|Local transport outage| C{Valid owner-only cache?}
    C -->|Yes| D[Use the last validated main reading]
    C -->|No| P
```

The committed file is a strict version-1 `cutover_state`.

```json
{"kind":"cutover_state","schema_version":1,"state":"notes","reason":"Bootstrap and migration staging"}
```

Both body members are required. The reason is a nonempty string. A missing,
denied or invalid live read pauses evidence. Local hosts atomically cache
valid readings at `~/.rusty-biscuit/evidence-client/authority.json` with the
repository ID and main commit. Only a transport outage can select the
cached reading. Actions always requires a live reading.

Bucket credentials are checked independently. A host with inbox access and
no bucket reader can see pending failures, while pending passes stay
unproved until durable ordering is readable. A protected write needs the
writer credential even when authority is `r2`.

Rust callers can inject a `MainAuthority` into
`evidence_client::migration::read_authority`. Python and shell callers can
run `scripts/ci/evidence_client.py authority` for the selected word.

### What CI does under `notes`

- **A pull request** selects its own tests, and reuses the results the pushing
  machine recorded in Git notes.
- **A merge**, and a manual re-check of `main`, starts no test and fails. Only
  the stored lists under `r2` say what `main` still owes
  ([open work](open-work.md)). `gh workflow run ci.yml -f mode=full` still
  tests everything.
- **No GitHub job writes notes.** The pre-push hook and rig legs do.

The committed authority is `r2`. The remaining Git-note code is still to be
removed (**planned**).

## Activate the attempt-proof generations

Moving to R2 does not by itself change what producers write. Until
canonical main enables more, the planner writes resolved-plan 14, captures
write version-1 cell records, and hosted jobs write version-1 envelopes.
Readers already accept both generations, so a mixed deployment, where some
hosts write the old generation and some the new, reads correctly. The
**activation decision** says which generation a given client must use.

```sh
evidence-client activation
python3 scripts/ci/evidence_client.py activation
```

Main enables the attempt-proof generations when both of these hold at the
same main commit:

- the authority (above) is `r2`;
- the committed pin, `.github/ci/evidence-client-pin.json`, carries a
  compatibility document that advertises `resolved-plan` 15 under `existing`,
  and `cell_record` 2, `attempt_proof` 1, `inbox_submission` 2, and
  `hosted_observation_envelope` 2 under `introduced`.

"Advertises" means the table holds that kind at exactly that version. A
generation number names a contract, so a higher number is not accepted as
a substitute. The setup action has already verified that the installed
client matches the pin, so no other switch exists.

```mermaid
flowchart TD
    A{Authority is r2?} -->|notes or paused| L[legacy]
    A -->|r2| P{Pin on main}
    P -->|absent| T
    P -->|not read from main| L
    P -->|unreadable or malformed| R[refused]
    P -->|read| C{Pin advertises every required generation?}
    C -->|no| L
    C -->|yes| T{This client advertises them too?}
    T -->|no| R
    T -->|yes| G[active]
```

| State | Plan | Records and envelopes | Evidence credit | New writes |
| --- | --- | --- | --- | --- |
| `legacy` | 8 | version 1 | yes | yes |
| `active` | 9 | version 2 with attempt proofs | yes | yes |
| `refused` | 8 | version 1 | no: every planned cell executes | no |

Some cases a reader will meet:

- **While main commits no pin**, every client is built from the checkout it
  serves, so there is no older installed client to wait for: a client that
  advertises the generations is `active` (`pin-absent`), and one that does not
  is `refused`.
- **Before the pin advertises the generations**, a client that can read and
  write them stays `legacy` (`pin-not-capable`). Building a candidate
  branch changes only the client's own table, never main's pin, so a
  producer cannot activate anything by compiling new code.
- **After main enables them**, a client that lacks or mismatches any
  required generation is `refused` (`runtime-not-capable`): it must not
  write a generation the pin has moved past, and it does not trust its own
  reading of evidence. A pin main commits but the client cannot read is
  also `refused` (`pin-invalid`), because the client cannot tell whether
  main enabled the new path.
- **An offline host** whose authority comes from the local cache does not
  read the pin and stays `legacy` (`pin-unread`); so does a host that loses
  its connection between the authority read and the pin read. Its
  version-1 writes stay readable by every client.
- **A rollback** pauses the authority with the capable pin still on main.
  The decision becomes `legacy` (`authority-paused`), and the `paused`
  authority separately refuses reuse and publication, as it always does.
- **A launcher whose client cannot answer** (it predates the command, fails,
  or prints an invalid decision) reads that as `refused`
  (`client-unavailable`) under `r2`, with or without a pin, and as `legacy`
  only where the rule needs no client; see the [launcher](cli.md#launchers).

Rust callers use `evidence_client::activation::read_activation` with an
injected `MainAuthority`, or `github_activation` with the process
environment; `decide` is the rule itself. See the
[command reference](cli.md#the-activation-decision) for the output fields.

## Rehearse and run the switch

Dispatch **Evidence cutover** on main with `expected-main` set to the full
current commit SHA. The workflow installs the published client. It checks
the canonical repository, live main tip, operation's authority, and cited
run lineage before it uses a receipt. It checks main and the note refs again
before it certifies the result.

| Operation | Authority | Inputs and result |
| --- | --- | --- |
| `acceptance` | `notes` | Give the setup receipt's commit and digest. The protected writer proves create-only, exact-ETag replacement, stale-ETag refusal, and cleanup. The receipt includes the observed bucket inventory and the next month's projected growth. See [operator setup](operations.md). |
| `export-rehearsal` | `notes` | Run the isolated Git and fake-store rollback fixture. Its post-activation failure stays visible and is exported without changing source refs. |
| `inventory` | `paused` | Capture the exact plan, note refs, and dry-run migration journal. Bundle IDs in the journal bind the proof bytes. No evidence is written. |
| `import` | `paused` | Give the successful `inventory-run-id` at this head. The client's `--inventory` validates the same head, plan, refs, observation records, and proof IDs before any bucket write. The receipt requires a reconciled journal. |
| `compare` | `paused` | Give the inventory ID and its successful `import-run-id`. Compare the notes and R2 decisions on the inventory's plan and refs. Inspect `comparison.json` for accepted cells, selected observations, blockers, and differences. Any unexplained difference fails the run. |
| `export` | `paused` | Give a fresh `inventory-run-id` at the paused rollback head. Recover newer observations into an isolated Git clone and download `export.bundle`. Inspect and reconcile the exported refs before publishing them. |

```mermaid
flowchart LR
    N[Notes authority] --> A[Verify live setup and rehearse export]
    A --> P[Merge paused authority and drain note writers]
    P --> I[Inventory exact head, plan, refs, and proof]
    I --> W[Import or resume from that inventory]
    W --> C[Compare decisions]
    C -->|Zero unexplained differences| R[Merge R2 authority]
    I -->|Head or notes move| I
    R -->|Rollback| PA[Merge paused authority again]
    PA --> X[Inventory and export to isolated notes]
    X --> N
```

Before inventory, disable host note publishers on hooks, seed hosts and test
rigs, and drain any running publisher. Retain pending bundles and hosted
artifacts for replay. The inventory refuses while an older main CI run could
still publish notes, and it captures final refs after the paused authority
takes effect. A changed head, note ref, or proof inventory requires a new
inventory receipt. The previous import journal remains available for
incremental reconciliation. Recheck the head and refs immediately before
merging the R2 authority change. The workflow publishes evidence for that PR
and has read-only GitHub permissions.

After activation, replay retained inputs through protected ingestion and
verify that an R2-only failure still keeps its cell scheduled. For rollback,
recover exported notes under a new paused head and restore notes readers and
publishers after reconciliation. Keep the runtime acceptance, monitoring,
recovery, and activation run IDs with their admitted heads. Each remains
outstanding until the live result is recorded.

## Importing the Git-note evidence

Before activation, the operator copies the evidence recorded in Git notes
into the bucket's `main/` records with `evidence-client import-notes`. The
import is one-way and resumable: it never changes a note ref, it records
every decision in a journal in the bucket, and running it again after an
interruption finishes the remaining writes without repeating any.

```sh
# The pre-cutover inventory: plans every decision, writes nothing.
evidence-client import-notes --dry-run --plan plan.json --repo . --output json

# The import itself (the writer credential, authority notes or paused).
evidence-client import-notes --plan plan.json --repo . --output json
```

`--plan` is the resolved plan pinned at `main`'s tip; its `head` is the tip,
and its input closures give each imported cell its input keys. The import
refuses to write once the authority is `r2`; a dry run still answers.

Whether imported evidence is decided as the Python verifier decides it, on
this repository's real notes, is checked by the differential fixture
([differential.md](differential.md)).

```mermaid
flowchart TD
    A[import-notes] --> B{journal rb/control/migration.json}
    B -->|absent| C[new journal]
    B -->|present| D[keep every decided record and write]
    C --> E[read refs/notes/ci-local/env and ci-remote/env]
    D --> E
    E --> F[decide each note not yet decided]
    F --> G[list this host's pending bundles]
    G --> H{--dry-run?}
    H -->|yes| I[print the inventory; write nothing]
    H -->|no| J[save the journal]
    J --> K[perform one pending write]
    K --> L[save its acknowledgments]
    L -->|more writes| K
    L -->|none left| M[state reconciled]
```

### What is read

- Every `refs/notes/ci-local/<environment>` and
  `refs/notes/ci-remote/<environment>` ref, for each known environment.
  Any other ref under those prefixes (such as the retired
  `refs/notes/ci-local/scope`) is never read, and no ref is ever modified;
  the journal records each ref's object ID so a later reader can tell
  whether a ref moved.
- Only notes on commits that are `main`'s tip or its ancestors. A note on
  any other commit (an open pull request's head, for example) is
  `rejected` with the reason `not-on-main`.
- Report and proof bytes, where they still exist: from the host's report
  directory, or from the run's GitHub artifacts when `GITHUB_TOKEN` or
  `GH_TOKEN` is set. Each one must match the digest and length the note
  recorded.

### What is written

| Note generation | Becomes |
| --- | --- |
| version 3 collection | one bundle per note; every observation keeps its ID and canonical bytes |
| version 4 collection | the version-3 collection inside it, exactly as if the note held only that; its lint and check records (`commands`) are not imported or journaled |
| version 2 receipt | adapted to a collection exactly once; the adapted observations are journaled and never re-adapted (see below for a cell whose report is gone) |
| version 1 receipt | the note's bytes, unchanged, as `rb/legacy/<environment>/<tree>.json` (an exact-tree record) |

A version-2 receipt names each cell's report by path only, so the
adapter reads the report to record its digest. When a completed cell's
report is no longer on the host, the cell is still adapted and imported:
its outcome, counts, and failed tests are kept exactly, and its report
reference carries a digest of 64 zeros and a length of 0, which no bytes
can match. That cell is journaled `unavailable`. A failure stays visible
to verification, and a pass can never qualify. The other cells of the same
receipt are imported with their reports as usual, and a receipt whose
reports are all present adapts to exactly the observation IDs it always
did. For example, a receipt with a passing `alpha` whose report is present
and a failing `beta` whose report expired imports `alpha` as `imported`
with its report bytes and `beta` as `unavailable`; verification then
rejects `beta` for its failure.

For each cell (`{package, environment, gate}`, and the test filter when
one is present) the import keeps the newest result, the newest pass, and
every observation either of them retries. Anything older that a newer
observation on the same lane supersedes (by a retry link or by commit
ancestry) is `superseded-not-imported`, so an unresolved failure is
imported with its retry chain and a superseded one is not.

A bundle is published through the same path as any recorded run: blobs,
then revisions, then indexes, each with a conditional write. Its bytes are
staged under `<evidence-dir>/migration` before the first write. Import
stores a content-addressed recovery copy in the private bucket before adding
a pending bundle to the journal. A new runner can resume without the old
local staging directory. A newer pass without proof stays in the journal
and leaves an earlier qualifying observation eligible.

### Dispositions

Every source record (one observation, or one version-1 receipt) gets
exactly one disposition, with a written justification.

| Disposition | Meaning |
| --- | --- |
| `imported` | written, or about to be written, by the journal write it names |
| `duplicate` | the same note blob on the same commit, or the same observation ID, was already decided in another note |
| `rejected` | not importable: not on `main`, malformed, another environment's or commit's, or its commit or blob is gone |
| `unavailable` | imported for its history, but a report or proof byte could not be retrieved, so it can never qualify as a pass |
| `superseded-not-imported` | a newer observation of the same lane supersedes it |

### The journal

`rb/control/migration.json` is a `migration_journal` document, version 1,
written only by `import-notes`. It is saved before the first write and
after every write, with a conditional write against the ETag it last read,
so two imports never interleave (the second is refused: "another import is
running").

```json
{
  "kind": "migration_journal",
  "main_tip": "<commit>",
  "pending": [{"acknowledged": 0, "bundle": "<sha256>", "head": "<commit>", "scope": "main", "targets": 2}],
  "plan_sha256": "<sha256>",
  "records": [{
    "commit": "<commit>", "disposition": "imported", "environment": "macos-latest",
    "gate": "L1", "generation": "collection", "id": "<observation ID>",
    "justification": "the newest result of biscuit-hash/macos-latest/L1 in main's history", "note": "<blob>",
    "outcome": "pass", "package": "biscuit-hash",
    "ref": "refs/notes/ci-local/macos-latest", "write": "<bundle sha256>"
  }],
  "refs": [{"oid": "<commit>", "ref": "refs/notes/ci-local/macos-latest"}],
  "schema_version": 1,
  "state": "reconciled",
  "writes": [{
    "acknowledged": [{"etag": "\"…\"", "index": "rb/main/biscuit-hash/macos-latest/L1/<inputs>.json", "revision": "<sha256>"}],
    "id": "<bundle sha256>", "kind": "bundle", "state": "complete",
    "targets": ["rb/main/biscuit-hash/macos-latest/L1/<inputs>.json"]
  }]
}
```

- `generation` is `collection`, `receipt` (version 2), `legacy-receipt`
  (version 1), or `unreadable`.
- A write is `bundle` (its ID is the SHA-256 of the bundle manifest, and
  its targets are index keys) or `legacy` (its one target is the legacy
  key). It is `complete` exactly when every target is acknowledged.
- `state` is `in-progress` until every write is complete, then
  `reconciled`.
- `pending` lists the bundles waiting in this host's `pending-upload`
  directory, with how many of their targets are already acknowledged.
  They are reconciled separately: the import reports them and never
  publishes them. Use `inbox submit --bundle <id>` to replay safe, saved public proof.

### Resuming

A run that stops partway (a failed request, a lost host) leaves the journal
`in-progress` with the acknowledgments it reached. Running the same
command again keeps every decided record verbatim, skips every
acknowledged target, and finishes the rest; a write whose bytes are
already stored with the same content counts as done. A run over a
reconciled journal with no new notes writes nothing.

## Rolling back to notes

`evidence-client export-notes --repo <target>` is the rollback path. It
reads the journal, lists every `main/` record, and writes each observation
the journal does not name (one recorded after cutover), with the
predecessors it retries, back as a version-3 collection on
`refs/notes/ci-local/<environment>` of the target repository. Nothing in
the bucket changes.

```sh
git clone --no-checkout <origin> /tmp/rollback
evidence-client export-notes --repo /tmp/rollback --output json
```

An existing version-3 note on the commit is extended, never replaced; an
export that adds nothing is `unchanged`. A note is `skipped` (exit 1) when
the target does not hold the commit, the existing note is not a version-3
collection (a version-4 note is left alone, so its lint and check records
survive) or is another environment's, or an observation ID already in
the note has different content. Without a journal there is nothing to roll
back (exit 7).

Under `notes` (and `paused`) the CI planner's shared selections are neither
looked up nor published: the pre-push hook stores no list of tests and CI's
scope job calculates every selection. The lookup records
already in the bucket stay as they are, and a later lookup under `r2` can
still find one whose planning context matches
([plan transport](plan-transport.md)).

## Retire the legacy service

Complete the protected recovery and preserve its receipt before applying the
staged notes cleanup. Retire the demonstration Worker separately using the
[retirement workflow](retirement.md). The old Git references remain available
for explicit export, rollback and historical inspection.
