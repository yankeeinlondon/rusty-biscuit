# Retention

This page covers how the evidence store cleans up after itself without
losing evidence anyone still needs. It covers what a retention request
keeps, how it decides that something may be deleted, how it shares the
bucket with producers that are appending at the same moment, and what it
writes down about each decision. Read it before you call
`EvidenceClient::certify_retention`, schedule a sweep, or change anything
that writes under `rb/maintenance/` or `rb/superseded/`.

Some background terms (see [Storage](storage.md) for the store itself):

- A **cell record** holds every observation of one cell (`{package,
  environment, gate}`) at one input key. Each append writes a new immutable
  **revision** of it under `rb/revisions/...` and then moves the cell's
  **index** (for example `rb/main/sniff/macos-latest/L1/tree-<tree>.json`)
  to name that revision.
- A **blob** is a content-addressed report, listing, or completion record
  under `rb/blobs/sha256/<digest>`. Observations cite blobs; a pass counts
  only while the bytes of every blob it cites are present and verify.
- An **ETag** is the version tag the store gives an object each time it is
  written. Retention compares ETags to tell "the same object" from "an
  object with the same name that was rewritten".
- A **plan** is the planner's canonical output, stored by content under
  `rb/plans/sha256/<sha256>`. A **lookup record**
  (`rb/plans/context/sha256/<context>.json`) says which stored plan
  answers one planning context, so a later request with the same context
  can reuse it instead of recalculating. A **conflict marker**
  (`rb/plans/conflicts/sha256/<context>.json`) records that two producers
  disagreed about a context, which turns reuse of it off for good.

## What you can do

```rust
use evidence_client::retention::RetentionRequest;

// The maintenance sweep over every scope.
let certificate = client
    .certify_retention(&RetentionRequest::sweep(context.clone()))
    .await?;

// A pull request was closed. A merged one is cleaned only once a completed
// promotion boundary under `rb/promotions/` covers it.
let certificate = client
    .certify_retention(&RetentionRequest::pull_request_closed(context, 152))
    .await?;

assert!(certificate.cancelled.is_empty() || certificate.deleted.is_empty());
```

Both calls return a `RetentionCertificate` and also store it. Running either
again is always safe: a second run finds less to do, never something new to
lose.

The protected maintenance workflow runs them as `evidence-client retention
sweep` and `evidence-client retention certify --pull-request 152`; each
prints a `retention_run` summary naming the stored certificate (see
[the CLI page](cli.md#retention)).

## What retention keeps

Retention classifies each cell record on its own. It never compares one
input key with another, because inputs often change and then change back,
and a pass at the old inputs is useful again the moment they do.

Within one record it keeps:

- **The latest qualifying pass**, even when a later failure supersedes it.
  A pass qualifies when its run is complete and every blob it cites is
  present with the digest and length it was recorded with.
- **Every unresolved failure and every conflict** (a pass and a failure
  that neither supersedes the other).
- **Everything not yet settled**: a pass with missing bytes, an incomplete
  run, or anything else no qualifying observation supersedes.
- **The retry predecessors** of everything kept, so a kept retry still
  validates.

One observation supersedes another when it is a retry of it on the same
commit, or when it ran on a strict descendant commit. That is the same order
`evaluate` uses, so retention never removes an observation `evaluate` would
still have counted.

When a pull request closes, its records are classified more strictly: only
unresolved failures, conflicts, and their retry predecessors are kept,
because nobody will reuse that pull request's passes.

**Retention never deletes an index.** Indexes are the stable entry points
producers and readers use. Retention shrinks what an index names, and
deletes revisions and blobs.

**Only revisions, blobs, lookup records, and plans are ever deletion
candidates**, and the last two only in a sweep (see
[Plans](#plans)). Everything else is kept, including conflict markers, the
run records and their admitted-commit index under `rb/runs/`, and the
historical anchor certifications under `rb/runs/anchor-certifications/`
([storage.md](storage.md#run-records)). A sweep lists `rb/runs/` and
`rb/anchors/` only to find which plans they cite.

### Example

A record on `main` holds a failure on commit `c1`, a pass on `c2` that is a
retry of nothing, and a pass on `c3`. Both passes verify.

| Observation | Kept? | Why |
|---|---|---|
| fail on `c1` | no | `c2` and `c3` are descendants that pass |
| pass on `c2` | no | `c3` supersedes it |
| pass on `c3` | yes | the latest qualifying pass |

If the `c3` pass's report blob were missing, the `c3` pass would not
qualify, so it would be kept as unsettled and the `c2` pass would be kept
as the latest qualifying one.

## How a sweep runs

A sweep goes through the same steps in each **round**. A round that finds
the store changed under it before deleting starts again, at most
`RETENTION_ROUNDS` (3) times.

```mermaid
flowchart TD
    list[List every index, revision, pin, grace copy, blob,<br/>and plan to the last page] --> read[Read and verify each record]
    read --> base[Read the last complete sweep]
    base --> compact[Compact each index by a conditional write]
    compact --> orphans[Classify revisions no index names]
    orphans --> blobs[Find blobs nothing cites]
    blobs --> cancel{Anything unreadable,<br/>unknown, or too recent?}
    cancel -- yes --> store[Store the certificate; delete nothing]
    cancel -- no --> recheck{Every consulted version<br/>still the same?}
    recheck -- no --> list
    recheck -- yes --> delete[Seal and delete revisions,<br/>then delete blobs]
    delete --> manifest[Store the certificate,<br/>the sweep manifest, and move the pointer]
```

1. **List completely.** Every listing is followed to its last page. A
   listing that errors, or whose continuation does not advance, fails the
   whole request before anything is changed.
2. **Read strictly.** Each index must name its own revision, that revision
   must exist, its bytes must match the index digest, and its header
   must name the same scope, cell, and inputs. Anything that fails these
   checks is a **blocker**.
3. **Compact.** Each record is rewritten to what it keeps, stored as a new
   revision with a fresh UUIDv4 attempt key, and the index is moved to it with a conditional
   write (see [Compaction and concurrent appends](#compaction-and-concurrent-appends)).
   A kept observation keeps its attempt proof and the attachments of the bytes
   that proof cites; a dropped one loses both. The compacted record keeps its
   generation, even when no proof is left.
   Compaction never deletes bytes, so it still runs when something else
   blocks deletion.
4. **Classify orphans.** A revision no index names is deletable only when
   the last complete version-2 sweep, at least 24 hours old, already listed it with
   the same ETag, its index is readable, and nothing it holds that the
   index lacks would be kept. A producer that crashed after writing its
   revision and before moving its index leaves such an orphan; if it holds
   an unresolved failure, it is kept.
5. **Find unreferenced blobs.** A blob is a candidate when no listed
   revision, no compacted revision, no grace copy younger than
   `GRACE_DAYS` (14), and no release or promotion record cites it, and the last
   complete sweep also found it unreferenced with the same ETag.
6. **Recheck.** Before deleting anything, the sweep reads the ETag of every
   index and revision it consulted and every deletion candidate, and lists
   the pin areas again. Any difference, even an object rewritten back to
   identical bytes, gets a new ETag and sends the sweep back to step 1.
7. **Delete.** Each revision that still held a released observation is
   first copied, create-only, to
   `rb/superseded/<yyyy-mm-dd>/revisions/…/<attempt>/<sha256>.json`
   (a **grace copy**). Before deleting a revision, the sweep rechecks its
   own index. The one-hour publication window closes before a revision can
   qualify for deletion. Blobs are deleted last.
8. **Delete plans.** When nothing above cancelled deletion, the sweep
   deletes the lookup records and plans that are due, lookups first (see
   [Plans](#plans)).
9. **Record the sweep.** The sweep stores its certificate, a **sweep
   manifest** listing what it found unindexed and unreferenced (and, under
   `plans`, the unreferenced plans and the superseded lookups), and moves
   `rb/maintenance/sweeps/latest.json` to the manifest. The next sweep
   compares against this one. A version-2 sweep is still a usable baseline
   (it simply found no plans); a historical version-1 sweep can be read,
   and a new sweep establishes a fresh deletion baseline.

### Two sweeps, at least a day apart

Nothing is deleted on the evidence of a single sweep. A sweep less than
`SWEEP_SPACING_SECONDS` (24 hours) after the last complete one deletes
nothing, writes no manifest, and leaves the pointer where it was. The first
sweep ever only records what it found.

An example timeline for a cell whose pass `p1` supersedes an older pass
`p0`:

| Day | What the sweep does |
|---|---|
| 0 | Compacts the record to `p1`. The two older revisions are now unindexed and recorded in the manifest. `p0`'s report blob is still cited by them. |
| 0, an hour later | Too soon after day 0: deletes nothing and says so in `cancelled`. |
| 1 | The older revisions were unindexed in both sweeps with the same ETag: they are sealed under `rb/superseded/<day 1>/` and deleted. The grace copies still cite `p0`'s report. |
| 15 | The grace copies are 14 days old and no longer count: `p0`'s report is unreferenced for the first time and is kept. |
| 16 | Unreferenced in both sweeps: the report is deleted. `p1` and its report are untouched. |

Grace copies themselves are expired by the bucket's lifecycle rule, not by
the client.

## Plans

Four kinds of object are stored under `rb/plans/`, and a sweep
classifies all of them with the same two-sweep machinery as blobs. A pull
request cleanup never touches them. Only a client whose generation table
includes `plan_context` 1, `plan_supersession_page` 1, and `sweep_manifest`
3 classifies them: the **Evidence maintenance** workflow refuses to sweep
with an older pinned client, which would read a version-3 manifest as an
unreadable baseline and delete nothing. Plans have no separate lifetime or
allowance: a deleted lookup or plan only costs the next request a fresh
selection, never required work.

| Object | Kept while | Deleted |
|---|---|---|
| lookup record | it is not superseded, or was superseded less than 14 days ago (`SUPERSEDED_PLAN_DAYS`) | 14 days after supersession |
| plan bytes | anything cites them | after two complete sweeps at least 24 hours apart both found them unreferenced, with the same ETag |
| [list of a commit](storage.md#the-list-of-a-commit) | always, with the plan bytes it names | never |
| conflict marker | always | never: it fences its context, so reuse stays off even after the lookup is gone |

### When a lookup is superseded

Lookup records are grouped by repository, integration ref, event, request
mode, and **exact** integration base (an unavailable base groups only with
an unavailable base). A lookup is superseded once another lookup in its
group names a head that is a **strict descendant** of its own, as the same
ancestry check the cell-record classification uses decides. Two lookups on
the same head never supersede each other, lookups on unrelated histories
never do, and a commit Git cannot place orders nothing, so its lookup is
kept.

Because the base must match exactly, two pushes to `main` with different
bases (the usual case: each push's base is the previous tip) are in
different groups and never supersede each other, so `main`'s push lookups
mostly stay. Nothing reads them back as candidates either, because a push
always recalculates its selection
([who looks up](../../ci-planner/docs/operations.md#which-callers-look-up-and-publish)).
They cost storage only: each one, and the selection bytes it keeps cited.

The 14 days run from the verified start (`producer.started_at`) of the
**earliest-started** descendant. Each sweep manifest records every
superseded lookup with that successor and start, and the next sweep starts
from the earlier of what it observes and what was recorded, so deleting
the successor never resets or extends the period.

```mermaid
flowchart LR
    c1["lookup at c1"] -->|c2 descends from c1| c2["lookup at c2, started day 0"]
    c2 -->|c3 descends from c2| c3["lookup at c3, started day 5"]
```

| Day | What the sweep does with the lookup at `c1` |
|---|---|
| 0 | superseded by `c2` (started day 0); recorded in the manifest |
| 2 | `c2`'s lookup was deleted; `c3` started on day 5, but the recorded day 0 is earlier, so it stands |
| 13, 23 h | still kept |
| 14 | deleted |

### What cites a plan

A plan is referenced, and kept, when any of these name its digest:

- a coverage anchor, `rb/anchors/<environment>.json`;
- a historical coverage certification, by its key
  `rb/runs/anchor-certifications/<environment>/<certification>/<plan>.json`;
- a run record's `post-merge-record.json` (the attempt's `manifest.json`
  copies the same digest);
- a promotion boundary or a release manifest;
- any lookup record still stored. The bytes a lookup names are therefore
  never deleted in the sweep that deletes the lookup: lookups go first, and
  their bytes, once unreferenced, follow the two-sweep rule.

A plan that only a digest names (no lookup at all) is kept like any other.
An upload nothing cites, such as selection bytes whose lookup was never
written, is an **orphan**: the first sweep records it as unreferenced and
the next one at least 24 hours later deletes it if nothing cites it then.

### Deleting safely while writers run

Before each deletion phase the sweep lists `rb/plans/` and every citing
area again and reads whatever changed, and it deletes an object only while
it still has the ETag it was classified with. A citation or lookup that
lands while the sweep runs therefore keeps its plan. A writer that cites a
plan can still lose that race by a moment, so every protected writer of a
citation (anchor advance, promotion, release authorization) checks after
its write, and before it reports success, that the plan's bytes are stored
and puts them back with the same create-only write if they are not.

```mermaid
sequenceDiagram
    participant W as Writer
    participant S as Store
    participant R as Sweep
    W->>S: put plan (already there)
    R->>S: list citations: none
    W->>S: write the citation
    R->>S: delete plan (same ETag)
    W->>S: HEAD plan: absent
    W->>S: put plan again
    W-->>W: report success
```

### When plans are protected

Plan deletion fails closed. Each of these withholds **every** plan deletion
in the sweep and is listed in the certificate's `plans.withheld`; cell
records and blobs are classified and deleted as usual:

- an object under `rb/plans/` outside the layout, or a lookup record or
  conflict marker that is unreadable, does not validate, names another
  context, or belongs to another repository;
- a citing object (anchor, run record, promotion boundary, release
  manifest) that is unreadable or does not validate, or a key under
  `rb/anchors/` or `rb/runs/` outside their layouts;
- an object that changed between its listing and its read.

While a reference is unknown, the sweep also records no plan as
unreferenced, so the next sweep cannot pair it. A listing that cannot be
completed fails the whole request, as for every other prefix.

A deletion that fails part way is recorded too: the certificate lists what
was deleted and says in `plans.withheld` that the deletion was interrupted,
and the sweep does not move the pointer, so the next sweep compares
against the same baseline and finishes the rest.

## Pull-request cleanup

A pull-request close request cleans `rb/prs/<number>/` and the source
branch's `rb/branches/<digest>/` prefix. The caller asserts that the pull
request is closed; the forge supplies whether it merged and which branch it
came from. A pull request the forge does not know is `InvalidInput`.

- **Not merged:** its records are compacted to their unresolved failures,
  conflicts, and retry predecessors. Revisions the last complete sweep
  already found released are deleted the same way a sweep deletes them.
- **Merged:** cleanup needs proof that the merged result's evidence has been
  promoted: a completed promotion boundary (`rb/promotions/<head>.json`)
  whose `pull_requests` lists it. Retention reads every boundary itself
  (`promotion::covered_pull_requests`). When none covers the pull request,
  or a boundary does not validate, the stored certificate's `cancelled` says
  so, and nothing is read, compacted, or deleted. See
  [Promotion](promotion.md).

An observation that lands while the cleanup runs (one the request did not
see when it first read that index) is always kept and left for the next
request to classify. An upload after the close still appends to the kept
index.

## Compaction and concurrent appends

Producers append while retention compacts, and both move the same index by
a conditional write (`If-Match: <etag>`). Whoever loses rereads and tries
again:

```mermaid
sequenceDiagram
    participant P as Producer
    participant S as Store
    participant R as Retention
    R->>S: read index (ETag e1)
    P->>S: append: index e1 -> e2
    R->>S: write compacted index if e1
    S-->>R: 412 (now e2)
    R->>S: reread index (e2), classify again
    R->>S: write compacted index if e2
    S-->>R: written (e3)
```

- **The append loses:** the producer rereads the compacted record, merges
  its observation into it, and writes again. Nothing it indexed is lost.
- **The compaction loses:** retention rereads, keeps the new observation,
  and compacts again. It gives up after `APPEND_ROUNDS` attempts, never
  overwriting.
- **A lost response:** if the write succeeded but the answer was lost,
  the reread shows the index already names the compacted revision.

A producer also checks its blobs after it moves the index and restores any
that are missing. If a sweep deleted a blob the producer was just citing,
the producer puts it back. If the producer crashed before that check, its
pass cites missing bytes: `evaluate` does not accept it, a failure citing
the same blob stays visible with its metadata, and later sweeps keep both
because neither qualifies.

## The certificate and its documents

Every request stores what it decided. All of these documents are at most
1 MiB. A list that could be longer is stored as **inventory pages**, each
named by the SHA-256 of its bytes, and the document holds **page
references** (`sha256`, `bytes`, `entries`) instead of the list itself.

| Key | Document | Holds |
|---|---|---|
| `rb/maintenance/certificates/<sha256>.json` | `retention_certificate` (version 2; version 1 is still read) | the request, time, rounds, `complete`, `cancelled` reasons, pages of what was `consulted`, `preserved`, `compacted`, `sealed`, and `deleted`, and, for a sweep, its `plans` coverage |
| `rb/maintenance/pages/<sha256>.json` | `inventory_page` | up to 1 MiB of `{key, etag}` entries, sorted by key; an absent `etag` means the object was absent |
| `rb/maintenance/pages/<sha256>.json` | `plan_supersession_page` | up to 1 MiB of `{context, successor, started_at}` entries, sorted by context: each superseded lookup, its earliest-started successor, and that start |
| `rb/maintenance/sweeps/<sha256>.json` | `sweep_manifest` (version 3; versions 2 and 1 are still read) | the time, the previous sweep, the certificate's digest, pages of the revisions found `unindexed` and the blobs found `unreferenced`, and `plans`: pages of the plans found `unreferenced` and of the lookups found `superseded` |
| `rb/maintenance/sweeps/latest.json` | `sweep_pointer` | the last complete sweep's digest, length, and time; a version-2 pointer names a version-2 or version-3 manifest |

The certificate's lists mean:

- `consulted`: every index, revision, and pin, with the ETag the decision
  rests on.
- `preserved`: everything the decision keeps: each revision an index
  names, each unindexed revision that was kept, each release snapshot, and
  (in a sweep) each blob something cites.
- `compacted`: each index that was rewritten, with its ETag after the
  rewrite.
- `sealed`: each grace copy written, with its ETag.
- `deleted`: each revision, blob, lookup record, and plan deleted, with the
  ETag it had.

A sweep certificate's `plans` block says that `rb/plans/` was covered and
how each object there was classified. Every listed lookup and plan is
counted once:

```json
{"conflicts":1,"withheld":[],
 "lookups":{"retained":12,"superseded":3,"protected":0,"deleted":2},
 "bytes":{"cited":14,"unreferenced":1,"protected":0,"deleted":1}}
```

- `lookups.protected` and `bytes.protected` count what was due, or could
  not be classified, and was kept because the sweep withheld or could not
  finish deletion; `withheld` says why, or the certificate's `cancelled`
  when deletion was cancelled for the whole sweep.
- `bytes.unreferenced` counts plans found unreferenced that are not yet
  due (first sighting, or a changed ETag).

A certificate with `complete: false` names at least one reason in
`cancelled`, and a certificate with any `cancelled` reason deleted nothing.
Field-by-field validation is in [Input validation](input-validation.md).

## When retention refuses

Retention fails closed: when it cannot be sure, it keeps.

| Situation | Result |
|---|---|
| A listing errors or cannot be completed, or the store refuses a request | `Err`, nothing changed |
| An index, revision, sweep manifest, or page is unreadable or does not validate | a `cancelled` reason, `complete: false`, nothing deleted (compaction elsewhere still runs) |
| An object outside the layout, a release manifest, pin page, record snapshot, or promotion boundary that does not validate, or any legacy receipt | a `cancelled` reason, nothing deleted (a legacy receipt has no reader yet) |
| A plan object, anchor, or run record that cannot be read or classified | a `plans.withheld` reason: no plan or lookup deleted; everything else proceeds |
| A plan deletion that fails part way | what was deleted is in the certificate, a `plans.withheld` reason says so, and the pointer stays for the next sweep to finish |
| No complete sweep yet, or the last one is less than 24 hours old | a `cancelled` reason, nothing deleted |
| The store changed before deletion in every one of 3 rounds | `Unavailable` |
| Another sweep moved the pointer first | `Unavailable`; the next sweep compares against that one |
| A request for another repository | `InvalidInput` |

## Release and promotion documents

Retention never deletes anything under `rb/releases/` or `rb/promotions/`,
and it reads every object there on each request, because those documents
decide what else must stay:

| Object | Retention checks | Then keeps |
|---|---|---|
| A release manifest, `rb/releases/<tag>.json` | it validates, is this repository's, and names `<tag>` in its batch; its pin pages verify; every snapshot its pins name exists | every blob its pins cite, and its plan |
| A pin page, `rb/releases/<lead tag>/pins/<sha256>.json` | its bytes hash to its key | every blob its pins cite, even when no manifest names it |
| A record snapshot, `rb/releases/<lead tag>/<package>/<environment>/<gate>/<inputs>/<sha256>.json` | its bytes hash to its key and it is the record of that cell and inputs | every blob its record cites |
| A promotion boundary, `rb/promotions/<head>.json` | it validates and describes `<head>` and this repository; each source names a revision of its own cell that exists with the cited digest | every source revision, the blobs those revisions cite, and its plan |

A pin page or snapshot that no manifest names is what an authorization
leaves when it was refused after pinning (for example, main moved). It is
kept and read like a cited one.

A promotion boundary keeps the pull-request revisions it read (its
sources), and their blobs, so the boundary can still be checked against
them; the observations it promoted were also merged into main's own
records, which cite their blobs. It keeps its plan as well.

```text
rb/releases/alpha-v1%2E0%2E0.json                                    manifest
rb/releases/alpha-v1%2E0%2E0/pins/9f….json                           pin page  -> blobs
rb/releases/alpha-v1%2E0%2E0/alpha/macos-latest/L1/tree-cc…/4b….json  snapshot  -> blobs
```

Any object that fails its check adds a `cancelled` reason naming it, so
nothing is deleted while it exists. See [Release](release.md) for how these
objects are written.

## Expiry of grace copies

Grace copies are not deleted by retention. The bucket's lifecycle rule
`rb-superseded-grace` expires objects under `rb/superseded/` 14 days after
they were written, and retention stops counting a grace copy as a
reference after the same 14 days. `evidence-client operator provision`
creates and checks that rule (see [Operations](operations.md#provision-the-bucket)).

## Planned

- **A reader for legacy receipts:** until one exists, any object under
  `rb/legacy/` cancels deletion.

## Follow a write during a sweep

```mermaid
flowchart LR
    Blob[Append stores proof blob] --> Revision[Append stores immutable revision]
    Revision --> CAS[Append replaces index with exact ETag]
    CAS --> Live[New citation becomes live]
    CAS --> Retry[Changed ETag makes append reread and retry]
    Scan[Sweep scans all live references] --> Mark[First complete unreferenced sweep]
    Mark --> Recheck[Next complete sweep checks references again]
    Recheck --> Keep[Keep if cited]
    Recheck --> Prune[Conditionally prune if still unreferenced]
```

A report that disappeared before a reader could verify it leaves the cell
scheduled. A sweep must complete before it contributes to garbage collection.
