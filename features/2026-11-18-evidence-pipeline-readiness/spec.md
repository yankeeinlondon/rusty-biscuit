---
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed_by: string -> the agent and model used in the spec review
    reviewed_on: date -> the date the spec was reviewed
    review_iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented_by: string -> the agent who implemented the plan
status: human-in-the-loop
reviewed: true
reviewed_by: "codex/gpt-6.2-sol"
reviewed_on: "2026-11-19"
review_iterations: 3
completed: true
needs_rulings: false
created: 2026-11-18
next_spec: 2026-11-13-r2-evidence
related:
  - 2026-11-13-r2-evidence
  - 2026-11-06-rust-evidence-client
  - 2026-11-06-any-host-evidence
  - 2026-11-06-merge-triggered-os-runs
  - 2026-11-06-os-failure-reports
  - 2026-10-27-release-process
  - 2026-11-06-publish-more-channels
  - 2026-10-06-archive-guard-full-tree
  - 2026-11-06-rust-ci-planner
  - 2026-11-17-too-much-work
  - 2026-11-06-python-retirement
  - 2026-10-26-change-detection
  - 2026-11-18-frontmatter-env-include

rulings:
  - id: retirement-environment
    decided_by: Claude (delegated by Ken Snyder)
    decided_on: 2026-11-19
    decision: >-
      CLOUDFLARE_RETIREMENT_API_TOKEN is held in the evidence-operator
      environment, as ruling single-operator-environment of
      2026-11-13-r2-evidence puts every protected evidence credential
      there.

  - id: inbox-report-transport
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      Host submissions wait for ingestion on public evidence/inbox/{id}
      branches, and planners may reuse them from there. The repository
      is public, so a submission may contain only test reports and proof
      files, under a size limit, and never environment dumps or anything
      a credential could leak into; the submission tool enforces this
      before pushing. No private staging area is built.

  - id: submitter-eligibility
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      A repository ruleset on refs/heads/evidence/inbox/** restricts
      creating, updating, and deleting those branches to the Repository
      admin role, the same role that bypasses main's merge rules (today
      only yankeeinlondon). GitHub enforces it at push time, so an inbox
      branch's existence proves an eligible pusher; readers additionally
      confirm through the repository activity API that the pusher still
      holds that role. Adding a merge-eligible person means granting the
      role; the inbox follows. Refines submission-trust-by-merge-rights.

  - id: authority-signal
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      The evidence authority (notes, paused, or r2) is a small file
      committed on main, for example .github/ci/evidence-authority.json,
      changed only by an ordinary merged pull request. Every caller
      reads it from main's latest commit, never from the tree under
      test, so a pull request cannot switch it for itself. An unreadable
      or invalid value means paused; an offline host uses its last-known
      value from main, or paused if it has none. The control document no
      longer lives in the bucket.

  - id: acceptance-repo
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      After r2 Phase 9 confirms nothing uses it, the author archives the
      private repository evidence-store-acceptance (read-only,
      reversible). It is not deleted, so retirement needs no delete_repo
      scope.
implemented: true
implemented_by: codex/gpt-6.2-sol
---

# Evidence pipeline readiness

## Why this exists

The switch from Git notes to Cloudflare R2 stalled during provisioning and
bootstrap. The implementation runner then advanced the plan through later
phases even though their prerequisites had failed. The implementation log
records missing credentials, missing GitHub setup, and workflows that had
to run on `main` before the author had merged them.

This specification defines how to resume safely, what must be in place
before activating R2, and how the change affects the queued work. The
2026-11-19 revision of `2026-11-13-r2-evidence` makes GitHub Actions the sole
writer of evidence. The checked-in workflows and
[ingestion guide](../../docs/cicd/evidence-ingestion.md) describe the staged
implementation. The steps below account for the changes still needed to
reach the approved design.

## Stop the implementation runner at an incomplete phase

The [implementation prompt](../../prompts/_implement/implement-plan.md)
advances the plan from its success hook. A wrapped agent can finish its turn
with exit status zero even when its work is blocked. The hook needs a
positive completion record it can verify before it advances the plan.

- At phase start, the runner opens a new attempt for the current phase.
  The implementation log records the phase number and attempt identifier.
  Earlier attempts remain readable and cannot satisfy the current attempt.
- After all required checks pass, the agent records completion for that
  attempt and cites the checks. When blocked, it leaves the attempt
  incomplete and records the reason, completed work, and the prerequisite
  needed to resume. An interrupted agent may leave no result at all.
- Before any success message, phase bump, staging, or commit, the success
  hook checks the record on disk. A missing, stale, invalid, or incomplete
  record stops the loop with the plan still pointing at the same phase.
  The runner reports the recorded blocker when available.
- For phases the caller has explicitly authorized the runner to commit,
  the signed commit records both the completed work and the next-phase
  pointer. If the commit fails, the runner restores its phase bump and
  leaves the work available for review. On restart, an interrupted phase
  advance must be reconciled against the committed phase and attempt before
  another agent is launched.
- Verify with a stand-in agent that exits zero in three cases: a current
  completion record, a recorded blocker, and no current record. Exercise
  retry with an old completion record and a failed commit. Only current,
  verified completion may advance the plan.

Write separate code and operator phases. A code phase implements and tests
locally. An operator phase starts with a read-only check of its actual
prerequisites, records the target commit and run or resource IDs, and
journals each live change so it can resume. An author merge or one-time
credential setup ends the current automated run. Start a new run after the
author step and verify its result before using it.

Plans name the sensitive variables they need through Claudine's
`env-allow` frontmatter property, as decided in
`2026-11-18-frontmatter-env-include`. The launcher forwards the list.
Presence and permission checks belong at the operation that needs each
credential. A variable required by the whole run can be checked in
`initialize`. Until support lands, pass `--include` for the required names.
Report names and missing capabilities without printing values.

## Plan rules every remaining plan adopts

1. **Declare credentials.** Plan frontmatter `env-allow` lists the sensitive
   variable names its agent needs (`2026-11-18-frontmatter-env-include`).
2. **Separate code, operator and merge phases.** A phase is one of: *code*
   (agent, local, no live writes), *operator* (agent with named credentials,
   live writes, journaled), or *merge* (author only). Live steps never share a
   phase with code.
3. **Preconditions are capability checks.** Each operator phase opens with
   an automated check of what is available, never of which host it is on:
   credentials present *and* holding the needed permissions, environments
   exist, required hosts reachable, the expected commit on `main`. A failing
   check fails the phase before any work and names what to provide.
4. **A failed phase stops the run.** The loop does not advance without a
   current, verified completion record (see above).
5. **`main` is explicit.** A step that needs a workflow or setting on `main`
   names the merge it waits for.

## Credentials and workflow boundaries

Check current setup before applying anything. The November 19 notes report
that the private Standard bucket and the `evidence-operator` environment
were created and that the management secret was stored under
`CLOUDFLARE_API_KEY`. These are observations from the earlier run. Verify
settings and resource identities before reusing them, and use
`CLOUDFLARE_API_TOKEN` where the client expects that name.

| Capability | Credential and location |
|---|---|
| Create or verify the production bucket, lifecycle rule, and bucket tokens | The author uses an account-owned Cloudflare management token with Workers R2 Storage edit access, Account API Tokens read and write access, and the account identifier. Check its policy before applying. It also holds Account Analytics read access (r2 ruling `operator-work-in-actions`). |
| Read evidence and the authority switch | `EVIDENCE_R2_READ_*` repository secrets for hosted readers. A host can opt into a bucket-scoped reader credential in an owner-restricted `~/.rusty-biscuit/evidence-client/config.json`. |
| Write evidence | Bucket-scoped `EVIDENCE_R2_*` in the `evidence-operator` environment, restricted to `main`. Only designated workflows running default-branch code receive it. |
| Check Cloudflare usage | `CLOUDFLARE_METRICS_API_TOKEN` with Account Analytics read access, plus `CLOUDFLARE_ACCOUNT_ID`. The [monitoring workflow](../../.github/workflows/evidence-monitoring.yml) reads these from `evidence-operator` and passes the token under the name the client expects. Status is reported as unavailable if metrics cannot be read. Monitoring stays outside the merge gate. |
| Publish the bootstrap client and run the approved release path | Set the Release App ID and bot login as repository variables. Store `RELEASE_APP_PRIVATE_KEY` in the two protected environments that use it, `client-bootstrap` and `evidence-operator`. Update setup documentation to match. Follow the [Release App permissions guide](../../docs/releases.md#create-and-install-the-app). |
| Run GitHub operations from a host | Use existing Git credentials for the code and submission pushes. Where a plan calls GitHub's API or dispatches workflows, verify the authenticated `gh` identity and the required repository access. |
| Retire the old Cloudflare service | A short-lived, account-owned `CLOUDFLARE_RETIREMENT_API_TOKEN`, created by the author immediately before the approved retirement run and revoked immediately after, read only by the retirement command (r2 ruling `retirement-token`). Which protected environment holds it is not yet ruled. |

The author creates the bucket tokens and installs the GitHub secrets once.
This step needs no new GitHub App. Bootstrap and releases still need the
Release App. Reuse the existing bucket after confirming Standard storage,
private access, and the expected lifecycle configuration. The
[bucket checker](../../scripts/check-evidence-bucket.sh) can add the
14-day grace rule for superseded evidence when it is the only missing
setting. A bucket-scoped object token covers object access. Inspecting or
changing bucket settings requires account-level access. [Cloudflare R2 token permissions](https://developers.cloudflare.com/r2/api/tokens/)

At initial setup, keep the management credential with the author. After
bootstrap, the dispatched live check and migration use the protected bucket
writer. The metrics credential stays separate. Reader access is optional
for hosts and follows the host file contract. Test rigs return results to
the caller that requested them and need no bucket credential. Remove
automatic writer enrollment and direct host writes from the R2 recovery
plan. Revoke any previously issued host writer tokens once their retained
work is accounted for.

### Missing configuration and authority

Treat an all-empty credential family as absent in both the Python launcher
and the Rust client. A partially populated or invalid family reports which
configuration is incomplete, without falling back to another credential.
Preflight verifies a read through the intended credential and reports
whether it is missing, rejected, or working. Fork CI runs its scheduled
checks without evidence reuse. Its results stay with its own run.

The same empty environment can occur before setup or after somebody deletes
a secret. Deployment must establish when a caller without a confirmed
authority reading should stop using Git notes. The choice of signal is in
[Open Questions](#open-questions) and must be settled before note publication
is paused. The bucket's control document continues to select the authority
for callers that can read it.

During bootstrap, an unconfigured caller can use the legacy notes path
when repository deployment explicitly permits it. After the transition is
staged, a caller unable to read authority honors local execution constraints,
retains newly produced results, and runs cells it cannot otherwise prove.
It cannot read or publish legacy environment notes in this case. Required
hosted readers surface the setup error, preserve artifacts, and withhold
certification and release. A blocking planning job still produces the
conservative execution plan and the merge gate continues to fold actual job
conclusions. A credentialed caller follows the bucket's `notes`, `paused`,
or `r2` state. Verify missing, empty, partial, unreadable, and valid
configuration before and after requiring bucket access. [Current authority contract](../../evidence-client/docs/cutover.md)

## Accept host evidence through GitHub

This is an intentional change to the original R2 host-writer design.
Pre-push, `ci-seed`, and `cross-check` submit evidence to GitHub using
`evidence/inbox/<id>` branches. Protected default-branch code validates the
submission and writes R2. Planning may reuse a pending submission only
after applying the same eligibility and evidence checks. The two inbox
decisions in [Open Questions](#open-questions) must be settled before the
implementation promises that reuse.

```mermaid
flowchart LR
    Rig[Test rig] -->|returns test results| Host
    Host -->|submits an evidence bundle| Inbox[GitHub submission]
    Inbox --> Verify[Verify identity, commit, and evidence]
    Verify -->|verified data| Plan[Canonical CI plan]
    Verify -->|protected ingestion| R2[(R2 evidence bucket)]
    R2 -->|verified stored evidence| Plan
```

- Each submission binds immutable evidence to the repository, tested commit
  and tree, package, environment, check, and test filter when applicable.
  Bind the authenticated GitHub submitter to the exact accepted branch
  object and check current eligibility on each use. The commit's author or
  signature does not establish who submitted the bundle. Eligibility
  identifies who is trusted to submit results. The evidence checks verify
  their consistency and completeness.
- Verify against the canonical plan and the existing qualification rules,
  including the report and completion records and their digests. Preserve
  same-environment reuse and the existing exact-tree exception for narrowed
  test-input cells. Apply existing failure and retry ordering across pending
  and stored results. A verified pending pass cannot hide a newer unresolved
  failure. The planner records the selected source and identity for audit
  without generating a second plan.
- For PR reuse, bind the evidence to the appropriate same-repository PR
  and verify the tested source or merge tree under the existing rules.
  Once the tested commit is reachable from `main`, use main placement and
  the existing promotion checks. Keep unmatched submissions pending while
  they remain eligible. Inbox submissions can supply observations only.
  Certification, release authorization, and promotion keep their existing
  workflows and evidence requirements.
- Fetch submission objects as data. Protected jobs check out only trusted
  default-branch code. Set explicit input limits using the existing
  observation and hosted report bounds, with a bounded listing and
  download per plan. Reject malformed inputs with a reason. If a source is
  unavailable or the reader cannot finish verification within the bounds,
  execute the unproved cells. Keep the failure visible in the summary.
- Keep the local bundle until GitHub acknowledges the submission. Define
  the push and retry behavior for both an accepted code branch with no
  submission and a submission whose code branch did not land. Reuse the
  same submission ID on retry. Submit the create-only ref before the code
  branch moves, but wait for GitHub to confirm the matching PR or main
  context before reusing it. Record acknowledgments and rejections.
  Scan for pending submissions on CI completion and on a protected manual
  recovery run so a standalone seed can be ingested even when its push
  starts no CI. Make publication retry-safe and remove a branch only after
  its exact object has been acknowledged and its records are durably
  discoverable. Read eligible inbox candidates before R2 so planners can
  still find an ingested submission after its branch is removed. If a ref
  disappears during a read, retry the lookup within the same bounds.
  Set a bounded retention and cleanup policy for abandoned
  submissions. Audit existing branch-push workflows and exclude
  `evidence/inbox/**`, including [PR health](../../.github/workflows/pr-health.yml).
  Ingestion never starts from a plain inbox branch push.
- Test a submission available before planning, a missed ingestion trigger,
  a transient write failure, a retry after acknowledgment, a moved or
  rejected submission, and a reader without bucket access. Confirm that
  newly ingested results, including failures, feed the same coverage audit
  and certification as hosted results. Run workflow fixtures before any
  necessary live exercise.

> **Review note.** The earlier draft assumed the planner could infer who
> may merge from repository roles and branch rules. GitHub documents those
> as separate inputs and withholds ruleset bypass actors from callers
> without ruleset write access. A general merger-eligibility calculation
> from ordinary workflow read permissions is therefore unproven. The draft
> also assumed deleting a submission branch would make its reports private
> and recover storage. On a public repository, readers can copy data while
> the branch exists. Choosing a transport now avoids embedding that
> exposure in planning, retries, and cleanup. [GitHub repository activity API](https://docs.github.com/en/rest/repos/repos#list-repository-activities) · [GitHub ruleset API](https://docs.github.com/en/rest/repos/rules#get-a-repository-ruleset) · [Rusty Biscuit repository](https://github.com/yankeeinlondon/rusty-biscuit)

## Resume and activate

The existing R2 plan's phase pointer has advanced past missing checks. Reset
it to the first incomplete checkpoint when the plan is revised. Keep the
implementation log and retain qualifying evidence for checks that already
passed.

```mermaid
flowchart TD
    A[Fix phase completion and stage code] --> B[Author provisions and merges bootstrap code]
    B --> C[Prove the client at the merged commit using notes]
    C --> D[Publish five client assets and generate the pin]
    D --> E[Author merges the pin and any remaining activation code]
    E --> F[Run protected live checks and rehearse migration]
    F --> G[Pause notes, drain, import, and activate R2]
    G --> H[Consolidate callers and verify recovery]
    H --> I[Author authorizes retirement]
```

1. **Prepare code and author setup.** Fix the phase completion contract
   and stage the credential handling, bootstrap, monitoring, and operator
   workflows. Implement and test cutover commands before scheduling their
   operator run. The author verifies the bucket and lifecycle rule, creates
   bucket credentials, installs the GitHub settings, and configures the
   Release App. Verify the two environment branch policies and secret names
   before dispatch. Check rig access with non-interactive authentication and
   reuse qualifying per-environment proof.
2. **Merge bootstrap code and prove that revision.** The author merges the
   branch. Bootstrap uses notes and requires a successful post-merge CI run
   at the exact source commit. Confirm the old verifier can prove all four
   environments at that revision. Pre-merge proof counts only if the old
   verifier accepts it for that commit or tree under its existing contract.
   Seed only the missing environments and recheck if the merge changes the
   tree. Keep the source commit stable across the bootstrap build, verify,
   and publish jobs. [Bootstrap workflow](../../.github/workflows/evidence-client-bootstrap.yml)
3. **Publish and pin the client.** Dispatch the bootstrap distribution build
   from `main`, then pass its actual run ID to the bootstrap workflow.
   Verify the five release assets, checksums, and provenance. Check
   `--version` and compatibility in all four environments, including the
   installed Linux binary under WSL2 without Cargo. Generate the pin from
   those assets. The author merges the pin and any remaining activation
   code. Approve inbox admission and report transport before enabling them.
   Dispatch workflows from `main` once their definitions and inputs are
   available there. [GitHub manual workflow dispatch](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow)
4. **Run protected operator checks.** Dispatch monitoring. Run the one
   `just test-real` conditional-write acceptance check in a protected
   main-only job. It verifies create-only writes, exact ETag replacement,
   and stale ETag rejection under that run's disposable keys, then removes
   only those keys. It reports runtime behavior independently of the
   four-environment portability proof. Use the parent R2 spec's existing
   estimates for cost and capacity. Inspect actual retained bytes, release
   pins, and account usage before activation. A separate performance spike
   is unnecessary.
5. **Pause, reconcile, and activate.** Use a protected main-only operator
   workflow with the bucket writer to update the cutover document by
   conditional write. Require the merged pin, runtime proof, tested inbox
   path, migration comparison, retention and capacity evidence, and an
   explicit inventory of note publishers. Deploy the approved signal for
   callers without bucket access, set `paused`, and drain in-flight note
   writers. Fix the final note refs and tested plan at the admitted
   `main` head. Import and reconcile with the durable journal. Stage
   outstanding host bundles for submission and account for reports that
   the hosted importer cannot recover. If the head or note refs move,
   reconcile again against the new inventory before activation. Switch to
   `r2` only after the checks pass. Resume using the recorded state if a
   run stops before or after the switch. Replay submissions and hosted
   artifacts, certify from validated evidence, and verify that an R2-only
   failure stays visible. Preserve historical note refs and the scope note
   until its owning planner change. Rehearse export with isolated data
   before activation. A rollback to notes requires export and reconciliation
   of post-activation R2 evidence before re-enabling note readers. [Migration and rollback contract](../../evidence-client/docs/cutover.md)
6. **Consolidate after activation.** Remove the replaced Python callers
   after checking that every live caller uses the new authority and can
   recover after a missed ingestion run. Keep recovery and historical
   fixtures. Update the CI, distribution, release, and evidence operations
   documentation and relevant repository skills alongside the change.
   Record any change from the earlier writer-secret and rig assumptions in
   the R2 implementation log.
7. **Retire the old service after author authorization.** Inventory the
   exact Cloudflare resource IDs before deleting old code or configuration.
   Build a dry-run inventory and a resumable deletion command in a code
   phase and have the author merge the retirement workflow and code before
   dispatch. The protected retirement run requires reconciled migration, live
   recovery proof, current release pins and zero live references. Check
   identity and ownership again, then delete only the approved legacy
   resources. Record an already absent resource as such. Stop on a mismatch
   with the journal intact, and recheck the production bucket and unrelated
   resources afterward. The author revokes the retirement credential.

The retirement inventory observed the `evidence-store-development` Worker,
its D1 database, and its R2 bucket. It reported no
`evidence-store-restore-test` resources. Require exact names and IDs for
deletions and keep the `rusty-biscuit` D1 database, production R2 bucket, and
historical Git notes. Worker rate-limit configuration goes with the Worker.
Empty the verified old bucket before deleting it. Preflight the permissions
for the exact Worker, D1, and R2 operations, including object deletion. Revoke
only proven legacy-exclusive credentials. The author handles user-owned
tokens. An inventory that cannot establish ownership leaves that resource
untouched and reports the unresolved cleanup.

## Downstream work

Use the later revisions in the owning specs when revising plans. A plan
file alone does not establish that the current scope is planned. Reconcile
its scope and checkpoints before changing lifecycle status.

| Spec | Remaining work |
|---|---|
| `2026-11-06-rust-evidence-client` | Superseded by the R2 client. The R2 feature points to any-host evidence as its successor. |
| `2026-11-06-any-host-evidence` | Replan on the R2 contracts and protected inbox. Reuse the shared verifier and preserve environment matching. Resolve the ownership of the new proof format in that spec before planning it. |
| `2026-11-06-merge-triggered-os-runs` | Finish independent environment certification, Windows and WSL2 admission, the admission and post-merge records, and infrastructure retry. That spec replaces the currently scheduled nightly with a manual re-check in the post-merge queue. Its plan owns changes to schedule and recovery wording. |
| `2026-11-06-os-failure-reports` | Its schema owns immutable run records in `rb/runs/{run_id}/{attempt}/`. Protected ingestion copies the admission and post-merge records. Coordinate their producer and reader contracts, and provision that feature's dedicated GitHub App when it is ready. |
| `2026-10-27-release-process` | Use the approved draft Release PR. This feature owns version-independent tests, the draft PR's content, and the guard that lets release-only edits reuse existing proof. The author accepts the PR before publication. The later ruling removes the manual release preparation CLI. Prove the approval path before enabling ordinary publication under R2. The separately authorized client bootstrap remains a one-time step. |
| `2026-11-06-publish-more-channels` | Confirm npm and PyPI publishing prerequisites before its live phases. Channel setup is separate from R2 readiness. |
| `2026-11-06-rust-ci-planner` | Replan around R2 plan storage and the context index. Keep the scope note until the new lookup is deployed. Switch the canonical planner's callers together and keep manual re-check behavior aligned with the merge-triggered work. |
| `2026-11-06-python-retirement` | Refresh the inventory after R2 consolidation and planner migration. Avoid porting retired code or depending on the removed release CLI. |
| `2026-10-26-change-detection` | The advisory CLI can proceed without the Rust planner. The existing worth-it check may use available local or R2 reports and records insufficient data as a valid outcome. Its cross-OS proof uses post-merge execution. |

## Open Questions

### How does GitHub establish who may submit reusable evidence?

**Decided (ruling `submitter-eligibility`): option 1,** a ruleset limiting
`evidence/inbox/**` to the Repository admin role. The analysis below is kept
as the record.

The author decided that trust follows current eligibility to merge into
`main`. Repository activity can identify who pushed a particular branch
object. Permission data and bypass rules do not by themselves establish
whether anyone with write access meets the intended trust policy. Decide how
GitHub represents and enforces eligibility before allowing an unmerged
submission to count.

1. **Use a GitHub role to govern inbox branch creation.** Restrict who can
   create and update the submission namespace, and use that same role as
   the repository's definition of merge-eligible evidence submitters.
   Verify the exact branch object and actor's current eligibility on read.
   Check delegation and revocation with the credentials each reader will
   actually use. **Pros.** GitHub enforces admission and the role stays in
   repository settings. **Cons.** This requires the author to align the two
   policies and decide how role changes affect pending submissions. [GitHub rules for branch creation and updates](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)
2. **Inspect live repository permissions and rules from a protected job.**
   Define the exact supported policy and issue a verifiable acceptance
   record bound to the submission. **Pros.** Eligibility can follow a
   richer merge policy. **Cons.** Reading bypass details requires greater
   access, and PR planning can only reuse a submission after the protected
   job issues its record. Rules outside the supported policy would leave
   evidence unproved.
3. **Require author approval of the exact submission.** **Pros.** The
   approval is unambiguous and needs no inference about GitHub rules.
   **Cons.** It adds a manual step to ordinary seed and pre-push reuse.

**Recommendation.** Use a GitHub-enforced inbox role if the author can
define it as the same live role intended by the merge-rights decision.
Verify the live policy with the planner and ingestion credentials before
enabling reuse. If the two roles cannot be aligned, bring the choice back
to the author before relying on pre-ingestion results.

### Where can host reports and proof wait for ingestion?

**Decided (ruling `inbox-report-transport`): option 1.** Public inbox
branches carry only test reports and proof files, under a size limit, checked
before push. The analysis below is kept as the record.

The public branch proposal gives planners early access to bytes. It also
allows public copying of any reports committed there. Deleting a branch
later cannot reverse that disclosure. Hosted artifacts follow repository
read access, so moving the same bytes to Actions artifacts in the public
repository does not establish a private staging area. [GitHub artifact access](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/download-workflow-artifacts)

1. **Use public branches for material approved for public exposure.**
   Specify the permitted data and enforce size limits before push. **Pros.**
   Minimal infrastructure and immediate verification. **Cons.** Reports
   that require private handling cannot use this route. Branch deletion
   does not guarantee removal from clones or immediate storage recovery.
2. **Keep a small submission manifest in Git and stage reports privately.**
   Authorize staging separately from the production bucket writer. Bind
   the manifest to the immutable staged bytes and require the same checks
   for both readers. **Pros.** Keeps Git history small and preserves
   private reports and Actions-only production writes. **Cons.** Requires
   a separate staging and retention mechanism, plus a verified read path
   for each planner that should reuse pending evidence. Hosts that lack
   staging access need a clear fallback.
3. **Wait for protected ingestion before using private submissions.**
   Keep report bytes off public branches. Planners run affected cells until
   protected ingestion verifies and publishes the reports. **Pros.** Simple
   planner access and a single store for reusable evidence. **Cons.** Still
   needs a private delivery path to ingestion, and an early CI run may
   repeat passing host checks.

**Recommendation.** Use a small manifest and private staging if early reuse
is required for private reports. It preserves the author's reuse goal and
the production bucket boundary. Settle the staging access model before
committing to early reuse for PR planners or hosts without a reader.

### How do callers without bucket access know when to stop using Git notes?

**Decided (ruling `authority-signal`):** a file committed on `main`, read
from `main`'s latest commit by every caller. The analysis below is kept as
the record.

Today, the launcher can select Git notes when it finds no bucket
configuration. Once R2 accepts writes, that fallback can overlook failures
recorded only in R2. The same problem affects a host with no reader
credential and a workflow that unexpectedly receives empty secrets.

1. **Publish a deployment requirement on the protected default branch.**
   Stage it after bootstrap and before pausing notes. Hosted jobs and
   updated host tools read it from trusted default-branch state. When
   they cannot verify that state, they withhold legacy note reuse and
   publication. **Pros.** One discoverable signal without distributing
   reader secrets or duplicating the bucket's current authority.
   **Cons.** Host tools need a trusted, fresh read and a clear offline
   fallback. Previously installed hooks need to be upgraded or fenced
   off before the pause.
2. **Require explicit local permission to use notes during bootstrap.**
   Remove automatic legacy fallback from upgraded callers and grant
   temporary permission only where setup and bootstrap need it.
   **Pros.** No new remote lookup. Unknown authority stays conservative.
   **Cons.** Setup must track and retire every temporary permission.
   Callers without credentials cannot discover cutover on their own.

**Recommendation.** Publish the default-branch deployment requirement.
It gives hosted jobs and hosts a shared way to stop falling back during
cutover and later outages. Keep the requirement enabled until any
authorized rollback has exported and reconciled R2-only evidence.

### Should the legacy acceptance repository be deleted?

**Decided (ruling `acceptance-repo`): archive it** after Phase 9 confirms nothing
uses it. The analysis below is kept as the record.

The Cloudflare cleanup can finish without deleting
`evidence-store-acceptance`. Repository deletion is a separate author
action with a different permission and may remove historical acceptance
records.

1. **Keep or archive the repository after confirming that nothing uses it.**
   **Pros.** Preserves historical records and avoids expanding the
   retirement credential. **Cons.** Leaves a legacy repository to track.
2. **Have the author delete it after an inventory and any needed export.**
   **Pros.** Removes an unused repository. **Cons.** Requires explicit
   authorization and risks losing records omitted from the export.

**Recommendation.** Archive it if the ownership and live-reference checks
pass. The R2 cutover gains nothing from deletion, and the author can still
review the historical records.
