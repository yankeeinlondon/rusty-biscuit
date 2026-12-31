# Storage

This page covers the storage layer: how to open the R2 bucket from Rust,
how a cell record is published to it safely while other writers publish
too, how requests are retried and counted, and which error a caller gets for
each kind of failure. Read it before you call `append_record`, write a new
`ObjectStore` implementation, or change a retry or size limit.

Some background terms:

- **R2** is Cloudflare's object storage. It speaks the S3 HTTP API, so the
  client talks to it with an S3 library (`object_store`).
- An **object** is a named blob of bytes in the bucket. Its name is its
  **key**, for example
  `rb/main/sniff/macos-latest/L1/tree-<tree>.json`.
  [input-identity.md](input-identity.md#object-keys) lists every key.
- An **ETag** is a version tag the store gives an object each time it is
  written. Sending it back with a write ("replace only if the tag is still
  this") is how two writers avoid overwriting each other.
- A **conditional write** is a `PUT` that the store performs only if a
  condition holds: `If-None-Match: *` (only if no object exists yet) or
  `If-Match: <etag>` (only if the object still has that ETag). If the
  condition fails, the store answers `412 Precondition Failed` and writes
  nothing.

The code is in `evidence_client::storage` (the `ObjectStore` trait),
`storage::r2` (the production store), and `storage::append` (the append
protocol).

## Opening the bucket

`R2Store` is the production `ObjectStore`. Build it from `R2Settings` (the
endpoint, bucket, and access keys `crate::config` loads) and use it inside a
Tokio runtime:

```rust,ignore
use evidence_client::storage::r2::{R2Settings, R2Store};

let store = R2Store::new(&settings)?;          // https only, production retries
let index = store.get(&key, 1 << 20).await?;   // Ok(None) when absent
let counts = store.requests();                 // requests sent so far, by class
```

What `R2Store` always does, so you never configure it:

| Setting | Value | Why |
| --- | --- | --- |
| Credentials | the explicit keys in `R2Settings` | never discovered from the environment or instance metadata |
| Region | `auto` | R2's signing region |
| URL style | path style, `https://<endpoint>/<bucket>/<key>` | R2 accounts use one endpoint for every bucket |
| Conditional puts | `If-None-Match: *` and `If-Match: <etag>` | the only concurrency control the bucket offers |
| TLS | rustls with its ring provider and the WebPKI root certificates | aws-lc, the S3 libraries' usual default, aborts on native Windows under parallel load |
| Delete | one `DELETE` per key | no bulk `POST ?delete` |

`R2Store::new` refuses an `http://` endpoint. `R2Store::with_options` takes
`R2Options` for tests: `allow_http` for a loopback fake, a `RetryPolicy`,
and the `sleep` function retries wait with.

To check that nothing in this package links aws-lc, run:

```sh
cargo tree -p evidence-client --target all -e features -i aws-lc-rs
```

It must report that `aws-lc-rs` matches no package.

## The four kinds of write

Every object the client writes falls into one of four kinds. Each kind has
one write rule, so a retry, a duplicate delivery, or a second writer always
ends in a known state.

| Kind | Key | Condition | When the condition fails |
| --- | --- | --- | --- |
| Blob (report, expected listing, completion record) | `blobs/sha256/<digest>` | `If-None-Match: *` | it already exists: stream it once, and succeed only if its SHA-256 and length are the blob's; otherwise `Integrity` |
| Record revision | `revisions/<scope>/<cell>/<inputs>/<attempt>.json` | `If-None-Match: *` | reconcile a retried create for this attempt by comparing its exact canonical bytes |
| Cell index, first write | `<scope>/<cell>/<inputs>.json` | `If-None-Match: *` | another writer created it first: reread it and merge |
| Cell index, replacement | the same key | `If-Match: <etag read>` | another writer replaced it: reread it and merge |

A revision never changes after it is written. Appending writes a new
revision and points the index at it, so a reader always sees either the old
revision or the new one. A version-2 index stores the revision key,
SHA-256 and size. Version-1 digest-key indexes remain readable.

### Main's pointer

Main's pointer, `main/<package>/<environment>/<gate>/latest.json`
(`main_pointer` version 2), is a fifth write, made after the index it names.
It records which revision is current for `main` at one cell, and the `main`
head that revision was certified for. Original producer heads stay inside
the record's groups; the pointer never claims a test ran at its head.

`storage::pointer::advance_pointer` writes it, and only ever moves it
forward. Moving forward needs Git ancestry, so it is not part of
`append_record`; promotion calls it for every cell it promoted.

| Stored pointer | New pointer | Result |
| --- | --- | --- |
| none | any | created with `If-None-Match: *` (`Created`) |
| byte-for-byte the new one | | nothing written (`Unchanged`) |
| same head, other revision | | replaced with `If-Match` (`Advanced`) |
| an ancestor of the new head | | replaced with `If-Match` (`Advanced`) |
| a descendant, an unrelated head, or one Git cannot place | | left as is (`Refused`) |

When the `If-Match` write fails because another writer replaced the pointer
first, the writer rereads it and decides again from the table. So when an
older post-merge run finishes after a newer one, its pointer is refused
instead of moving `main` back:

```rust,ignore
use evidence_client::storage::pointer::{advance_pointer, PointerOutcome};

// latest.json names M3; a late run for M2 (an ancestor of M3) tries to write.
let outcome = advance_pointer(&store, &keys, &git, &cell, &pointer_for_m2).await?;
assert_eq!(outcome, PointerOutcome::Refused);
```

The pointer is a hint for maintenance, not retention authority: it cannot
express a retained pass and several unresolved failures at different input
keys, so retention never reads it to decide what to keep.

## Appending a record

`append_record` publishes one `CellRecord` at one input key:

```rust,ignore
use evidence_client::storage::append::{append_record, AppendOutcome};

let receipt = append_record(&store, &keys, &scope, &inputs, &record, &bundle).await?;
match receipt.outcome {
    AppendOutcome::Created => {}        // first record for this cell and input key
    AppendOutcome::Merged => {}         // merged into the existing record
    AppendOutcome::AlreadyPresent => {} // nothing new: an identical retry
}
```

`bundle` implements `BlobSource`: it returns the retained bytes of every
blob the record cites, by SHA-256. A pending upload bundle is the usual
source. Every cited blob must be retained; one that is not is refused with
`InvalidInput`.

The steps, in order:

```mermaid
flowchart TD
    check[Header names this scope and input key?] -->|no| invalid[InvalidInput]
    check -->|yes| blobs[Write each cited blob create-only;<br/>an existing one must match its digest]
    blobs --> read[Read the index and the revision it names]
    read --> merge[Merge the record into that revision]
    merge -->|conflict| integrity[Integrity; index untouched]
    merge -->|over 256 KiB| large[RecordFull; index untouched]
    merge -->|unchanged| present[AlreadyPresent]
    merge -->|changed| revision[Write the merged revision create-only]
    revision --> index[Write the index: create, or replace by ETag]
    index -->|412| again{Fewer than 5 rounds?}
    again -->|yes| read
    again -->|no| contended[Unavailable]
    index -->|response lost| reread[Reread the index]
    reread -->|names a revision holding the record| done
    reread -->|otherwise| again
    index -->|written| done[Check every cited blob still exists;<br/>re-upload a missing one]
    present --> done
```

Rules worth knowing:

- **Merging never loses an observation.** An identical observation collapses
  into one; the same observation ID or collection with different bytes is a
  conflict (`Integrity`), never an overwrite.
- **Losing the race is normal.** When another writer replaces the index
  between your read and your write, the store answers 412; the append
  rereads the new index, merges your record into it, and tries again, up to
  `APPEND_ROUNDS` (5) rounds. Both appends survive.
- **A lost response is reconciled, not repeated blindly.** If the index
  write's response never arrives, the write may or may not have happened.
  The append rereads the index: if the revision it names already holds the
  record, the append succeeded. Otherwise the round is retried with a
  conditional write. An index that reads as absent is never a license to
  overwrite: the retry is still create-only.
- **A conditional attempt has one fresh revision key.** Its lowercase UUIDv4
  names the attempt. A retried create within that attempt reconciles the same
  key by comparing the stored bytes. If the index changes or one hour passes
  from the first create attempt, the writer rereads the index and uses a
  new key. A successful append replay can return a historical revision
  already named by the index without publishing it again.
- **A full record is an error.** A merge whose canonical form is over
  `RECORD_SIZE_LIMIT` (262,144 bytes) fails before any revision or index is
  written, with `RecordFull` (exit 7) and the reason `record-too-large`. It is
  not `Unavailable`, because retrying cannot succeed. Nothing is split or
  dropped; the cell stays unproved until retention compacts the record.
- **Blobs are checked again after the index.** A cleanup sweep may delete
  an unreferenced blob just as a writer cites it. After the index write,
  each cited blob is checked with `HEAD`, and a missing one is uploaded
  again from the `BlobSource`; its digest is listed in
  `AppendReceipt::restored`. If the bytes are no longer retained, the append
  returns `Missing`; the index stays published, and readers treat the
  missing bytes as unproved, so the cell runs again.
- **Blobs written before a failure stay.** They are content-addressed and
  harmless; blob collection removes those no record cites.

### Cell-record generations

A cell record is version 1 or version 2 (see
[contracts.md](contracts.md#cell-record-generations)). An append merges at the
higher of the two generations, so a version-1 record that loses the index race
to a version-2 record is merged into it and the other writer's attempt proofs
survive. The blobs an attempt proof cites are written and checked like any
other cited blob.

`append_record_within` appends as a writer that reads cell records only up to a
given generation, as an older client would. `append_record` uses the highest
generation this client reads.

```rust,ignore
use evidence_client::storage::append::append_record_within;

// A writer limited to version 1, as a client of that generation behaves.
let result = append_record_within(&store, &keys, &scope, &inputs, &record, &bundle, &clock, 1).await;
```

| What the writer meets | Result | Index |
|---|---|---|
| its own record is past its generation | `InvalidInput`, before any read or write | untouched |
| the indexed revision is past its generation | `IncompatibleVersion` (exit 6) | untouched |
| a later generation is indexed while it is between read and write (412, then a reread) | `IncompatibleVersion` | names the later record |

A limited writer therefore never replaces a record it cannot read.

## Run records

A post-merge or re-check CI attempt can fail before any cell writes
evidence, for example on a compile error. Its **run records** keep what CI
observed about that attempt after GitHub deletes the artifacts: the
admission (`admission.json`), the post-merge record
(`post-merge-record.json`), and the resolved plan the record cites.
Protected ingestion writes them (`hosted ingest --source-receipt-out`, see
[hosted.md](hosted.md#storing-the-attempts-run-records)); the code is
`run_records::storage`. Nothing else writes under `rb/runs/`, and retention
never deletes there ([retention.md](retention.md)).

### Layout

| Key | Written | Holds |
| --- | --- | --- |
| `rb/runs/<run>/<attempt>/admission.json` | second | the exact admission bytes the attempt read (an earlier attempt's when its admission job was retained) |
| `rb/runs/<run>/<attempt>/post-merge-record.json` | third | the attempt's own record, version 1 or 2 |
| `rb/plans/sha256/<sha256>` | fourth | the plan the record cites, stored even for a failed run (`storage::plans`) |
| `rb/runs/<run>/<attempt>/manifest.json` | fifth | `ci_run_record_manifest`: the run facts, each member's SHA-256, size, and version, and the plan digest or the record's `plan_unavailable_reason` |
| `rb/runs/by-head/<admitted head>/<run>/<attempt>/started.json` | first | `ci_run_record_start`: repository ID, admitted head, run, attempt, and the admission's SHA-256 |
| `rb/runs/by-head/<admitted head>/<run>/<attempt>/ref.json` | last | `ci_run_record_ref`: the same binding plus the manifest's SHA-256 |
| `rb/runs/<run>/<attempt>/audit/<sha256>.json` | by `hosted ingest`'s audit | the per-attempt ingestion audit, unchanged |
| `rb/runs/anchor-certifications/<environment>/<certification>/<plan>.json` | by certification | historical coverage certifications, kept after an anchor moves |

Run and attempt are positive decimals and heads are full object IDs; the
`by-head/` index lets a reader find every attempt of one admitted commit
with one listing. Two attempts that admitted the same commit have separate
entries, so they never overwrite each other.

### Write order

Every write is create-only (`If-None-Match: *`). On an existing key the
stored bytes are read and compared: identical bytes count as written,
different bytes are an `Integrity` failure and the member is reported
`invalid`.

```mermaid
flowchart TD
    A[Admission verified against GitHub and main] -->|no admission| N[not-admitted: nothing written]
    A -->|refused| R[refused: nothing written]
    A --> S[started.json]
    S --> M1[admission.json]
    M1 --> M2[post-merge-record.json]
    M2 --> P[plan, when the record cites one]
    P --> F{every member stored, or the plan absent by the record's reason?}
    F -->|no| I[incomplete: the start marker shows the gap]
    F -->|yes| MF[manifest.json]
    MF --> REF[ref.json]
```

- The start marker is written after the admission verifies and before any
  member, so an ingestion interrupted after that point is visible under its
  admitted commit.
- A member the source does not have, or that does not validate, leaves the
  set unfinished: the valid members and the start marker stay, and no
  manifest or reference is written. A record that names another run,
  attempt, repository, mode, or head is `invalid`, never stored.
- A record of a run that failed before planning has no plan; its
  `plan_unavailable_reason` goes into the manifest and the set is complete.
  A record that cites a plan whose bytes are not available stays
  incomplete.
- Replaying the same attempt rewrites nothing, fills each missing member
  (from the bucket's own copy of the record or plan when GitHub's artifact
  has expired), and writes the reference once the set is finished.

### Reading a stored attempt

`run_records::storage::list_head(store, keys, head)` lists one admitted
commit's index completely (every page, failing closed on a listing that
cannot be completed) and returns each `(run, attempt)` with whether its
start marker and reference are present.
`read_attempt(store, keys, head, run, attempt)` returns:

| Result | When |
| --- | --- |
| `Finished` | the reference verifies end to end: its binding matches the key, the manifest's SHA-256 is the reference's, each member's size and SHA-256 are the manifest's, the record agrees with the admission and attempt, and a cited plan is stored with its digest |
| `Unfinished` | only the start marker exists; the admission and record are returned when they verify against it, with a reason for each that does not |
| `Invalid` | an entry exists but something does not verify; nothing of it may be used |
| `Absent` | neither entry exists |

### Size and request costs

Each object is read with its document's own limit: the start marker and
reference 4 KiB, the manifest 16 KiB, the admission and record 1 MiB, the
plan 8 MiB. Typical sizes are well under 1 KiB for the index entries and
manifest and a few KiB to tens of KiB for the record, so one attempt adds
the record's size plus about 2 KiB, and the plan's size unless the same
plan bytes are already stored (plans are stored by content, so one copy
serves every citation).

| Operation | Requests |
| --- | --- |
| First ingestion of a complete attempt | 6 create-only `PUT`s |
| A replay over a stored set | 6 `PUT`s answered `412`, each followed by one `GET` to compare |
| A replay whose record or plan artifact expired | one `GET` per such member instead of its `PUT` |
| `read_attempt`, finished | 5 `GET`s (4 without a plan) |
| `read_attempt`, start marker only | 4 `GET`s (reference, start marker, admission, record) |
| `list_head` | one `LIST` per 1,000 entries |

`operator inventory` counts these objects in the `run_records`,
`run_index`, `run_audits`, and `anchor_certifications` classes, with their
exact listed bytes ([operations.md](operations.md#inventory-the-bucket)).

## Shared selections

A **selection** is the pristine resolved plan a planner calculated for one
planning context, before per-cell reuse and local bans. Publishing it lets
another planner with the same context reuse it instead of calculating
again. This section covers where a published selection is stored, the
order the protected writer stores it in, and what a reader collects.

Three keys hold one publication (the documents are defined in
`plan_contract::transport`):

| Key | What it holds | Written |
| --- | --- | --- |
| `rb/plans/sha256/<selection-sha256>` | the selection's canonical bytes, at most 8 MiB | first, create-only (`put_plan`) |
| `rb/plans/context/sha256/<context-sha256>.json` | the lookup record (`plan_context`): the claim and the verified producer | second, create-only |
| `rb/plans/conflicts/sha256/<context-sha256>.json` | the conflict marker (`plan_conflict`), only after a disagreement | create-only, never replaced |

### The list of a commit

The **list** of a pushed commit is the resolved plan computed for it once, by
the machine that pushed it. Every other machine and CI run finds it by commit
alone:

| Key | What it holds | Written |
| --- | --- | --- |
| `rb/plans/sha256/<sha256>` | the list | first, create-only |
| `rb/plans/commits/<commit>.json` | `commit_plan`: the commit, the list's digest, and when it was stored | second, create-only |

```sh
evidence-client plan publish plan.json
evidence-client plan fetch --commit 2b2b…2b2b --out plan.json
```

`plan_publication::publish_commit_plan` accepts only a valid plan in canonical
text that credits no earlier result: what is proven changes while the list
does not. Storing the same list again changes nothing. A different list for
the same commit is an error naming both digests, and the stored one stays.
`storage::plans::get_commit_plan` returns the list, `None` when the commit has
none, and an error (never `None`) when the record's list is absent.

`just store-list` computes and stores a list by hand for a commit that was
pushed without one. CI reads the lists of what landed, together with one
`rb/complete/<environment>.json` per system (`complete_through`: a commit of
`main` with nothing open at or before it), to work out
[what `main` still owes](open-work.md).

### Publishing: `plan_publication::publish_selection`

Only a protected job holding the writer credential publishes, after the
CLI has checked that the live authority is `r2` (the same
`require_live_r2` fence as every other protected write). The selection's
producer is never taken from the producer's own claim: inbox ingestion
derives it from the verified inbox ref, and hosted ingestion from the
GitHub run (see [inbox.md](inbox.md#selection-only-submissions) and
[hosted.md](hosted.md#a-trusted-runs-pristine-selection)).

```rust,ignore
use evidence_client::plan_publication::{publish_selection, PublishOutcome};

let outcome = publish_selection(&store, &keys, &claim, &selection, producer, now_secs).await?;
match outcome {
    PublishOutcome::Published | PublishOutcome::AlreadyPublished => {}  // the lookup names this selection
    PublishOutcome::Conflicted(marker) => eprintln!("context {} disagrees", marker.context_sha256),
}
```

The writer first checks the claim against the bytes: they must have the
claim's digest and length, be the canonical text of a readable resolved
plan of the claimed generation, validate on the claim's policy date, and
plan the claim's head. Then:

```mermaid
flowchart TD
    C[Check claim against bytes] -->|invalid| X[InvalidInput, nothing written]
    C --> B[Store bytes at plans/sha256]
    B --> L[Create lookup at plans/context if absent]
    L --> R[Read the lookup back]
    R -->|absent| U[Unavailable: not durable]
    R -->|names this selection| S[Published or AlreadyPublished]
    R -->|names another selection| M[Create the conflict marker if absent, read it back]
    M --> K[Conflicted]
    S --> V[Reread the selection bytes]
    K --> V
    V -->|present and exact| OK[Success]
    V -->|missing or changed| E[Error: not durable]
```

| Stored lookup after the create | Result |
| --- | --- |
| this record (just written, or a lost response that committed) | `Published` |
| the same selection from another producer | `AlreadyPublished`; the stored record is kept |
| another selection | `Conflicted`; the stored record is kept and the marker names both selections and producers |
| none (the write was refused or lost without committing) | `Unavailable` error |

A response that may have committed (an `Unavailable` write) is always read
back, so a retry after any interruption reaches the same result. An
interruption before the lookup write leaves only unreferenced selection
bytes, which retention classifies. An existing marker is never replaced, so
a third disagreeing selection is reported against the first marker. Any
error means the publication is not durable: the caller must not
acknowledge the inbox submission that carried it.

### Collecting candidates: `plan_publication::collect_candidates`

Readers and the writer use the same inbox verification. A reader passes the
verified batch of inbox discovery, and `collect_candidates` returns a
`LookupSnapshot` for the planner's admission step:

```rust,ignore
use evidence_client::plan_publication::collect_candidates;

// `store` is None without a read credential: only open submissions count.
let snapshot = collect_candidates(Some(&store), &keys, &context_sha256, &round.verified).await;
assert!(snapshot.unavailable.is_empty(), "a source could not be read; calculate instead");
```

| Source | Contributes |
| --- | --- |
| The lookup record | one `Published` candidate, with the selection bytes read raw (not verified, so a corrupt object reaches admission as bytes that do not match the claim); `selection: None` when the object is absent; empty bytes when it is over 8 MiB |
| The conflict marker | `conflict` |
| An open submission | one `OpenSubmission` candidate when its provenance names its exact ref and commit in this repository and its claim's context digest matches |

Every store error, including an authorization error or a stored record
that does not validate, becomes an `unavailable` line rather than an empty
result. A submission that was not attributed to a repository administrator,
or did not validate, never reaches the verified batch, so it can neither be
a candidate nor create a conflict.

## Reading with limits

`ObjectStore::get(key, limit)` returns a streamed `ObjectBody`. Read it
with `ObjectBody::bytes()`, or hash it as it streams with
`ObjectBody::sha256()`. Both stop with `Malformed` as soon as more than
`limit` bytes have arrived, whatever length the response declared.

| Object | Limit |
| --- | --- |
| Cell index, pointer, other control documents | `CONTROL_DOCUMENT_LIMIT`, 1 MiB |
| Record revision | `RECORD_SIZE_LIMIT`, 256 KiB |
| Migration journal | `MIGRATION_JOURNAL_LIMIT`, 8 MiB |
| Blob | `MEMBER_LIMIT`, 64 MiB |

## Retries and timeouts

`R2Store` retries each HTTP request itself (the S3 library's own retries
are off). The policy is `RetryPolicy::default()`:

| Setting | Value |
| --- | --- |
| Sends per request | at most 5, the first included |
| Retried on | connection errors, timeouts, HTTP 429, and HTTP 5xx |
| Never retried | 4xx other than 429, including 401, 403, 404, and 412 |
| Backoff | doubles from 0.5 s per retry, capped at 30 s; the wait is half the bound plus a random part of the other half |
| `Retry-After` | honored in seconds, up to 60 s; an HTTP-date falls back to the backoff |
| Timeouts | 60 s to connect, and 60 s between two reads of a response |

Writes are retried too. That is safe because every write is conditional: a
resent create that already committed answers 412, and the append protocol
reconciles it as above. When the attempts run out the request fails with
`Unavailable`.

The wait between retries is the injected `R2Options::sleep`, so a test
records the delays instead of waiting them out.

## Errors

Each failure keeps its own `EvidenceError` variant, because callers act on
them differently:

| What happened | `ObjectStore` result |
| --- | --- |
| The object does not exist (404) | `get`/`head`: `Ok(None)`; `delete`: `Ok(())` |
| A write's condition failed (412, or 404 on an `If-Match`) | `Ok(PutOutcome::ConditionFailed)` |
| The credentials were refused (401, 403), on any request including a listing | `Unauthorized` |
| A body passed the read limit | `Malformed` |
| Retries exhausted, a timeout, or a transport error | `Unavailable` |
| A listing page that is not S3 XML, does not say whether it is truncated, or says it is truncated without a continuation token | `Unavailable`, never an empty or short listing that looks complete |
| A response without an ETag | `Unavailable` |

`append_record` adds: `Malformed` for a stored index or revision that does
not validate (or an index naming an absent revision), `IncompatibleVersion`
for a stored document of another generation, `Integrity` for a conflict or
different bytes under an immutable key, `RecordFull` for a merge past the
revision bound, and `InvalidInput` for a record that does not belong at the
requested key.

## ETags are opaque

An ETag is kept exactly as the store returned it, quotes included
(`"9b2c…-2"`, or a weak `W/"…"`), and sent back byte for byte in
`If-Match`. It is never parsed, unquoted, or compared with a content
digest. The S3 library passes the header through unchanged in both
directions; the one thing it cannot carry is an ETag with bytes outside
visible ASCII, which fails as `Unavailable` instead of being altered.

## Request accounting

`R2Store::requests()` returns a `RequestCounts` snapshot with two sets of
`ClassCounts` (`get`, `head`, `put`, `list`, `delete`, `other`):

- `calls`: logical requests, one per `ObjectStore` call;
- `attempts`: every send, retries included.

An `evaluate` lists each scope twice, before and after it reads
([qualification.md](qualification.md#how-evaluation-finds-evidence)); the
transport suite asserts the count against the real adapter. Every listing,
here and in maintenance, migration, and cleanup sweeps, must consume every
page (`ListPage::continuation`) and fail closed on a partial listing
([retention.md](retention.md)). These counts are one run's
diagnostics; `operator inventory` reports its own listing counts this way.
Monthly usage against Cloudflare's free allowances is read from the
account's metrics instead ([operations.md](operations.md#check-usage)).

### Metering a read-only command

`storage::meter::ReadMeter` wraps any store for a command that only reads
and must say what that cost. It forwards `get`, `head`, and `list_page`,
counts each, and adds the declared size of every body a `get` returns;
`ReadMeter::counts()` returns them as `ReadCounts` (`gets`, `heads`,
`list_pages`, `bytes`). Every `put_create`, `put_match`, and `delete` is
refused with `InvalidInput` before the wrapped store sees it, so a command
run through the meter cannot change the bucket.

```rust
let meter = Arc::new(ReadMeter::new(Arc::new(R2Store::new(&settings)?)));
// pass `meter.clone()` as `Services::store`, evaluate, then:
let ReadCounts { gets, heads, list_pages, bytes } = meter.counts();
```

`failure-report preview` and `evaluate` read through it and print the
counts as `reads` ([cli.md](cli.md#failure-report-preview)). A
failure report lists more than an `evaluate` does: discovery lists the
admitted-commit index of each commit it walks ([run records](#run-records)).

## Testing against storage

The `l1` suite has two fakes under `lib/tests/l1/common/`:

- `memory::MemoryStore` keeps R2's conditional-write semantics in memory.
  A hook runs before a matching call, may change objects (another writer
  winning a race, a sweep deleting a blob), and may fail the call or perform
  it and lose its response. `append_protocol.rs` scripts every race this way.
- `s3_fake::S3Fake` is a loopback HTTP server that records every request
  and answers from a script. `transport.rs` uses it to assert what the real
  adapter sends: the conditional headers, path-style URLs, the signing
  region, retries, listing guards, and counts.

### The live check

Two tests run against the real bucket.
`real_direct_writes::a_real_push_and_its_list_are_stored_and_read_back_by_commit_within_five_seconds`
stores a real macOS push and a list of realistic size directly, then reads
both back by commit. It writes under a top-level `acceptance-<run-id>/` of its
own, outside `rb/`, and deletes all of it.
`real_conditional_writes::r2_refuses_a_second_create_and_a_stale_etag_and_replaces_at_the_exact_one`
proves that R2 honors the semantics the fakes model, through the real
`R2Store`:

- a second create-only write to a key is refused;
- a write naming the object's exact quoted ETag replaces it;
- a write naming the previous (stale) ETag is refused.

Run them with `just test-real` from `evidence-client/`. They need the writer
key (`EVIDENCE_R2_*`, or the host's `writer.env`). The second test writes
one key under `rb/acceptance/<run-id>/`, where `<run-id>` is `GITHUB_RUN_ID`
or a timestamp and process ID, and it deletes that key even when a check
fails. Without the writer key both print why and skip; set
`EVIDENCE_CLIENT_REAL_R2_REQUIRED=1` on a host that must have one, and the
skip becomes a failure. `just test` never runs it.
