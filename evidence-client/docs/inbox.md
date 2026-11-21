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
descriptors. Ingestion rereads the receipt before reporting success. Repeating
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
cell cites the selected listing. The validator checks membership, file modes,
and size bounds before reading payload bodies. It rejects unreferenced
members and verifies every cited blob against the original report or proof.

The producer projects JUnit to selected suite and case names, outcomes, and
counts before recording the report digest. The projection discards captured
output, failure messages, properties, and host-specific metadata. Command
proof uses the typed invocation and the matching status fields. Original
logs stay in local staging. If earlier evidence cites private report bytes,
those bytes stay local and producing public proof requires a fresh run.

The transport creates one ref with an empty expected value. An ambiguous
response is reconciled against the canonical manifest and exact commit tree
already at that ref. The existing value is never overwritten.

Readers request Git commit and tree metadata before reading blob bodies. Each
body is reserved against the remaining discovery budget from its tree entry
and then checked against both its Git object ID and the manifest's SHA-256.
[GitHub Git trees](https://docs.github.com/en/rest/git/trees#get-a-tree) ·
[GitHub Git blobs](https://docs.github.com/en/rest/git/blobs#get-a-blob)

A saved bundle retains its first create attempt. If that ref subsequently
disappears, replay needs its durable lifetime disposition to distinguish a
successful ingestion from a refusal.
