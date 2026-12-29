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
let request = VerificationRequest::from_plan_bytes(context, Scope::Main, head, &plan_bytes, "plan.json", cells)?;
let result = client.evaluate(&request).await?;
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

Each is an async method on `&EvidenceClient`.

| Operation | Purpose | Status |
| --- | --- | --- |
| `evaluate` | one decision per requested cell ([qualification.md](qualification.md)) | built |
| `append` | publish a retained bundle: blobs, revision, index ([storage.md](storage.md), [recording.md](recording.md)); the `latest.json` pointer is **planned** | built |
| `promote` | carry merged pull-request evidence onto `main` ([promotion.md](promotion.md)) | built |
| `certify_retention` | prove what may be deleted before deleting it, then compact, seal, and delete ([retention.md](retention.md)) | built |
| `release_ready` | read-only release readiness over all four environments ([release.md](release.md)) | built |
| `authorize_release` | pin the evidence a publication rests on ([release.md](release.md)) | built |
| `evaluate_failure_report` | read-only Windows and WSL2 failure reports of one `main` commit: findings, statuses, and verdicts ([failure-reports.md](failure-reports.md); operating the reporter: [os-failure-reports.md](../../docs/cicd/os-failure-reports.md)) | built |

## How evaluation decides a cell

`evaluate` lists each scope's cell indexes once and matches them against the
keys the request needs: each cell's index under each input key (the head's
exact tree, and its gate-input identity when the plan declares a closure).
For the ones that exist it reads the record revision the index names, then
the blobs a pass rests on, a bounded number at a time. A pull-request reader reads `main/`, its own `prs/{number}/`, and
its branch's prefix, and collects everything before deciding, so its own
failures are never hidden by a pass on main.

The candidates are decided by the same rules the Git-note era used: a newer
observation supersedes an older one only through Git ancestry or a retry
link in the same collection, and a surviving failure or an unordered
pass/failure pair refuses the cell. A pass that carries an attempt proof
must also show it ran the way the plan requires: a clean, isolated checkout,
the environment's OS, architecture, and build settings, and a native run or
a verified archive as the environment admits. The plan's policy then
applies: before version 15 a check that compiles unchanged dependents always runs; in a
reporting plan (version 11, 13, or 15) a lint or check is skipped through its own proven
command run, and any other check also through its package's native L1; in a
plan of version 10 or 12 lint and a cell running an ordinary companion suite
always run, and a check is skipped only through its passing L1; version 14 is
the same except that a recorded lint can satisfy its lint cells. Finally the scopes are listed
again, and the evaluation reruns if evidence changed while it was read.

```mermaid
flowchart TD
    request[VerificationRequest] --> lookups[List indexes; read matching records and blobs]
    lookups --> resolve[Resolver: qualify, supersede, conflict]
    resolve --> policy[Plan policy: reusable, check through L1, narrowed]
    policy --> legacy{Environment still without a pass?}
    legacy -->|yes| probe[Probe the legacy exact-tree receipt]
    probe --> resolve
    legacy -->|no| fresh{Versions unchanged?}
    fresh -->|yes| decisions[One decision per cell]
    fresh -->|no, under 3 rounds| lookups
    fresh -->|no, 3 rounds| unavailable[Unavailable]
```

[qualification.md](qualification.md) covers each step, the validated plan
fields, and every reason code.

## Decisions and exit codes

A `CellDecision` has one of four states. Only `Accepted` lets a cell be
skipped; the other three schedule it.

| State | Meaning |
| --- | --- |
| `Accepted` | qualifying passing evidence exists |
| `Missing` | no qualifying evidence |
| `Rejected` | evidence exists and was refused, for example because a newer failure supersedes the pass |
| `Unavailable` | evidence could not be read in full. A reader with an inbox (the hook and `verify`) gets this per cell, with the failures it did read kept; a reader without one gets an error (exit 7) instead |

| Exit | Meaning |
| --- | --- |
| 0 | the evaluation completed, including one where every cell misses |
| 2 | invalid input; nothing ran or was published |
| 6 | a document or protocol generation this client does not read |
| 7 | storage or a required service could not answer |

Commands whose callers already depend on other codes, such as
`publish-receipt`'s 3 and 4, keep them; each such command documents its own mapping.

## Document generations

`evidence_client::contracts` lists every document generation the client
accepts. The existing ones (collection 3, receipt 2 with legacy receipt 1,
scope receipt 1 (retired: advertised as history, read by no command), certification 2 with 1 still read, expected listing 2, completion 1, resolved
plan 10 through 15 with historical 7, 8, and 9 still read, results 5) are owned by `scripts/ci/schema.py`
and `scripts/ci-rollup.rs`, and the `l1` suite fails if the tables disagree.
The documents introduced for R2 storage started at version 1; the
attempt-proof generations moved the cell record, the inbox submission, and
the hosted observation envelope to version 2 and added `attempt_proof` 1.
Which generations a caller writes is the
[activation decision](cutover.md#activate-the-attempt-proof-generations).

`evidence-client compatibility` prints the same table as JSON.

## Modules

| Module | Owns | Status |
| --- | --- | --- |
| `contracts` | document generations; original-generation validators, the receipt adapter, and proof checks; the versioned R2 documents (cell records, command observations, attachments, cell indexes, main pointers, attachment manifests); the other R2 documents (**planned**) ([contracts.md](contracts.md)) | partial |
| `canonical` | the strict JSON loader, canonical JSON bytes, and SHA-256 identities ([contracts.md](contracts.md#loading-json)) | built |
| `git_inputs` | committed-input identity and its refinement, the shared gate-input policy, the `GitObjects` trait and its gix backend ([input-identity.md](input-identity.md)) | built |
| `git_inputs::routes`, `git_inputs::just` | which Cargo targets compile a file at a commit, and which Just recipes, settings, and variables a gate runs ([input-routes.md](input-routes.md)); the CI planner's use of routes for selection is **planned** | built |
| `keys` | repository binding, scopes, cell keys; segment encoding, filter and branch digests, input descriptors, and every object key ([input-identity.md](input-identity.md#object-keys)) | built |
| `qualification` | requests and the plan fields they validate, the resolver, execution qualification of attempt proofs, the plan's reuse policy, `evaluate`'s lookups over the bucket and the inbox, lint/check command readiness, and the `ci-evidence-advisory` document ([qualification.md](qualification.md)) | built |
| `plan_contract` | the resolved-plan wire contract shared with the CI planner, and plan transport: the planning context, selection claims, lookup records, conflict markers, and the planner compatibility report ([plan-transport.md](plan-transport.md)) | built |
| `open_work` | what `main` still owes, derived from the lists that landed ([open-work.md](open-work.md)) | built |
| `plan_publication` | collecting shared-selection candidates from the bucket and the open inbox, and the protected publication of a selection with conflict marking ([storage.md](storage.md#shared-selections)) | built |
| `storage` | the `ObjectStore` trait, the R2 transport (`R2Store`), the append protocol, and `meter::ReadMeter`, a write-refusing store that counts reads ([storage.md](storage.md)) | built |
| `recording`, `pending` | turning a finished run, a staged hook run, or lint/check command results into a bundle retained on local disk before upload, capture sessions and their attempt proofs (`capture begin`/`finish`), the execution facts a run observed (`recording::observe`, `capture observe`), and replay ([recording.md](recording.md)); producer JSONL is **planned** | built |
| `hosted` | hosted-cell envelopes (`hosted emit`, versions 1 and 2), lint/check attempt proofs (`hosted command-proof`), and the protected import of a pull-request or `main` run's artifacts, validated against GitHub ([hosted.md](hosted.md)) | built |
| `config` | the protected host configuration file and the `EVIDENCE_R2_*` variables ([recording.md](recording.md)) | built |
| `promotion` | promotion and its completed boundaries; the `Forge` trait ([promotion.md](promotion.md)) | built |
| `retention` | classification, compaction, grace copies, two-sweep collection of unreferenced revisions and blobs, and retention certificates ([retention.md](retention.md)) | built |
| `anchors` | coverage-anchor certification ([anchors.md](anchors.md)) | built |
| `release` | readiness, publication authorization, publication results, the release App's immutable draft provenance, and the read-only release comparison ([release.md](release.md)) | built |
| `actions_api` | the injected GitHub REST reads of anchor certification ([anchors.md](anchors.md)) | built |
| `inspection` | read-only views for `just ci-evidence` ([inspection.md](inspection.md)) | built |
| `failure_reports` | discovery of a `main` head's run attempts and plans, reconciliation of verified evidence into findings, the strict JUnit and slow-threshold readers, and inert rendering of the report files, the proposal and delivery state documents, and delivery to a draft pull request and comment per environment through `github::GitHubReportForge` ([failure-reports.md](failure-reports.md#delivery)) | built |
| `migration` | the evidence authority every caller reads, the resumable import of Git-note evidence with its journal, and the export back to notes ([cutover.md](cutover.md)) | built |
| `activation` | the one decision, from canonical main's authority and pin and this build's own generations, that selects the plan generation, proof writes, and evidence credit every caller uses (`evidence-client activation`, [cutover.md](cutover.md#activate-the-attempt-proof-generations)) | built |
| `operator` | reading the evidence authority (`evidence-client operator cutover`, [cli.md](cli.md)); bucket, lifecycle, and token provisioning, account usage, the capacity inventory, and the operations journal ([operations.md](operations.md)); [exact retirement](retirement.md) and protected cutover | partial |
