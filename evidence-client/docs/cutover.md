# The evidence authority

Evidence moves from Git notes to the bucket in one step, with no period in
which both are authoritative. Every caller that reuses or publishes
evidence (the pre-push hook, rigs, seeding, the planner, and the protected
workflows) is built for both paths and asks one document which to take
before it reuses anything or writes anything.

## What a caller does

```mermaid
flowchart TD
    A[Caller is about to reuse or publish] --> C{Storage configured?}
    C -->|no| N[notes: run the Git-note path]
    C -->|yes| R{Read rb/control/cutover.json}
    R -->|absent| N
    R -->|state notes| N
    R -->|state paused| P[paused: reuse nothing, publish nothing,<br/>keep recorded work locally]
    R -->|unreadable or invalid| P
    R -->|state r2| B[r2: use evidence-client only]
```

| Reading | Authority | Why |
| --- | --- | --- |
| no storage configuration | `notes` | the bucket cannot be authoritative for a caller that cannot reach it |
| document absent | `notes` | the bucket exists but was never activated |
| `state: notes` | `notes` | staged, not activated |
| `state: paused` | `paused` | the operator is draining and importing |
| `state: r2` | `r2` | activated |
| read failed, or the document is invalid | `paused` | an outage must neither reactivate the old path after cutover nor let staged code act before it |

In `paused`, readers schedule every cell they would otherwise reuse, and
producers record into pending bundles without uploading them. Local
execution constraints still apply in every state.

## The document

`rb/control/cutover.json` is a `cutover_state` document, version 1:

```json
{"kind":"cutover_state","reason":"import reconciled","schema_version":1,"state":"r2"}
```

Both members are required; `state` is `notes`, `paused`, or `r2`. Any other
shape, version, duplicate key, or trailing content is invalid and reads as
`paused`. Only the protected operator path writes it (**planned**: the
`operator` commands that pause and activate; until they exist nothing
writes it).

## How to read it

- Rust: `evidence_client::migration::read_authority(store, &keys)`, with
  `None` for an unconfigured caller. It never fails.
- Anything else: `evidence-client operator cutover --output json` (see
  `cli.md`), or `scripts/ci/evidence_client.py authority`, which answers
  `notes` without starting the binary when no storage is configured.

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
  `refs/notes/ci-local/scope` is never read, and no ref is ever modified;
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
| version 2 receipt | adapted to a collection exactly once; the adapted observations are journaled and never re-adapted |
| version 1 receipt | the note's bytes, unchanged, as `rb/legacy/<environment>/<tree>.json` (an exact-tree record) |

For each cell (`{package, environment, gate}`, and the test filter when
one is present) the import keeps the newest result, the newest pass, and
every observation either of them retries. Anything older that a newer
observation on the same lane supersedes (by a retry link or by commit
ancestry) is `superseded-not-imported`, so an unresolved failure is
imported with its retry chain and a superseded one is not.

A bundle is published through the same path as any recorded run: blobs,
then revisions, then indexes, each with a conditional write. Its bytes are
staged under `<evidence-dir>/migration` before the first write.

### Dispositions

Every source record (one observation, or one version-1 receipt) gets
exactly one disposition, with a written justification.

| Disposition | Meaning |
| --- | --- |
| `imported` | written, or about to be written, by the journal write it names |
| `duplicate` | the same note blob on the same commit, or the same observation ID, was already decided in another note |
| `rejected` | not importable: not on `main`, malformed, another environment's or commit's, or its commit or blob is gone |
| `unavailable` | imported for its history, but a report or proof byte could not be retrieved, so it can never qualify as a pass; a version-2 receipt whose report cannot be read is not adapted and is journaled `unavailable` |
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
  publishes them; `retry-upload` does.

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
collection or is another environment's, or an observation ID already in
the note has different content. Without a journal there is nothing to roll
back (exit 7).
