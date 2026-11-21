# Coverage anchors and whole-run reuse

This page covers two ways CI avoids repeating work it already proved:

- A **coverage anchor** is one environment's last certified commit on
  `main`, for example "everything `wsl2-ubuntu` requires was proven at
  `4f2c…`". The planner compares the head with the anchor and selects only
  what changed since, plus whatever current policy requires that the anchor
  does not cover.
- **Whole-run reuse** lets a push to `main` reuse its pull request's
  complete CI run when that run tested exactly the merged tree against the
  same base.

Read it before you call `EvidenceClient::resolve_anchors`,
`advance_anchor`, or `plan_coverage`, or change the coverage certification
or anything under `rb/anchors/`.

Some background terms:

- A **certification** is the version-1 document a finished run writes for
  each environment it planned. Two kinds of run may write one: the
  merge-triggered `push` run on `main` and the nightly `schedule` recovery
  run (`CERTIFICATION_EVENTS`); the certification's `event` names which. It lists the **covered cells** (each
  `{package, gate}` with its **coverage contract**, a digest of what the
  cell must prove: target kinds, backends, test features, and so on) and
  whether the run is **certified**: its final gate passed and every area's
  audit job succeeded.
- A **plan** is the resolved plan the planner wrote for that run. Its
  `coverage_anchors` entry for the environment says which anchor it was
  built on, which cells it **inherited** from that anchor, and which it
  **reopened**.
- An **accepted gap** is a cell policy allows to go untested on an
  environment. It is counted, and it never covers anything.

## What you can do

```rust,ignore
use evidence_client::anchors::{AnchorAdvance, EnvironmentPolicy, anchor_input_document};

let wsl2 = EnvironmentPolicy::new("wsl2-ubuntu", &["schedule", "workflow_dispatch"]);

// Planning: where does each environment's comparison start?
let anchors = client.resolve_anchors(&head, &[wsl2.clone()]).await?;
let planner_input = anchor_input_document(&anchors); // the planner's anchor input JSON

// After a finished run: move the anchor to the run's certification.
let outcome = client
    .advance_anchor(&AnchorAdvance { environment: wsl2, certification: certification_bytes, plan: plan_bytes })
    .await?;
```

`resolve_anchors` never fails because of storage, Git, or a bad stored
document; each of those resolves that environment to **full recovery**.
`advance_anchor` either writes nothing and says why, or writes one anchor.

| Operation | Use it to | Returns |
|---|---|---|
| `resolve_anchors(head, environments)` | find each environment's anchor for planning `head` | one `AnchorResolution` per environment: `Anchored` or `FullRecovery { reason }` |
| `anchor_input_document(resolutions)` | hand the result to the planner | the planner's anchor input (`schema_version` 1, one entry per environment) |
| `advance_anchor(request)` | record a finished run's certification | `Created`, `Advanced`, `Unchanged`, or `Refused(why)` |
| `certification_document_for(plan, environment, run, event, table, audits, gate_passed)` | build the certification a `push` or `schedule` run earns (`certification_document` is the `schedule` form) | the version-1 certification JSON |
| `certify_run(plan, source, run, event, table, jobs, gate_passed)` | build every certification of a finished run, one per coverage anchor of its plan | `CertificationArtifact { environment, name, certified, bytes }` each |
| `run_jobs(api, repo, run_id)` / `count_audits(jobs, required)` | read a finished run's jobs and count its passed audit jobs | the jobs / `(required, passed)` |
| `certification_name(environment, head, digest)` | name the artifact a certification is uploaded as | `ci-coverage-v1-<environment>-<head>-<digest[..16]>` |
| `EnvironmentPolicy::table(bytes, source)` | read `.github/ci/environments.json` | one policy (name, events) per row |
| `coverage_delta(...)` / `plan_coverage(request)` | decide which required cells the anchor still covers | `CoverageDelta { policy_delta, inherited, reopened }` |
| `reuse::check_validation(...)` | decide whether a push to `main` reuses its pull request's run | `Validation { run_id, reason }` |

## What an anchor holds

The anchor is an `anchor_envelope` (version 1) at
`rb/anchors/<environment>.json`. A head pointer alone is not a
certification, so the envelope keeps the proof itself:

```json
{
  "kind": "anchor_envelope",
  "schema_version": 1,
  "environment": "wsl2-ubuntu",
  "head": "<40-hex certified commit>",
  "certification": "<the certification's exact bytes, as text>",
  "certification_sha256": "<SHA-256 of those bytes>",
  "plan_sha256": "<digest of rb/plans/sha256/<digest>>",
  "evidence": [{"package": "sniff", "gate": "L1", "identifier": "<observation ID>"}]
}
```

- `certification` is byte-for-byte what the run wrote, so its identity
  never changes when it moves into R2.
- `plan_sha256` names the plan the certification was decided against,
  stored by content under `rb/plans/sha256/`. The certification's own
  `plan_identity` must be the canonical identity of those bytes.
- `evidence` names, for each reusable cell the run executed or reused, the
  observation that qualified it on `main` at the head. Inherited cells
  cite none: they rest on the previous anchor. A cell evidence can never
  stand in for (lint, a check that compiles unchanged dependents, a cell
  running companion suites) cites none either; the run's audits are its
  proof.

A stored envelope loads only when its certification parses, is certified
with every audit passed, names the envelope's environment and head, and
hashes to `certification_sha256`, and when every cited cell is a covered
cell. The field-by-field rules are in
[input validation](input-validation.md#anchor-envelope-anchorenvelope-anchor_envelope-version-1).

## How an anchor advances and when it is refused

```mermaid
stateDiagram-v2
    [*] --> Validate: advance_anchor(certification, plan)
    Validate --> InvalidInput: certification invalid, another environment or policy,\nplan not the one it names, plan does not reproduce it,\nhead not a commit with the certified tree
    Validate --> Refused: not certified (gate failed or canceled, audit not passed)
    Validate --> Qualify: certified
    Qualify --> Refused: an executed or reused cell has no qualifying\nevidence on main (partial or failing producer)
    Qualify --> Read: every cell qualifies; plan stored by content
    Read --> Create: no anchor
    Read --> Unchanged: stored head = this head
    Read --> Replace: stored head is an ancestor, or the stored anchor does not load
    Read --> Refused: stored head descends from this head (older),\ndiverged, or ancestry unknown
    Create --> Done: If-None-Match * succeeded
    Replace --> Done: If-Match ETag succeeded
    Create --> Read: lost the race
    Replace --> Read: lost the race
    Done --> [*]
    Unchanged --> [*]
    Refused --> [*]
```

Each rule, with what you would see:

| Situation | Outcome |
|---|---|
| no anchor yet | `Created` |
| the stored head is an ancestor of this head | `Advanced { previous: Some(old head) }` |
| the stored anchor does not load (corrupt, another version) | `Advanced { previous: None }`, replaced by ETag |
| the stored head equals this head | `Unchanged`, nothing written, the stored envelope returned (even if another attempt certified it) |
| the stored head descends from this head | `Refused(OlderHead)`: an anchor never moves backward |
| the heads are on different branches | `Refused(Diverged)` |
| Git cannot order them | `Refused(AncestryUnknown)` |
| the gate failed or was canceled, or an audit did not pass | `Refused(NotCertified)` |
| the certification was written for an event other than `push` or `schedule` | `InvalidInput` (and, read back from storage, `policy-uncertified`) |
| a run that claims success but whose evidence fails or was never published | `Refused(EvidenceNotQualified(decisions))` |
| the certification claims an accepted gap, or any cell its plan does not yield | `InvalidInput`: the certification is recomputed from the plan and must match exactly |
| another writer changed the anchor between the read and the write | re-read and decide again by ancestry, at most `ANCHOR_ROUNDS` (5) times, then `Unavailable` |
| the write's response was lost | re-read; if the stored bytes are this envelope, the write counts |

Everything that can refuse is checked before the first write. Promotion
progress (`rb/promotions/`) is never read: an environment's coverage
advances on its own certification, whatever promotion has reached.

## How resolution falls back

`resolve_anchors` reads `rb/anchors/<environment>.json` and the plan it
cites, and asks Git whether the head descends from the anchor. Anything
short of a verified ancestor is full recovery, which the planner treats as
the canonical full selection, never as "nothing changed":

| Found | `RecoveryReason` | Planner `reason` |
|---|---|---|
| no anchor | `Missing` | `bootstrap-no-run` |
| an envelope that does not load, a certification for another environment, workflow, event, or schedule policy (`environments_digest`), a policy version below 1, or a cited plan that is missing or different | `Invalid` | `policy-uncertified` |
| the store or Git could not answer (including refused credentials) | `Unavailable` | `api-failure` |
| the head does not descend from the anchor | `NotAncestor` | `no-qualifying-ancestor` |
| Git cannot tell | `AncestryUnknown` | `no-qualifying-ancestor` |
| a verified ancestor | `Anchored` | `certified-ancestor`, with the certification's `covered_cells` |

A full-recovery entry carries `"mode":"full"`, `"anchor":null`, and
`"covered_cells":null`.

## What the anchor still covers

For each environment the planner knows which cells current policy requires,
each with its contract, and which cells the diff since the anchor already
selects. `coverage_delta` sorts every other required cell into one list:

- **`policy_delta`**: the anchor does not cover it under the same contract
  (a new gate, a new backend or test feature, or any cell of an anchor that
  recorded no contracts). Select it.
- **`inherited`**: the anchor covers it and nothing reopens it.
- **`reopened`**: the anchor covers it, but evidence published since
  requires it to execute. Select it; it is not inherited.

```rust,ignore
let delta = client.plan_coverage(&CoverageRequest {
    environment: "wsl2-ubuntu".into(), head, required, covered, selected,
    candidates, // a plan of the would-be inherited cells
}).await?;
```

`plan_coverage` evaluates the would-be inherited cells on `main` at the
head. A cell whose decision has a blocker (an unsuperseded failure, or a
pass and a failure nothing orders) is reopened, and so is one whose
evidence could not be read: inheriting it would assume no failure exists.
A cell with no evidence at all stays inherited, because the anchor's
certification proved it. A reopened cell is covered afterwards only by the
new run's own result.

## Whole-run reuse

A push to `main` reuses its pull request's run only when:

1. the event is a push to `refs/heads/main` and the checkout is the pushed
   commit;
2. one of the first three pull requests GitHub associates with the commit
   was merged into this repository's `main` with the commit as its merge
   commit;
3. that pull request's **newest** `ci.yml` run completed successfully, so
   an older green run never outlives a newer failure; and
4. the run uploaded the live, unexpired artifact
   `ci-validation-v1-<tree>-<base>-<head>`, which names the tested tree,
   the integration base (the push's `before`), and the pull request head.

A merge commit whose tree differs from the tested head's tree never
matches: the merged tree was not tested. The receipt stays a workflow
artifact rather than an R2 object, because its name is the whole proof and
it describes a run, not a cell.

```rust,ignore
use evidence_client::reuse::{BoundedWait, check_validation};

let mut wait = BoundedWait::standard(clock, sleeper); // 90 minutes, polling each minute
let decision = check_validation("push", "refs/heads/main", Some(before), repo, sha, &checkout, &api, &mut wait).await;
if let Some(run_id) = decision.run_id { /* reuse that run */ }
println!("{}", decision.reason.message());
```

If the pull request's run is still going, the push waits for it, at most
`REUSE_WAIT` (90 minutes). The clock and the sleep are injected, so tests
advance time instead of waiting. Every error (missing permissions, rate
limits, malformed answers, an unreadable checkout, an event without
`before`) means normal CI.

## Frozen cases

The `test_reuse_validation` cases of the
[qualification corpus](../tests/fixtures/qualification/README.md) are
replayed by `tests/l1/anchors.rs`:

| Entry point | Cases | Ported | Test |
|---|---|---|---|
| `certification_document` | 16 | all | `frozen_certification_documents_match` |
| `count_audits` | 5 | all | `frozen_audit_counts_match` |
| `find_validation`, `check_validation` | 29, 9 | all | `frozen_find_and_check_validation_cases_match` |
| `resolve_anchors`, certification input matrix | 84 | 83 | `frozen_certification_matrix_edits_never_anchor` |
| `resolve_anchors`, other | 16 | none | |
| `legacy_audits_passed` | 6 | none | |

Not ported, and why:

- **The matrix's "other run" edit.** It changes the certification's
  `run_id` and expects the anchor lost because the run listed by GitHub has
  another ID. An anchor is found by environment in R2, not through a
  workflow run, so there is no run ID to compare.
- **The other `resolve_anchors` cases** test nightly discovery through the
  GitHub Actions API: paging, the search budget, foreign or unsuccessful
  runs, expired or duplicated artifacts, and the newest qualifying run. R2
  replaces that discovery: an environment has one anchor key.
- The protected `anchors historical` command recognizes both historical
  audit names. It verifies a successful reachable scheduled run, the
  policy committed at that run, a complete successful audit set, and the
  absence of certifications for its scheduled environments. It reports
  historical context with no covered cells. Durable R2 anchors continue
  to require a verified certification.

The matrix's raised cases become stored bytes: a duplicate key or trailing
content inside the certification, and an unreadable artifact as an
envelope that does not load. Each certification's `plan_identity` is
rewritten to a plan stored for the test, because the original plan is not
in the case.

## From the command line

The protected workflows run these operations through `evidence-client`
(flags, stdout, and exit codes are in [the CLI page](cli.md#anchors-and-reuse)):

| Command | Replaces | What it does |
|---|---|---|
| `anchors read` | `reuse_validation.py nightly-anchors` | prints the planner's anchor input for the environments an event plans |
| `anchors certify` | `reuse_validation.py certify` | writes each environment's certification artifact, then advances its anchor |
| `reuse check` | `reuse_validation.py check` | decides whole-run reuse and writes `reuse=` and `run_id=` to `GITHUB_OUTPUT` |
| `reuse record` | `reuse_validation.py record` | writes the pull request run's `ci-validation-v1-…` receipt |

A run that is not certified, or an anchor that may not move, is reported
on stderr and in the step summary and is not an error: the anchor simply
stays where it was, and the next run plans more.
