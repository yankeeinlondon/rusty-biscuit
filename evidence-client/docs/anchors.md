# Coverage anchors and whole-run reuse

This page covers two ways CI avoids repeating work it already proved:

- A **coverage anchor** is one environment's last certified commit on
  `main`, for example "everything `wsl2-ubuntu` requires was proven at
  `4f2c…`". The planner compares the head with the anchor and selects only
  what changed since, plus whatever current policy requires that the anchor
  does not cover.
- **Whole-run reuse** lets a push to `main` reuse its pull request's
  complete CI run when that run tested exactly the merged tree against the
  same base. No workflow calls it any more: a push now plans from the
  anchors like a re-check. The library and its commands stay for the frozen
  parity tests.

Read it before you call `EvidenceClient::resolve_anchors`,
`validate_attempt`, `certify_attempt`, `advance_anchor`,
`cited_certification`, or `plan_coverage`, or change the coverage
certification or anything under `rb/anchors/` or
`rb/runs/anchor-certifications/`.

Some background terms:

- A **certification** is the version-2 document protected ingestion builds
  (version 1 is still read as history) for each environment one attempt of a scoped `main` request planned: a
  push (`event` `push`) or a main re-check (`workflow_dispatch`). Stored
  certifications of the retired nightly carry `schedule`, which
  `CERTIFICATION_EVENTS` still admits so they stay readable. It lists the
  **covered cells** (each `{package, gate}` with its **coverage contract**,
  a digest of what the cell must prove: target kinds, backends, test
  features, and so on) and whether the environment is **certified**: every
  requirement it has was met in that attempt (see
  [how an attempt is certified](#how-an-attempt-is-certified)). Its
  `audits` count the area slices the environment needed and those that
  were valid.
- A **plan** is the resolved plan the planner wrote for that run. Its
  `coverage_anchors` entry for the environment says which anchor it was
  built on, which cells it **inherited** from that anchor, and which it
  **reopened**.
- An **accepted gap** is a cell policy allows to go untested on an
  environment. It is counted, and it never covers anything.

## What you can do

```rust,ignore
use evidence_client::anchors::{AnchorAdvance, CoverageCitation, EnvironmentPolicy, anchor_input_document};

let wsl2 = EnvironmentPolicy::new("wsl2-ubuntu", &["push", "workflow_dispatch"]);

// Planning: where does each environment's comparison start?
let anchors = client.resolve_anchors(&head, &[wsl2.clone()]).await?;
let planner_input = anchor_input_document(&anchors); // the planner's anchor input JSON

// After a finished attempt: judge each environment, advancing the complete ones.
let Ok(attempt) = client.validate_attempt(&actions, run_id, attempt_number).await else {
    return; // not a validated scoped request: nothing is evaluated or written
};
let report = client.certify_attempt(&actions, &attempt, &table).await; // one outcome per environment

// The primitive underneath: move one anchor to a certification.
let report = client
    .advance_anchor(&AnchorAdvance { environment: wsl2.clone(), certification: certification_bytes, plan: plan_bytes })
    .await?;
// report.outcome: what happened to the anchor; report.history: claims it could not keep.

// Later: does the certification a plan inherited from still verify?
if let Some(citation) = CoverageCitation::from_plan(&plan_value, "wsl2-ubuntu")? {
    let cited = client.cited_certification(&citation, &wsl2, &head).await;
}
```

`resolve_anchors` never fails because of storage, Git, or a bad stored
document; each of those resolves that environment to **full recovery**.
`advance_anchor` either writes nothing and says why, or writes one anchor.
`certify_attempt` never stops at one environment: it reports an outcome for
every environment, even after another is blocked or its write fails.

| Operation | Use it to | Returns |
|---|---|---|
| `resolve_anchors(head, environments)` | find each environment's anchor for planning `head` | one `AnchorResolution` per environment: `Anchored` or `FullRecovery { reason }` |
| `anchor_input_document(resolutions)` | hand the result to the planner | the planner's anchor input (`schema_version` 1, one entry per environment) |
| `validate_attempt(source, run_id, attempt)` | check that one exact attempt is a completed, admitted scoped `main` request whose plan tests the admitted head | `ValidatedAttempt`, or `AttemptRefusal::{Refused, Unavailable}` |
| `certify_attempt(source, attempt, table)` | judge and, where complete, advance every environment the `push` event schedules | `AttemptReport { scoped_request, environments }`; its `to_json()` is `outcome.json` |
| `advance_anchor(request)` | record a finished run's certification | `AdvanceReport { outcome, history }`: `outcome` is `Created`, `Advanced`, `Unchanged`, or `Refused(why)`; `history` lists the durable certifications it could not store |
| `cited_certification(citation, environment, head)` | check the certification a plan's coverage anchor cites, after the anchor may have moved | `Verified` (with its covered cells), `Unverified(why)`, or `Unavailable` |
| `certification_document_for(plan, environment, run, event, table, audits, gate_passed)` | build the certification an environment earns; `gate_passed` is whether every requirement was met (`certification_document` is the historical `schedule` form) | the version-2 certification JSON |
| `certify_run(plan, source, run, event, table, jobs, gate_passed)` | the legacy fixture form: every certification of a run from its plan and final gate result | `CertificationArtifact { environment, name, certified, bytes }` each |
| `run_jobs(api, repo, run_id)` / `count_audits(jobs, required)` | read a finished run's jobs and count its passed audit jobs (the legacy form) | the jobs / `(required, passed)` |
| `certification_name(environment, head, digest)` | name the artifact a certification is uploaded as | `ci-coverage-v2-<environment>-<head>-<digest[..16]>` |
| `EnvironmentPolicy::table(bytes, source)` | read `.github/ci/environments.json` | one policy (name, events) per row |
| `coverage_delta(...)` / `plan_coverage(request)` | decide which required cells the anchor still covers | `CoverageDelta { policy_delta, inherited, reopened }` |
| `reuse::check_validation(...)` | decide whether a push to `main` reuses its pull request's run (no workflow calls it) | `Validation { run_id, reason }` |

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
  stand in for (before version 14 lint, before version 15 a check that compiles unchanged dependents, a cell
  running an ordinary companion suite) cites none either; the run's audits
  are its proof. A cell whose only companions are maintenance attachments is
  reusable, so it cites its observation like any test cell.

A stored envelope loads only when its certification parses, is certified
with every audit passed, names the envelope's environment and head, and
hashes to `certification_sha256`, and when every cited cell is a covered
cell. The field-by-field rules are in
[input validation](input-validation.md#anchor-envelope-anchorenvelope-anchor_envelope-version-1).

## How an attempt is certified

Protected ingestion certifies one exact attempt of a scoped `main` request
(a push or a main re-check), never a run's conclusion. It is two calls:

1. **`validate_attempt`** checks the attempt as a whole: completed and not
   cancelled, a same-repository `ci.yml` run on `main`, an admission
   (`run_records::read_admission`) bound to this attempt with mode `push`
   or `recheck`, and a plan that tests the admitted head on `main`'s
   history. Any failure is an `AttemptRefusal`, and nothing is read
   further or written. The `ci-gate` result is never read.
2. **`certify_attempt`** judges every environment the `push` event
   schedules, in table order, each on its own. The environment's one
   coverage-anchor row lists its requirements (`required_cells`), and each
   needs exactly one classification:

   - **inherited**: the row lends it, the current anchor is still the one
     the plan recorded (`source.certification_sha256`, `source.plan_sha256`,
     run, and head), that certification covers it under the same contract,
     and a durable, inbox-free evaluation of the row's `inherited_probe`
     finds no failure or conflict superseding it;
   - **executed**: the area slice's `coverage-proof.json` (`ci_slice_proof`
     1) says `proven` with no global findings, and the producer status and
     every consumed build status are bound successes with matching digests;
     a reusable cell also needs a durable qualified pass;
   - **reused**: a durable qualified pass on `main` at the admitted head;
   - **accepted gap**: the slice says `accepted-gap`; it covers nothing.

   A narrowed cell's `proven-narrowed` never satisfies a whole-cell
   requirement, and a `known-failure` cell always blocks. A requirement
   with [coverage components](#coverage-components) is met only when each
   component is proven by this attempt's cell or inherited from the anchor.
   An environment with every requirement met goes through `advance_anchor`;
   any other is `Blocked` and nothing is written for it.

Every artifact is read through its `binding.json` and the attempt's job
listing: an earlier attempt's upload counts only when its producer job was
retained from that attempt, and two artifacts that both validate are
ambiguous and count as neither.

| `OutcomeKind` | From |
|---|---|
| `Created`, `Advanced`, `Unchanged` | the matching `AdvanceOutcome`; `Unchanged` also when the anchor already certifies the admitted head, which is checked before anything is evaluated. `reasons` is empty unless a durable certification could not be stored, which is reported there and changes nothing else |
| `Refused` | `AdvanceOutcome::Refused` of a complete certification |
| `Blocked` | an unmet requirement, a plan row that is missing, repeated, or malformed, or a certification that could not be built |
| `Error` | an evaluation or write error; the other environments are still attempted |

In the certification, `anchors_used` is the plan's coverage anchor without
`required_cells`, `inherited_probe`, `component_coverage`, and the two
source digests, and `advance_anchor` reproduces the certification with the
same projection. A plan written before `inherited_probe` and the digests
existed still loads, but its inherited cells block. The operator view of
the same rules, with an `outcome.json` example, is in
[evidence ingestion](../../docs/cicd/evidence-ingestion.md#certify-each-environment).

## How an anchor advances and when it is refused

```mermaid
stateDiagram-v2
    [*] --> Validate: advance_anchor(certification, plan)
    Validate --> InvalidInput: certification invalid, another environment or policy,\nplan not the one it names, plan does not reproduce it,\nhead not a commit with the certified tree
    Validate --> Refused: not certified (a requirement unmet, audit not passed)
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

Before any outcome after the first write is reported, the plan's bytes are
checked and restored if a retention sweep deleted them as unreferenced
while the anchor or its durable certification was being written
([retention.md](retention.md#deleting-safely-while-writers-run)).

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
| the certification is not certified: a requirement was unmet, or a required audit did not pass | `Refused(NotCertified)` |
| the certification was written for an event other than `push`, `workflow_dispatch`, or `schedule` | `InvalidInput` (and, read back from storage, `policy-uncertified`) |
| a run that claims success but whose evidence fails or was never published | `Refused(EvidenceNotQualified(decisions))` |
| the certification claims an accepted gap, or any cell its plan does not yield | `InvalidInput`: the certification is recomputed from the plan and must match exactly |
| another writer changed the anchor between the read and the write | re-read and decide again by ancestry, at most `ANCHOR_ROUNDS` (5) times, then `Unavailable` |
| the write's response was lost | re-read; if the stored bytes are this envelope, the write counts |

Everything that can refuse is checked before the first write. Promotion
progress (`rb/promotions/`) is never read: an environment's coverage
advances on its own certification, whatever promotion has reached.

## Certification history

The anchor is a mutable pointer: when it advances, the certification it
held is gone from `rb/anchors/`. A plan built on that anchor still names it
(its coverage anchor's `source.certification_sha256` and
`source.plan_sha256`), and a later reader needs to check that certification
even though the pointer has moved. So every advance also keeps
**durable certifications**: immutable copies of the certification's exact
bytes, one per certification and plan, at

```text
rb/runs/anchor-certifications/<environment>/<certification_sha256>/<plan_sha256>.json
```

An advance writes them at two moments:

1. once its certification and plan validate and the plan is stored, its
   own certification, before it tries to move the pointer (so a lost race,
   an `OlderHead` refusal, or a failed pointer write still leaves it);
2. before a conditional write replaces a pointer that loads, the
   certification the pointer holds, under that envelope's own digests (so
   an anchor written before history existed is kept when it moves).

Only the certification is kept, never the envelope: the envelope's
`evidence` observation IDs can differ between two retries of the same
certification, and the bytes cannot. Each write is create-only, and the
same bytes again count as written. A write that fails never changes the
pointer write or the outcome; it is returned in `AdvanceReport::history`
as a `HistoryInterruption` (`Conflict` when different bytes already sit at
the key, `Unavailable` when the store did not finish), and
`certify_attempt` adds it to the environment's `reasons`. A reader that
later cites that claim finds it absent or not verifying, never a
substitute.

### Reading a cited certification

A durable certification is relevant only when a plan cites it, so the
reader starts from the plan: `CoverageCitation::from_plan(plan, environment)`
reads the environment's one `coverage_anchors` row (`None` for a full-scope
row that cites nothing). `cited_certification(citation, policy, head)`
then answers:

```mermaid
flowchart TD
    A[durable claim at the cited digests] -->|present| V[verify the bytes]
    A -->|absent| P{current pointer holds both cited digests?}
    P -->|yes| V
    P -->|no, another certification| M[Unverified: Moved]
    P -->|no pointer| N[Unverified: Absent]
    V --> R[Verified, with covered cells]
    V --> U[Unverified: why]
```

| Check | Fails as |
|---|---|
| the bytes hash to the cited `certification_sha256` | `DigestMismatch` |
| they parse as a version-1 or version-2 certification (and fit the control-document limit) | `Invalid` |
| it binds to the environment's policy: environment, workflow, event, `environments_digest`, policy version | `Binding(problems)` |
| it is certified with every audit passed | `NotCertified` |
| a plan is stored under the cited `plan_sha256` and hashes to it | `PlanMissing`, or `Invalid` for tampered bytes |
| that plan's canonical identity is the certification's `plan_identity` | `PlanMismatch` |
| the certified head is `head` or one of its ancestors | `NotAncestor`, or `AncestryUnknown` when Git cannot tell |

With no durable claim, the current pointer is accepted as a legacy source
(`CitationSource::CurrentPointer`) only when it holds both cited digests; a
pointer holding any other certification is `Moved` and is never borrowed in
its place. A store or Git failure is `Unavailable`, which is not the same as
`Absent`: absence is an answer, an outage is not.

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

### Coverage components

Some cells carry a **maintenance attachment**: registered Bash checks for
a repository script, such as the `sweep` cases for `scripts/sweep.sh` on
`repo-deps`' L1 cells. Such a cell proves two separable things, its owner's
ordinary Cargo work and the script's checks, so its coverage is recorded as
two **components** instead of one whole-cell digest. A change to the script
alone can then rerun just the checks, and an anchor certified before the
checks existed cannot vouch for them.

| Component | Digest over | Changes when |
|---|---|---|
| `ordinary` | the legacy coverage contract of the cell with its maintenance companions removed | anything the cell's whole-cell contract covers changes |
| `maintenance` | SHA-256 of the canonical `{domain: "coverage-maintenance/v1", package, environment, gate, attachments}`, each attachment `{name, recipe, cases, environments, inputs: {paths, identity}}` sorted by name, where `identity` hashes the LF-normalized content of every input file | the script, its fixture runner, any bound input, the case list, the recipe, or where the checks are registered to run |

A required or covered entry for such a cell carries `components`, and its
`contract` is the SHA-256 of the canonical component map. Every other cell
keeps the one-digest shape it always had:

```json
{"package": "repo-deps", "gate": "L1", "contract": "<sha256 of the map below>",
 "components": {"maintenance": "<64 hex>", "ordinary": "<64 hex>"}}
```

A cell that runs only the checks (a checks-only L1, including the one
standing beside a governed `cargo_gap` on WSL2) carries only `maintenance`.

**How an anchor proves a component.** A covered entry with `components`
proves each component whose digest it records. A legacy whole-cell entry
proves `ordinary` alone, and only when its digest equals today's ordinary
digest, which it does for an unchanged cell because the ordinary digest is
computed exactly as the whole-cell digest was before the attachment
existed. It never proves `maintenance`, so an old full-L1 anchor cannot
certify newly added script checks. A cell is inherited only when every
component is proven.

**What the planner does with a partly proven cell.** The diff's own
selection runs as usual. Otherwise, when `ordinary` is proven and
`maintenance` is not, it schedules a focused checks-only cell. When
`ordinary` is not proven it schedules the full gate, and a focused cell the
diff selected is widened to it as anchor policy debt. Evidence that blocks
an inherited component reopens the whole cell. The plan's coverage-anchor
row records the split in `component_coverage`, one entry per
component-bearing required cell:

```json
{"package": "repo-deps", "gate": "L1",
 "selected": {"maintenance": "<64 hex>"}, "inherited": {"ordinary": "<64 hex>"}}
```

`selected` holds the digests this plan's own cell runs, `inherited` the
ones the anchor lends; a component is never in both, and an inherited
digest must be the required one.

**How certification checks it.** `certification_document_for` covers a
component-bearing cell only when each required component is either
inherited under the required digest or selected under it by a cell of this
run that actually does that work. A checks-only cell or a cell narrowed by
a `test_filter` never does the ordinary work, so a focused run never proves
the ordinary component. A missing component refuses the certification
instead of writing a partial one:

```text
repo-deps/L1 on macos-latest has no proof of its ordinary component: this run's cell does not carry it under the required digest and the anchor does not cover it; it cannot be certified as covered
```

Component entries were introduced with certification version 2. A version-1
certification holds whole-cell entries only and is still read; a version-1
document that carries `components` is refused.

## Whole-run reuse

`ci.yml` does not call this library. While the evidence authority is `notes`,
its Python counterpart (`scripts/ci/reuse_validation.py check`) applies the
rules below, and also requires that the previous merge's run finished, before
a push leaves out the environments its pull request tested. Under `r2` a push
plans from the anchors and reuses per-cell evidence instead. The library and
the `reuse` commands decide the same rules for the frozen parity cases.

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

These two commands know only version 1 of that artifact. Hosted CI writes and
reads version 2 with `scripts/ci/reuse_validation.py`, whose receipt also says
which packages the run tested only in part
([When a merge skips Linux](../../docs/topics/ci-cd.md#when-a-merge-skips-linux)).
No workflow calls the commands here, and on a current run they find no receipt.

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
| `anchors certify --run-id ID --attempt N` | `reuse_validation.py certify` | validates one attempt, judges each environment, writes `outcome.json` and each certification, and advances every complete environment's anchor |
| `anchors historical` | — | reports a historical scheduled run's audit-only context; grants no covered cells |
| `reuse check` | `reuse_validation.py check` | decides whole-run reuse and writes `reuse=` and `run_id=` to `GITHUB_OUTPUT` (no workflow calls it) |
| `reuse record` | `reuse_validation.py record` | writes the pull request run's `ci-validation-v1-…` receipt (no workflow calls it) |

A blocked or refused environment, or an anchor that may not move, is
reported in `outcome.json`, on stderr, and in the step summary and is not
an error: the anchor simply stays where it was, and the next scoped
request plans more. An attempt that is not a scoped request exits 1 and
writes no anchor.
