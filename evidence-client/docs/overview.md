# evidence-client overview

This page explains what the library is for, how a caller uses it, and which
parts exist today. Anything marked **planned** is decided but not built yet.

## What it does

CI plans work as *cells*: one `{package, environment, gate}` each, for
example `{sniff, macos-latest, L1}`. Before running a cell, a caller asks
whether qualifying passing evidence for it already exists; after running
one, it records what happened. The library answers both questions against a
private R2 bucket (S3-compatible object storage), so every host, test rig,
and hosted job sees the same evidence.

```mermaid
flowchart LR
    plan[Resolved plan] --> evaluate
    evaluate{{evaluate}} -->|Accepted| skip[Skip the cell]
    evaluate -->|Missing / Rejected / Unavailable| run[Run the cell]
    run --> bundle[Pending bundle on local disk]
    bundle --> append{{append}}
    append --> bucket[(R2 bucket)]
    bucket --> evaluate
```

## Using the library

Build an `EvidenceClient` from the repository binding and the services it
reaches outside the process, then call an operation with an explicit
request. Nothing is read from the current directory.

```rust,ignore
let client = EvidenceClient::new(RepositoryContext::rusty_biscuit(), services);
let result = client.evaluate(&VerificationRequest { context, scope: Scope::Main, head, cells }).await?;
for decision in result.accepted() { /* skip decision.cell */ }
```

`Services` holds five injected traits. Production supplies real
implementations; tests supply in-process fakes, so every boundary is tested
without a network:

| Trait | Boundary |
| --- | --- |
| `ObjectStore` | the bucket: `get`, `put_create`, `put_match`, `head`, `list_page`, `delete`; entity tags are opaque strings compared byte for byte |
| `GitObjects` | committed trees, blobs, and ancestry; an absent object leaves an equivalence unproved instead of failing |
| `Forge` | pull-request facts read from GitHub, never from a payload's claims |
| `Clock` | time, so grace periods are tested by advancing a clock |
| `LocalBytes` | report and proof bytes on the local host, by native path |

## Operations

Each is an async method on `&EvidenceClient`. Until it lands, it returns
`EvidenceError::Unimplemented`, which the CLI maps to exit 7 (unavailable),
so an unbuilt operation never reads as "evaluated, nothing found".

| Operation | Purpose | Status |
| --- | --- | --- |
| `evaluate` | one decision per requested cell | **planned** |
| `append` | publish a retained bundle: blobs, revision, index, pointer | **planned** |
| `promote` | carry merged pull-request evidence onto `main` | **planned** |
| `certify_retention` | prove what may be deleted before deleting it | **planned** |
| `release_ready` | read-only release readiness over all four environments | **planned** |
| `authorize_release` | pin the evidence a publication rests on | **planned** |

## Decisions and exit codes

A `CellDecision` has one of four states. Only `Accepted` lets a cell be
skipped; the other three schedule it.

| State | Meaning |
| --- | --- |
| `Accepted` | qualifying passing evidence exists |
| `Missing` | no qualifying evidence |
| `Rejected` | evidence exists and was refused, for example because a newer failure supersedes the pass |
| `Unavailable` | evidence could not be read |

| Exit | Meaning |
| --- | --- |
| 0 | the evaluation completed, including one where every cell misses |
| 2 | invalid input; nothing ran or was published |
| 6 | a document or protocol generation this client does not read |
| 7 | storage or a required service could not answer |

Commands whose callers already depend on other codes, such as a scope miss
(3), keep them; each such command documents its own mapping.

## Document generations

`evidence_client::contracts` lists every document generation the client
accepts. The existing ones (collection 3, receipt 2 with legacy receipt 1,
scope receipt 1, certification 1, expected listing 2, completion 1, resolved
plan 7, results 5) are owned by `scripts/ci/schema.py` and
`scripts/ci-rollup.rs`, and the `l1` suite fails if the tables disagree. The
documents introduced for R2 storage all start at version 1.

`evidence-client compatibility` prints the same table as JSON.

## Modules

| Module | Owns | Status |
| --- | --- | --- |
| `contracts` | document generations; original-generation validators, the receipt adapter, and proof checks; the versioned R2 documents (cell records, command observations, attachments, cell indexes, main pointers, attachment manifests); the other R2 documents (**planned**) ([contracts.md](contracts.md)) | partial |
| `canonical` | the strict JSON loader, canonical JSON bytes, and SHA-256 identities ([contracts.md](contracts.md#loading-json)) | built |
| `git_inputs` | committed-input identity, the shared gate-input policy, the `GitObjects` trait and its gix backend ([input-identity.md](input-identity.md)) | built |
| `keys` | repository binding, scopes, cell keys; segment encoding, filter digests, input descriptors, and every object key ([input-identity.md](input-identity.md#object-keys)); the branch digest is **planned** | partial |
| `qualification` | decisions and projections; the resolver (**planned**) | types only |
| `storage` | the `ObjectStore` trait; the R2 transport (**planned**) | trait only |
| `recording`, `pending` | bundles retained before upload, and replay | **planned** |
| `promotion` | promotion boundaries; the `Forge` trait | trait only |
| `retention` | retention certificates and sweeps | **planned** |
| `anchors` | coverage-anchor certification | **planned** |
| `release` | readiness and publication authorization | **planned** |
| `scope` | scope receipts, which stay in Git notes | **planned** |
| `reuse` | whole-run validation artifacts and the bounded reuse wait | **planned** |
| `inspection` | read-only views for `just ci-evidence` | **planned** |
| `migration` | import of Git-note evidence and the cutover journal | **planned** |
| `operator` | bucket setup, lifecycle, metrics, cutover, retirement | **planned** |
