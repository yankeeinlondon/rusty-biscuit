# Public evidence inbox

A developer or test rig can submit bounded proof through Git before pushing the
tested branch. GitHub attributes each inbox branch to a repository administrator.
Planning can use eligible evidence while its inbox branch is open. Protected
ingestion copies verified evidence to the private bucket so it remains available
after acknowledgment.

## How a reader verifies a submission

The reader checks the numeric repository ID and reads the full
`refs/heads/evidence/inbox/<submission-id>` ref. GitHub must report active
creation, update, and deletion restrictions on that branch. The reader follows
GitHub's ref-filtered activity pages newest first. The current branch lifetime
begins at the creation event for the listed commit. An older lifetime ends at
its deletion event. A later update or conflicting creation prevents attribution.

The creation event supplies the actor's stable numeric ID. The reader asks
GitHub for that login's current repository permission and requires the response
to identify the same person with the base `admin` permission. It checks the
same commit and creation event again after validating the payload. A deleted
and recreated branch starts a new lifetime even when it points to the previous
commit.

| Result | What to expect |
| --- | --- |
| Verified | The reader may qualify the proof in an eligible source context. |
| Pending | The tested branch or an eligible merged pull request may still land. |
| Refused | GitHub confirmed the submitter is ineligible, or the immutable payload failed validation. |
| Unavailable | The reader could not establish GitHub facts, sufficient capability, or a stable ref. |

A same-repository Actions job uses its workflow `GITHUB_TOKEN`. A local
reader tries `GH_TOKEN`, then `GITHUB_TOKEN`, then the local `gh` login for
`github.com`. Git credentials used to push the branch serve the Git transport.
The runtime reader needs GitHub repository metadata, contents, and collaborator
permission reads. The repository administrator verifies the full rulesets,
including bypass actors, separately during setup.

## Which scope a submission lands in

A verified submission is evidence for the commit it tested. Where that commit
is in this repository decides the storage scope, the same way for every
producer: a pre-push hook, a `just cross-check` rig leg, or any other host.
The producer label and the spelling of the submission's source ref decide
nothing.

1. **`main/`** when the canonical `main` branch reaches the tested commit.
   A submission from `refs/heads/feature` whose commit `main` already holds
   (for example, `main` was fast-forwarded to it, or a merge commit has it as
   a parent) is main evidence. No merged pull request is needed.
2. **The source branch's scope** when `main` does not reach the commit but
   the source branch's tip does: an unmerged pull-request or branch head.
3. **The source branch's scope** also when the branch has moved on or been
   deleted, if a merged same-repository pull request from that branch
   carried the tested commit. A squash or rebase merge leaves that commit
   off `main`, so it is not stored on `main` directly. Promotion copies it
   there later, after checking the merge and that the inputs still match.
4. **Pending** otherwise: the source has not landed anywhere yet, for
   example a branch that has not been pushed.

A submission whose source ref is `refs/heads/main` lands only by rule 1.
When the ancestry that decides between `main/` and the branch cannot be read,
ingestion stops with `Unavailable` and leaves the ref open rather than
guessing the narrower scope, because `main` readers never read a branch's
evidence.

An open submission is used by readers on the same terms:

| Reader | Takes an open submission when |
| --- | --- |
| A branch or pull-request reader of the submission's own branch | it has landed in any scope (rules 1 to 3) |
| A `main` reader | `main` reaches the tested commit (rule 1), or a merged same-repository pull request from the source branch, whose merge commit the read head reaches, carried it |
| Any other reader | never |

```mermaid
flowchart TD
    S[Verified submission] --> M{Does main reach the tested commit?}
    M -->|yes| Main[Stored under main/]
    M -->|unreadable| U[Unavailable: ref stays open]
    M -->|no| B{Does the source branch tip reach it?}
    B -->|yes| Branch[Stored under the branch scope]
    B -->|no| P{Merged same-repository PR carried it?}
    P -->|yes| Branch
    P -->|no| Pending[Pending]
    Branch -.->|after merge, merge and input checks| Promoted[Promotion copies it to main/]
```

Each planning request can inspect 100 candidate ref visits and read up to
512 MiB of proof across three discovery rounds. A ref that moved or disappeared
may be rediscovered within that same budget. Work whose proof remains unavailable
stays scheduled unless another eligible source proves it.

## Durable attribution

After ingestion has durably recorded and checked each verified cell, it writes
an immutable `inbox_ingestion` receipt under
`rb/inbox/ingested/<submission-id>/<creation-activity-id>.json`. The receipt
records the exact ref and commit, the repository and actor IDs, the creation
timestamp, the active rule types and ruleset IDs, and the cells with their input
descriptors. A selection-only submission's receipt has no cells and records
the published selection instead (see
[Selection-only submissions](#selection-only-submissions)). Ingestion rereads the receipt before reporting success. Repeating
the same write verifies its existing bytes.

The protected ingester verifies the current indexes and proof bytes before
issuing this receipt. Before deleting a ref, it rereads the receipt, checks
the current authority, and confirms that the creation lifetime and commit
still match. Git then applies an exact-commit lease. The deletion credential
is scoped to the protected acknowledgment job.

```mermaid
flowchart TD
    Candidate[Verified inbox lifetime] --> Landed{Source landed?}
    Landed -->|yes| Durable[Read back every durable cell and proof]
    Durable --> Receipt[Write immutable ingestion receipt]
    Landed -->|pending or unavailable| Keep[Keep the source queued]
    Landed -->|terminal after 14 days on manual recovery| Refusal[Write immutable refusal receipt]
    Receipt --> Lease[Recheck authority and lifetime, then delete by exact lease]
    Refusal --> Lease
```

A permanently invalid submission can be refused after 14 days during a
protected manual recovery. The refusal records the exact ref, commit,
creation activity, time, and reason. A submitter with a bucket reader can
retry a saved submission after a verified refusal and confirmed absence.
A verified ingestion receipt makes a retry return the prior result.


## What a submission contains

An inbox ref is named `refs/heads/evidence/inbox/{sha256}`. Its suffix is
the SHA-256 of the canonical `manifest.json`. The manifest records the tested
branch, head, tree, producing environment, cell inputs, and exact hashes and
sizes of members. The synthetic commit has the tested head as its sole parent,
so a source commit can arrive with the inbox submission before the ordinary
source branch lands.

```text
manifest.json
collections/{sha256}
blobs/sha256/{sha256}
```

Original version-3 collections and typed command observations keep their
recorded IDs and bytes. Test observations cite report and proof objects by
digest. Hook observations have no proof field in version 3, so their manifest
cell cites the selected listing (`expected_listing`) and, in a version-1
submission of a maintenance-bearing cell, the case listing (`case_listing`;
see [Maintenance case files](#maintenance-case-files)). The validator checks membership, file modes,
and size bounds before reading payload bodies. It rejects unreferenced
members and verifies every cited blob against the original report or proof.

The producer projects JUnit to selected suite and case names, outcomes, and
counts before recording the report digest. The projection discards captured
output, failure messages, properties, and host-specific metadata. Command
proof uses the typed invocation and the matching status fields. A command
observation in a submission must name the local capture run
`{workflow: "local:capture", run_id: <capture session ID>, attempt: 1}`: a
submission is always a local producer's, so one that claims a CI workflow
run (`.github/workflows/ci.yml`, or any other workflow) is refused as
non-public invocation metadata, however intact its bytes. A test
observation whose producer kind is `hosted` is refused the same way: a
hosted run's attempt number orders its attempts in qualification, so only
hosted ingestion, which checks it against the GitHub run, may record one.
Hosted command and test observations reach the store through hosted
ingestion, never the inbox.
Original logs stay in local staging. If earlier evidence cites private report bytes,
those bytes stay local and producing public proof requires a fresh run.

### Maintenance case files

A maintenance-bearing cell runs registered Bash suites (such as `sweep`)
instead of, or beside, nextest. Its runner stages two JSON files under
`companions/<gate>/<package>/`, and both travel in a submission unchanged,
as public members:

| File | Cited by | Read with |
| --- | --- | --- |
| `companions.json` (case results) | the observation, as one of its reports; the cell's `report` names it | `qualification::maintenance::read_case_results` |
| `companions-expected.json` (case listing) | the observation's attempt proof, under that exact name (version 2), or the manifest cell's `case_listing` (version 1) | `qualification::maintenance::read_case_listing` |

```json
{"cell":"queue/ubuntu-latest/L1","suites":{"sweep":{"identity":"9f…","recipe":"bash scripts/sweep-tests.sh","cases":["one","two"]}}}
```

The validator refuses the whole submission unless:

- both files are strict JSON (no duplicate key, no trailing content) with
  closed fields: the listing holds exactly `cell` and `suites`, each suite
  exactly `identity`, `recipe`, and (for a maintenance suite) `cases`; a
  result entry holds only `outcome`, `duration_s`, `cell`, `identity`,
  `counts`, and `cases` (`reason` in place of `counts` and `cases` on lint),
  and a case only `outcome` and `duration_s`;
- the listing names the observation's own cell, and the results name
  exactly the listing's maintenance suites, their identities, and their
  cases, with counts that agree with the case outcomes;
- suite and case names are fixed tokens, and a recipe is a
  repository-relative command with no home marker, variable, quoting, or
  `..` step;
- the case results are the observation's own cell's file; another cell's
  file, or a case listing cited for an observation that cites no case
  results, is refused.

The observation's counts are the sum of its case results and of its JUnit
reports, the public reports it cites. A hook recounts each cell from its
projected reports, which hold no setup-script suite, so this check stays
exact (see [recording](recording.md#from-a-staged-hook-run-to-a-collection)). A **mixed** cell (Cargo tests and Bash suites) must cite both: its
JUnit report is judged exactly as any Cargo report, so a complete pass still
reports the entire selected listing, and an observation that cites only its
case results while its cell declares a selected listing is refused. A
**companion-only** cell cites only its case results and declares no
selected listing.

Which member binds the case listing depends on the submission's generation,
which is the generation of the records the hook wrote:

| Submission | The case listing is bound by | Example manifest cell |
| --- | --- | --- |
| version 2 (an active client writes attempt proofs) | the observation's attempt proof, as a coverage reference named `companions/<gate>/<package>/companions-expected.json` | `{"cell": …, "inputs": "tree-…"}` |
| version 1 (a legacy client writes version-1 records, with no attempt proof) | the manifest cell's `case_listing`, a `{sha256, bytes}` reference to an attachment | `{"cell": …, "inputs": "tree-…", "case_listing": {"sha256": "b0ec…", "bytes": 162}}` |

The hook keeps each copied case listing in its pending bundle
(`public-case-listings/<gate>/<package>.json`, beside the selected listings
in `public-listings/`), and `inbox submit` binds it in the manifest only when
the submission is version 1. `case_listing` is optional, and absent on every
cell without case results. The validator refuses it when it is `null` or
not a `{sha256, bytes}` object, when it names no attachment or the cell's
selected listing, in a version-2 submission, for an observation whose
producer is not the hook (such a producer's proof binds its own listing),
and for an observation that does not cite its own case results. An
observation whose case results no member binds is refused as before. Protected ingestion
stores the bound case listing's bytes with the record, as it does a hook's
selected listing.

The validator checks shape and public form only. Whether the suites and
cases are the plan's is decided at qualification, where the observation's
maintenance gate-input identity, which binds each suite's planned record,
is compared with the plan's.

### Attempt proofs in a submission

An **attempt proof** records what one run established beyond its
observation: the checkout it ran in, the platform and tools, and what it
covered (see [contracts.md](contracts.md#attempt-proofs)). A submission
carries the proofs of its observations in the manifest's `attempt_proofs`
map, keyed by observation ID. The manifest's `schema_version` says whether
the map is there:

| `schema_version` | `attempt_proofs` | Written when |
| --- | --- | --- |
| 1 | absent; the member is refused as an unknown field | the bundle's records are version-1 cell records |
| 2 | required; `{}` when no observation has a proof | the bundle's records are version-2 cell records |

A producer does not choose the version. It stages version-2 cell records in
its pending bundle, and preparing the submission gathers their proofs:

```rust
let submission = evidence_client::inbox::prepare(&git, &bundle).await?;
// Version 2 when the staged records are version-2 cell records.
let proofs = submission.manifest().attempt_proofs.as_ref();
```

Two records with the same proof for one observation give one map entry. Two
different proofs for one observation stop preparation with an `integrity`
error.

Both the protected ingestion and the read-only `inbox inspect` path refuse a
version-2 submission unless every proof passes these checks:

- **It belongs to the submission.** Its key is an observation in the
  submission, and its binding names that observation's cell, collection,
  head, and tree. The cell must be one of the manifest's cells, and the head
  and tree must be the manifest's source.
- **It cites only public bytes.** Each reference names a digest the
  observation already cites, at the same size, or the cell's public
  companion record. A companion record is admitted only when companion
  activities alone cite it, it is exactly its own projection (each suite's
  name and outcome, nothing else), and it records each citing activity's
  outcome (`success` for `pass`, `failure` for `fail`):

  ```json
  {"frontend":{"outcome":"success"}}
  ```

  No other file can enter the inbox through a proof.
- **Its strings are public.** Command arguments, tool names, feature names,
  and filters may use only letters, digits, and ` ._+-:,@=()`, are at most
  256 bytes, and cannot start with a `NAME=` assignment. Paths, home
  directories, and environment values are therefore refused.

When a version-2 submission is ingested, a record that holds a proven
observation is stored as a version-2 cell record with the proof and its
cited bytes. A record with no proven observation stays version 1.

### Selection-only submissions

A host can share the selection its planner calculated, so another planner
with the same planning context can reuse it (see
[storage.md](storage.md#shared-selections)). It submits a
**selection-only submission**: a manifest with no cells and no collections,
an optional `selection` member, and exactly two attachments, the
producer's `plan_selection_claim` and the selection bytes it names:

```json
{"kind":"inbox_submission","schema_version":1,"repository_id":1131837348,
 "tested_ref":"refs/heads/topic","head":"2b…","tree":"3c…","environment":"ubuntu-latest",
 "collections":[],"cells":[],
 "attachments":[{"sha256":"86…","bytes":3012},{"sha256":"91…","bytes":912}],
 "selection":{"claim":{"sha256":"91…","bytes":912},"selection":{"sha256":"86…","bytes":3012}}}
```

A producer stages one with `inbox::prepare_selection`, then submits it like
any other submission. It is a version-1 submission with its own ID, so
results for the same head travel in a separate submission:

```rust,ignore
let submission = evidence_client::inbox::prepare_selection(&git, &source, "ubuntu-latest", &claim, &selection).await?;
let (claim, bytes) = submission.selection_claim().expect("a selection-only submission");
```

The `selection` member is read in both generations. When it is absent,
every rule above applies unchanged (at least one cell and one collection),
and a result submission's canonical bytes and ID are what they were before
the member existed. When it is present, readers and the protected ingester
refuse the submission unless:

- `cells` and `collections` are both empty, and both members are listed in
  `attachments` (the claim at most 8 MiB, the selection at most 8 MiB, and
  never the same bytes);
- the claim attachment is a valid `plan_selection_claim` in canonical
  bytes, whose context names the submission's repository, head, and tree,
  and whose `selection_sha256` and `selection_bytes` are the `selection`
  member's;
- the selection bytes are the canonical text of a readable resolved plan of
  the claim's `resolved_plan_version`, valid on the claim's
  `policy_evaluated_on` date, whose `head` is the submission's head.

The synthetic commit's `collections/` tree is empty in such a submission;
that is the only empty subtree a reader admits.

**Ingestion.** `inbox ingest` publishes a verified selection-only
submission without waiting for its source to land, because a selection is
most useful before its branch is pushed or merged. It confirms the ref is
still the verified lifetime, publishes with the submission's ID and the
ref's creation time as the producer, then writes an `inbox_ingestion`
receipt with no cells and a `selection` member (the context and selection
digests). A durable conflict counts as durable: the conflict marker is
stored before the receipt, so the disagreement stays visible after the
branch is removed. Any publication error, including a refused write
credential, writes no receipt, so the ref stays open for the next run.

| `inbox ingest` entry | Meaning |
| --- | --- |
| `"state": "verified"` with `selection` | inspected only, nothing published |
| `"publication": "published"` or `"already_published"` | the lookup names this selection |
| `"publication": "conflicted"` | another selection was published first; a `inbox-conflict:` diagnostic names both |
| `"state": "acknowledged"` | the receipt was reread and the ref deleted by exact lease |

### Submitting: submitted and stored

The transport creates one ref with an empty expected value. An ambiguous
response is reconciled against the canonical manifest and exact commit tree
already at that ref. The existing value is never overwritten.

Readers request Git commit and tree metadata before reading blob bodies. Each
body is reserved against the remaining discovery budget from its tree entry
and then checked against both its Git object ID and the manifest's SHA-256.
[GitHub Git trees](https://docs.github.com/en/rest/git/trees#get-a-tree) ·
[GitHub Git blobs](https://docs.github.com/en/rest/git/blobs#get-a-blob)

A saved bundle records what its pushes established about its ref: a push
whose outcome is not known yet, or a ref seen at the submission's commit. A
push the remote rejected records nothing. If a ref the bundle created, or may
have created, later disappears, replay needs its durable lifetime
disposition to distinguish a successful ingestion from a refusal.

`inbox submit` reports one of two states, in the JSON `state` field and the
heading:

| State | Meaning |
| --- | --- |
| `submitted` | the ref holds this submission: it was created now, or a lost push acknowledgment was reconciled against the same manifest and tree |
| `stored` | the ref is gone because a verified ingestion receipt shows the submission is already in the evidence store |

```json
{"state":"submitted","ref":"refs/heads/evidence/inbox/…","commit":"…"}
```

In Rust, `submit_saved` and `submit_saved_with_recovery` return a
`SubmitReceipt { reference, commit, state }`. The bundle is never removed by
submitting, and a retry prepares the same bytes, so it reaches the same ref.

### A failed push and its retry

A submission that cannot be pushed is never reported as published. The
bundle stays pending on the host, with its attempt proofs, and
`evidence-client inspect` lists it. For example, a rig leg whose push the
remote rejects ends with exit 4, and names the retry:

```text
publish-receipt: local only - evidence unavailable: inbox git push [remote rejected] (pre-receive hook declined); retry with `evidence-client inbox submit --bundle <bundle id>`
```

The pre-push hook prints the same retry command after
`Inbox submission failed (…)`. With `--json`, `publish-receipt` prints
`"published":false` and the same reason as `error`. To retry, submit the
saved bundle explicitly; the bundle ID is the one `record-cells` or
`capture finish` printed:

```sh
evidence-client inbox submit --bundle <bundle id> --output json
```

```json
{"state":"submitted","ref":"refs/heads/evidence/inbox/…","commit":"…"}
```

Before each push the bundle records an attempt. Git's own report of the push
then settles what the attempt established:

| Push report for the ref | Saved state | What it proves |
| --- | --- | --- |
| created, or already at this commit | **created** | the ref existed at this submission's commit |
| `[rejected]` (Git never sent the update) or `[remote rejected]` | the attempt is removed | this push created nothing |
| no report, or `[remote failure]` (a lost connection, a crash, a remote error) | **attempted** | unknown: the ref may have been created |

A push that cannot reach the remote at all records nothing, because the
retry first reads the ref and fails before pushing.

A retry first looks at the ref. If it exists with this submission's
manifest and tree, the earlier push did land and the retry reports
`submitted` without pushing again (and records **created**). If the ref is
absent, the outcome depends on the saved state:

```mermaid
flowchart TD
    A[ref absent on retry] --> B{saved state}
    B -- none --> P[push the ref]
    B -- created or attempted --> C{bucket reader and GitHub access?}
    C -- no --> R[refused, exit 7]
    C -- yes --> D{durable disposition of the last closed lifetime}
    D -- ingestion receipt --> S[stored]
    D -- refusal receipt --> P
    D -- none readable --> R
```

- **No saved state** (nothing was pushed, or every push was rejected): the
  retry pushes the ref.
- **Created or attempted, with a bucket reader and GitHub access**: the
  retry looks for the durable disposition of the ref's last lifetime. An
  ingestion receipt reports `stored`; a refusal receipt lets the retry
  create the ref again.
- **Created or attempted, and no disposition to read**: the retry is refused
  (exit 7), because the ref might have been ingested and deleted, and
  recreating it would reopen a closed lifetime:

  ```text
  error: evidence unavailable: refs/heads/evidence/inbox/… was created by an earlier submission and is now absent; this absent previously submitted ref needs its durable lifetime acknowledgment
  ```

  An **attempted** state says instead that the earlier push
  `ended without a status from the remote, so it may have created the ref`.
  With a bucket reader the same case adds
  `cannot verify the last closed inbox lifetime` (GitHub shows no closed
  lifetime of the ref), or
  `no unambiguous durable inbox disposition exists for the last creation`
  (a closed lifetime with no receipt yet).

An **attempted** push that in fact never reached the remote (for example, the
connection dropped after the ref was read) cannot be resubmitted, because
nothing on the host or the remote proves that it created nothing. The cell's
evidence must then come from a new run. The pending bundle is kept, so
nothing is lost.
