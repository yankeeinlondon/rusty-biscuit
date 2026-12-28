# Promotion

This page covers how evidence recorded for a pull request becomes evidence
for `main` once the pull request merges. It explains what one promotion
reads and writes, which records it carries over and which it leaves behind,
and why a promotion that crashes halfway can simply be run again. Read it
before you call `EvidenceClient::promote`, wire promotion into the
post-merge workflow, or read `rb/promotions/` from another module.

Some background terms (see [Storage](storage.md) for the store itself):

- A **scope** is the part of the bucket a record was written under:
  `main/`, `prs/<number>/` for an open pull request, or
  `branches/<digest>/` for a branch pushed before its pull request existed.
  A `main` reader only ever reads `main/`, so pull-request evidence is
  invisible to it until promotion copies it there.
- An **input key** is the `{inputs}` part of a cell's key: the cell's
  gate-input identity (a hash of the committed files the cell's tests read),
  `tree-<tree>` for a cell with no declared inputs, or
  `narrowed/<filter-digest>/tree-<tree>` for a run of only the tests that
  read a changed file (`narrowed-test-code/…` for a run of only the tests
  that use changed test code); either may end in an identity instead. Two
  commits with the same input key tested the same inputs. See
  [Input identity](input-identity.md).
- The **forge** is GitHub, reached through the `Forge` trait, which tells
  promotion which pull requests merged and where their branches came from.
- A **promotion boundary** is the document `rb/promotions/<head>.json`. It
  exists only once a promotion of that `main` head finished.

## What you can do

```rust
use evidence_client::promotion::PromotionRequest;

// The post-merge run admitted `head` (a commit on main). `plan` is the
// canonical plan bytes for that head.
let request = PromotionRequest::every_cell(context.clone(), head, &plan, "plan.json")?;
let boundary = client.promote(&request).await?;

for cell in boundary.missed() {
    // Nothing proves this cell on main yet; it stays scheduled.
}
let covered: Vec<u64> = boundary.covered().collect();
```

`PromotionRequest::new` takes an explicit list of cells instead of every
cell of the plan. The request never reads the current directory: the head,
the plan, and the cells are all passed in, and the plan is validated before
anything is read.

From a workflow, the protected post-merge job runs the same operation:

```sh
evidence-client promote --head "$HEAD" --plan plan.json [--cell alpha/ubuntu-latest/L1 ...] [--repo .] --output json
```

It prints the `promotion_boundary` it wrote (an empty one for a direct
push) and exits 0; see [the CLI page](cli.md#promote) for its refusals.

Retention learns which merged pull requests are acknowledged by a
completed boundary with `promotion::covered_pull_requests(store, keys,
context)`, a map from pull-request number to the head of the boundary that
covers it.

## The promotion flow

One call promotes everything merged since the last completed promotion, in
this order:

```mermaid
flowchart TD
    start([promote H]) --> done{promotions/H.json exists?}
    done -- yes --> return[return the stored boundary]
    done -- no --> prev[find the latest completed boundary<br/>that is an ancestor of H]
    prev --> list[read every forge page of merged pull requests]
    list --> pick[keep those whose merge commit is in H's history<br/>and not in the previous boundary's]
    pick --> keys[compute each requested cell's input keys at H]
    keys --> read[read prs/N and branches/digest at those keys]
    read --> compare[recompute each group's inputs at its original head]
    compare --> append[merge matching groups into main/ by the append protocol]
    append --> pointer[advance each promoted cell's latest.json]
    pointer --> plan[store the plan under plans/sha256/]
    plan --> boundary[create promotions/H.json, create-only]
    boundary --> return2[return the boundary]
```

Any error at any step returns the error and writes no boundary. Once the
boundary is stored, the promoter checks its plan is still stored and puts it
back if a retention sweep deleted it as unreferenced in between
([retention.md](retention.md#deleting-safely-while-writers-run)).

## Rules

### 1. Promotion starts at the last completed boundary

Promotion lists `rb/promotions/` and picks the newest boundary whose head is
an ancestor of *H*. Only pull requests merged after it are processed:

```text
promotions/M1.json covers #1          (completed earlier)
promote(M2): previous = M1, covers #2  (#1 is not read again)
```

A boundary at a head Git cannot place is treated as not an ancestor, so an
older one is chosen. That only makes promotion re-read pull requests an
earlier boundary already covered, which is harmless; it never skips one.

### 2. Every forge page is read, and every merge is verified

The forge lists merged pull requests a page at a time. Promotion follows
each page's cursor until there is none, so a long gap (several merges while
a run was pending) is still complete. A page that cannot be read is an
error, never a short listing.

Each listed pull request must have a number, a head repository, a head
branch, a full head commit, and a merge commit. Then Git decides:

| Merge commit | Result |
| --- | --- |
| in *H*'s history, not in the previous boundary's | covered by this boundary |
| in the previous boundary's history | already covered; skipped |
| not in *H*'s history | merged after *H*; the next promotion covers it |
| unknown to Git | error: promotion needs the full history of `main` fetched |

The last row is an error rather than a skip because skipping would let the
next boundary treat that pull request as covered.

### 3. A direct push completes an empty boundary

When nothing merged since the previous boundary (a direct push to `main`),
promotion writes a boundary with no pull requests and no sources, and every
requested cell `missing`. The next promotion starts after it.

### 4. Records are looked up at the head's input keys

For each requested cell, promotion computes the same input keys a reader at
*H* would probe (`qualification::input_descriptors`): the gate-input
identity when the plan declares the package's inputs (for a cell carrying a
registered maintenance check, its maintenance identity over the check's
declared inputs instead; see [qualification.md](qualification.md)), and the
exact tree. A narrowed key is probed where a reader probes it: a `narrowed/`
key in all four environments, a `narrowed-test-code/` key only in the cell's
own.

A narrowed record stays narrowed. When *H*'s plan asks for a whole tier,
promotion never probes a narrowed key, so a pull request that ran only two
tests of `sniff`'s L1 leaves `main`'s whole L1 cell `missing`, and it runs.

Each key is read in every covered same-repository pull request's
`prs/<number>/` and in its source branch's `branches/<digest>/`. The branch
digest comes from the forge's head repository ID and head branch, never
from a name the caller supplies. A fork pull request is covered, but its
prefixes are never read: fork jobs hold no credentials, so nothing there
can be trusted.

Each of those prefixes is listed once, and only the keys it holds are read.
The first promotion covers every pull request ever merged, and most hold
nothing: one read per prefix and key took more than 17 minutes on GitHub
(2026-12-28), so the job was cut off before it wrote a boundary, and every
later merge would have started over.

An absent index is a **miss**: the cell is recorded as `missing` and stays
scheduled. It does not stop the boundary from completing. An index that
exists but cannot be read or does not validate is an error.

### 5. Only groups whose committed inputs match *H* are promoted

A record's key alone proves nothing. For each original group in a found
record, promotion recomputes the inputs at the group's **original** head,
with *H*'s plan:

| Key | Compared | Outcome |
| --- | --- | --- |
| gate-input identity | the same identity (closure or maintenance) recomputed at the group's head | `promoted`, `inputs-differ`, or `inputs-unproved` (a Git object is missing) |
| `tree-<tree>`, narrowed | the group's tree | `promoted` or `inputs-differ` |

Only `promoted` groups are copied. A record whose producer's key no longer
matches *H* (main changed the package since) is simply not found at *H*'s
key, so it is never promoted either.

This is what makes squash and rebase merges work: the pull request's head
is not in `main`'s history, but its inputs can still be compared, so its
evidence is admitted when they match.

```text
P1 (alpha v2) ──squash──> M1 (alpha v2)    identity equal: promoted
P3 (alpha v1, beta v3) ──rebase──> M3 (alpha v2, beta v3)
                                           beta promoted, alpha missing
```

A maintenance result promotes the same way: a sweep check whose declared
inputs are equal at the pull request's head and at *H* is promoted under its
maintenance identity even when the two trees differ.

Promoted groups keep their original collection ID, head, tree, observations,
and retry links byte for byte. Promotion never writes an observation, so it
never claims a test ran at the merge commit. A promoted observation's attempt
proof, with the attachments of the bytes it cites, moves with it unchanged: a
proof names no storage scope. The copy keeps the source record's generation
(see [contracts.md](contracts.md#cell-record-generations)).

### 6. Copies merge into main through the append protocol

The groups promoted for one cell and input key, from every pull request,
are merged into one record and appended to `main/` with `append_record`.
That means an existing `main` record is merged, not replaced (a post-merge
run's observations and the promoted ones both survive), and an identical
copy is a no-op. Promoted records cite blobs that are already in the
bucket; the append re-reads them there and never duplicates them. A cited
blob that is gone is an error (`Missing`).

After a cell's appends, its `latest.json` is advanced to name the record
under the cell's first promoted key (the identity key when there is one) for
head *H*. The pointer never moves backward; see
[Main's pointer](storage.md#mains-pointer).

### 7. The boundary is written last, create-only

`promotions/<H>.json` (`promotion_boundary` version 1) is created only after
every lookup and merge finished. It records:

- `previous`: the previous boundary's head (absent for the first one);
- `pull_requests`: each covered pull request as the forge reported it;
- `cells`: each requested cell, `promoted` or `missing`;
- `sources`: every record found, with the index key, its exact ETag, the
  revision it named, and each original group's context (collection ID or
  command run, environment, head, tree) and comparison outcome. Retention
  holds the cited revision and its proof bytes;
- `plan_sha256`: the plan, stored at `rb/plans/sha256/<digest>`.

```json
{"kind":"promotion_boundary","schema_version":1,"repository_id":1131837348,
 "head":"<H>","previous":"<M1>","plan_sha256":"<sha256>",
 "pull_requests":[{"number":2,"head_repository_id":1131837348,"head_ref":"refs/heads/feature-2","head_sha":"<P2>","merge_commit":"<M2>"}],
 "cells":[{"package":"alpha","environment":"macos-latest","gate":"L1","outcome":"promoted"}],
 "sources":[{"pull_request":2,"scope":"prs/2","package":"alpha","environment":"macos-latest","gate":"L1",
   "inputs":"<identity>","index":"prs/2/alpha/macos-latest/L1/<identity>.json","etag":"\"…\"",
   "revision":"revisions/prs/2/…/<attempt>.json","sha256":"<sha256>",
   "contexts":[{"collection_id":"<id>","environment":"macos-latest","head":"<P2>","tree":"<tree>","outcome":"promoted"}]}]}
```

If the boundary already exists when promotion starts, it is returned as is.
If another promoter of the same head created it first, the stored one is
returned. Every field is validated strictly; the field-to-validator map is in
[Input validation](input-validation.md).

## Crashes and replay

Every write before the boundary is idempotent: appends of the same groups
find them already present, the pointer is already equal, and the plan is
content-addressed. A crash at any point leaves no boundary, so the next
promotion of the same head (or of a later head) starts from the same
previous boundary and reprocesses the same pull requests.

```mermaid
sequenceDiagram
    participant P as promote(H)
    participant S as bucket
    P->>S: append alpha into main/
    P->>S: append beta into main/
    Note over P: crash (no boundary written)
    P->>S: rerun: append alpha (already present)
    P->>S: append beta (already present or created)
    P->>S: advance latest.json (unchanged or advanced)
    P->>S: create promotions/H.json
    Note over S: same objects, same boundary bytes<br/>as an uninterrupted run
```

A failed promotion never loses a pull request: if the run for `M1` failed
and the next run is for `M2`, the previous boundary is still the one before
`M1`, so `M2`'s boundary covers both pull requests.

## Errors

| Error | Cause | Boundary |
| --- | --- | --- |
| `InvalidInput` | another repository, a head Git does not hold, or an invalid request | none |
| `Malformed` | forge facts that cannot be verified; a stored index, record, or boundary that does not validate | none |
| `Unavailable` | a forge page or the store could not answer; a merge commit Git cannot place; contention past the retry bound | none |
| `Unauthorized`, `Integrity`, `Missing`, `RecordFull` | as the store and the append protocol report them | none |

A miss is not an error: it is a `missing` cell in a completed boundary.
