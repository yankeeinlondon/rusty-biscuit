# Plan transport documents

A CI planner can reuse a selection that another planner already calculated
for exactly the same situation, instead of calculating it again. This page
describes the versioned documents that make that safe, all defined in
`evidence_client::plan_contract::transport`:

| Document | `kind` | Stored at | Purpose |
| --- | --- | --- | --- |
| Planning context | `ci_planning_context` | inside the two documents below | everything a selection depends on; its SHA-256 is the lookup key |
| Selection claim | `plan_selection_claim` | an attachment of a selection-only inbox submission | a producer's claim that a selection answers a context |
| Lookup record | `plan_context` | `rb/plans/context/sha256/<context sha256>.json` | a claim plus the producer the protected writer verified |
| Conflict marker | `plan_conflict` | `rb/plans/conflicts/sha256/<context sha256>.json` | records that two producers disagreed; disables reuse of the context |
| List of a commit | `commit_plan` | `rb/plans/commits/<commit>.json` | names the one list of tests of a pushed commit; see [storage.md](storage.md#the-list-of-a-commit) |
| Planner compatibility report | `ci_planner_compatibility` | printed by `ci-planner compatibility --json` | what a pinned planner install is checked against |
| Lookup snapshot | `ci_planner_lookup_snapshot` | a file `evidence-client plan candidates` writes; never stored | what a reader collected for one key, handed to a planner that holds no credential |

The selection bytes themselves are the resolved plan's canonical text at
`rb/plans/sha256/<selection sha256>`, the same content-addressed objects
anchors, promotions, and release manifests already cite. Where they are
written and in which order is in [storage.md](storage.md#shared-selections);
how retention prunes them is in [retention.md](retention.md); how the
planner decides whether to reuse one is in
[`ci-planner/docs/plan-reuse.md`](../../ci-planner/docs/plan-reuse.md); which
callers look up and publish, and what a miss costs, is in
[`ci-planner/docs/operations.md`](../../ci-planner/docs/operations.md).

Every document is version 1 and is read strictly, like every document
introduced with R2 storage ([contracts.md](contracts.md)): `kind` and
`schema_version` are read first, an unknown version is refused before any
other field, unknown fields are refused, and `null` is accepted only where a
field below is marked nullable. A lookup record and a conflict marker are
read with an 8 MiB bound, the same bound as the selection bytes.

## The planning context and its key

A commit alone does not identify a selection: the same commit is planned
differently for a pull request, a push, a manual run, or with the `ci:all-os`
label. The planning context names every input that can change the result,
and nothing else, so two requests share a key exactly when they must get the
same selection.

```json
{
  "kind": "ci_planning_context",
  "schema_version": 1,
  "repository_id": 1131837348,
  "integration_ref": "refs/heads/main",
  "base": "cd5defd9cee26d5ae56864c47b8adc229a76917f",
  "head": "f999a4cdcc962d8c153730b636afddc56d422017",
  "tree": "3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c",
  "diff_kind": "computed",
  "change_inventory_sha256": "e1fc2197…",
  "event": "pull_request",
  "request_mode": null,
  "full_workspace": false,
  "all_environments": false,
  "environments": [],
  "whole_run_proof": null,
  "planner_policy_sha256": "5e5e…",
  "approval_state_sha256": "6f6f…",
  "post_merge_proof": null,
  "resolved_plan_version": 10,
  "build_key_version": 1
}
```

The key is the SHA-256 of the context's canonical text (keys sorted by code
point, no whitespace, no trailing newline), so the order members are written
in never matters.

| Field | Rule |
| --- | --- |
| `repository_id` | positive; the forge's numeric ID, which survives a rename |
| `integration_ref` | a full branch ref such as `refs/heads/main` |
| `base` | nullable Git ID; `null` exactly when `diff_kind` is `unavailable_base` |
| `head`, `tree` | full Git IDs; `tree` is the head's tree, which covers every tracked input |
| `diff_kind` | `computed`, `empty`, `full_workspace`, or `unavailable_base`; each kind has its own identity |
| `change_inventory_sha256` | the inventory digest below; the empty inventory's digest unless `diff_kind` is `computed`, and only then a non-empty one |
| `event` | `pull_request`, `push`, `schedule`, or `workflow_dispatch` |
| `request_mode` | nullable; `recheck` or `full` for an admitted manual post-merge request |
| `full_workspace` | boolean; true exactly when `diff_kind` is `full_workspace` |
| `all_environments` | boolean; the `ci:all-os` override |
| `environments` | sorted, unique, known environment names; `[]` means no explicit subset |
| `whole_run_proof`, `post_merge_proof` | nullable SHA-256 digests of the verified proof the selection used. `whole_run_proof` is `null` in every new context; older stored contexts can carry a digest |
| `planner_policy_sha256` | the planner implementation and the policy files it read |
| `approval_state_sha256` | the gap and skip approvals in effect, never the date they were evaluated on |
| `resolved_plan_version` | a readable resolved-plan generation (10 or 11) |
| `build_key_version` | positive; 1 today |

**Change inventory.** The digest covers the committed diff's three path
lists, each sorted and de-duplicated and tagged by name:

```json
{"changed":["darkmatter/lib/src/lib.rs"],"deleted":[],"renamed_from":[]}
```

Moving a path from `deleted` to `renamed_from` changes the digest. The empty
inventory (three empty lists) has the digest
`1388b51fa745ae01ec7ac3d7a570c13bb479c2809f531b7d7337121d746c0cd2`.

## Selection claims and lookup records

A claim carries what a reader needs that must *not* change the key:

| Field | Rule |
| --- | --- |
| `context` | a complete `ci_planning_context` document |
| `selection_sha256`, `selection_bytes` | the selection's digest and its length, 1 byte to 8 MiB |
| `policy_evaluated_on` | the trusted UTC date the approvals were evaluated on |
| `next_policy_boundary` | nullable date; the first later day on which the approvals change, after `policy_evaluated_on` |
| `exclusion_expiries` | every time-bounded exclusion of every workspace member, selected or not: `{package, expiry}`, sorted by package |

The exclusion list must hold no exclusion already expired on
`policy_evaluated_on`, and the boundary must be no later than the day after
the earliest exclusion expiry.

A lookup record (`plan_context`) is a claim plus `producer`:

```json
"producer": {"kind": "inbox_submission", "id": "8b8b…", "started_at": 1763510400}
```

`kind` is `inbox_submission` (the `id` is the submission's manifest SHA-256)
or `workflow_run` (the `id` is `<run id>/<attempt>`). `started_at` is the
inbox ref's creation or the run's start, in Unix seconds, as the forge
reported it; retention measures supersession from it. The producer is
always derived by the protected writer, never taken from the producer's own
claim. Because the producer and the dates sit outside the context, two
producers of the same selection, or the same selection evaluated on two
days, share one key.

**Using a record on a later day.** A reader calls
`PlanEnvelope::current_on(today)` (or `SelectionClaim::current_on`). It
succeeds while `today` is before `next_policy_boundary` and no exclusion in
the snapshot has expired; an approval is valid through its expiry day.
Otherwise the record is stale and the reader calculates afresh:

| Claim | `today` | Result |
| --- | --- | --- |
| boundary `2027-02-01`, exclusion `playa` until `2027-01-31` | `2027-01-31` | usable |
| the same | `2027-02-01` | stale: the boundary has passed |
| no boundary, no exclusions | any | usable |

## Conflict markers

When two eligible producers publish different selections for one context,
the protected writer keeps the first lookup record and creates the marker,
once, create-only:

| Field | Rule |
| --- | --- |
| `context_sha256` | the context both producers claimed |
| `published` | `{selection_sha256, producer}` of the stored lookup record |
| `conflicting` | `{selection_sha256, producer}` of the disagreeing one; its digest differs |
| `recorded_at` | positive Unix seconds |

A marker is never deleted. While it exists no reader reuses the context,
whatever the lookup record says; the fix is to correct the planner or policy,
which gives the corrected requests a new key. How to find a marker and work
out which producer was wrong is in
[Operating the CI planner](../../ci-planner/docs/operations.md#conflicts-find-and-repair).

## The planner compatibility report

`PlannerCompatibility::current` fills every version from the build it runs
in, so a planner binary reports exactly what it was compiled against:

| Field | Meaning |
| --- | --- |
| `planner_version` | the `ci-planner` crate version |
| `plan_read`, `plan_write`, `plan_default_write` | resolved-plan generations; every written one is also read, and the default is one of them |
| `context_version`, `envelope_version`, `conflict_version` | the transport documents' versions |
| `inbox_protocol` | the `inbox_submission` generation read |
| `gate_input_policy_version`, `gate_input_policy_sha256` | the embedded `scripts/ci/gate-input-policy.json` |
| `build_key_version` | the planned build-key contract |
| `implementation_sha256` | the planner's embedded selection-code digest |

Comparing a pinned binary's report with the one a consumer expects is the
install check that `.github/actions/setup-ci-planner` runs against
`.github/ci/ci-planner-pin.json` (`ci-planner/docs/installation.md`).

## Reading a stored record

`storage::plans::get_lookup(store, keys, context_sha256)` and
`get_conflict` read one record each:

| Stored object | `get_lookup` | `get_conflict` |
| --- | --- | --- |
| absent | `Ok(None)` | `Ok(None)` |
| valid, naming this context | `Ok(Some(record, etag))` | `Ok(Some(marker))` |
| valid, but its context hashes to another key | `Integrity` error | `Integrity` error |
| invalid, wrong version, or over 8 MiB | `Malformed` or `IncompatibleVersion` error | the same |

An error is never read as absence: a reader that cannot read a record or a
marker reuses nothing. The reader that collects every candidate for the
planner is `plan_publication::collect_candidates`, described in
[storage.md](storage.md#shared-selections).

## The lookup snapshot file

The planner judges candidates in a process that holds no store credential,
so the reader that does hold one writes what it found to a file and the
planner reads that file. A workflow runs it between `ci-planner context` and
`ci-planner resolve --candidates`:

```sh
ci-planner context --context-out context.json …            # prints the lookup key
evidence-client plan candidates --context context.json --snapshot-out lookup-snapshot.json
ci-planner resolve --context context.json --candidates lookup-snapshot.json --plan-out selection.json …
```

`plan candidates` reads the context, refuses one for another repository,
and collects for its key (`plan_publication::collect_candidates`): with a
read credential, the lookup record, its selection bytes, and the conflict
marker; and, with or without one, every eligible open inbox submission. A
source it cannot read is a line in `unavailable`, never an error, so the
planner calculates and names the reason (`unavailable`). It exits 0 once the
file is written, and 2 for a context file that is missing, invalid, or for
another repository (writing nothing).

The file (`ci_planner_lookup_snapshot` version 1) is canonical text. It is
read strictly like every document here, with a 64 MiB bound because it can
carry several selections of up to 8 MiB:

| Field | Rule |
| --- | --- |
| `context_sha256` | the key the candidates were collected for; the planner refuses a file collected for another key |
| `candidates` | `{source, claim, selection}` each: `source` is `{"kind": "published", "producer": {…}}` or `{"kind": "open_submission", "submission_id": "<sha256>"}`, `claim` a `plan_selection_claim`, and `selection` the selection's canonical text, or `null` when the bytes are absent from their source |
| `conflict` | nullable; the context's `plan_conflict` marker |
| `unavailable` | one line per source that could not be read completely |

For example, a reader with no credential whose inbox listing failed writes:

```json
{"candidates":[],"conflict":null,"context_sha256":"7acb…","kind":"ci_planner_lookup_snapshot","schema_version":1,"unavailable":["inbox: inbox-unavailable: …"]}
```

`LookupSnapshot::to_canonical` writes the file and `LookupSnapshot::load`
reads it; a snapshot that breaks its contract (a claim or marker that fails
its own checks, selection bytes that are not UTF-8, a key that is not a
SHA-256, or text past the bound) is not written.
