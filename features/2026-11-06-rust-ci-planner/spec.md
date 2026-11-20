---
kind: feature
name: rust-ci-planner
date: 2026-11-06
status: human-in-the-loop
depends-on:
  - 2026-11-13-r2-evidence
next_spec: 2026-11-06-python-retirement
related:
  - 2026-11-06-any-host-evidence
  - 2026-11-18-evidence-pipeline-readiness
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
reviewed: true
reviewed_by: "codex/gpt-6.2-sol"
reviewed_on: "2026-11-19"
review_iterations: 0
implemented: false
needs_rulings: false
rulings:
  - id: planner-package
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      A dedicated `ci-planner` library and `ci-planner-cli` package area, approved for versioned GitHub Release assets only (every package-manager channel disabled), mirroring rust-evidence-client's `evidence-cli-distribution-approval` ruling; CI's prebuilt planner carries none of repo-deps' other dependencies.

  - id: plan-context-lookup
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      A reader finds the plan for a complete planning context through an
      immutable R2 context index object, plans/context/sha256/{context-
      digest}.json, naming the plan digest and envelope version. Only
      GitHub Actions writes it, create-if-absent; a second write naming
      a different plan digest for the same context is a detected
      conflict. Workflow artifacts are not the lookup.
  - id: planner-windows-target
    decided_by: Ken Snyder
    decided_on: 2026-11-19
    decision: >-
      ci-planner-cli publishes no native Windows release asset,
      consistent with r2 rule 22. CI planning jobs run on Linux, WSL2
      uses the x86_64 GNU Linux asset, and a native Windows host's hook
      compiles the in-process library; L1 on all four environments still
      proves portability. Add a Windows asset only if a native Windows
      CI job ever needs the prebuilt planner.

  - id: plan-publication-path
    decided_by: Claude (delegated by Ken Snyder)
    decided_on: 2026-11-19
    decision: >-
      The scope job stays read-only and hands its plan to the protected
      ingestion path, which alone writes plans and context index objects
      to R2; conflict markers live under rb/plans/conflicts/. This
      follows actions-central-writer and keeps writer credentials out of
      ci-gate jobs.
---

# Port the planner to Rust

## Revision of 2026-11-19

`2026-11-06-rust-evidence-client` is abandoned; `2026-11-13-r2-evidence`
absorbed it and is now this spec's prerequisite. r2 retires the Cloudflare
Worker evidence store in its last phase and, by its 2026-11-19 rulings, makes
GitHub Actions the only writer to R2 (`actions-central-writer`): hosts and test
rigs submit `evidence/inbox/{id}` branches that a protected ingestion job
verifies and writes (`submission-trust-by-merge-rights`), and planning reads
open inbox submissions as well as R2 (`planning-reads-inbox`). The
`2026-11-18-evidence-pipeline-readiness` audit rated this spec "re-plan
storage and gating". This revision changes the body as follows; the
`planner-package` ruling is unchanged.

- **Plan storage moves to R2.** The Worker plan-record API, its D1 migrations,
  the `/retention/certificates` plans block, and probes of the Worker's
  retention README cannot exist. Plan bytes are stored as content-addressed
  objects at `plans/sha256/{digest}` (the key and `put_plan` already exist in
  `evidence-client`), written only by Actions. A reader finds a plan by its
  context through an immutable R2 context index object (ruling
  `plan-context-lookup`). See *Plan
  storage and scope-note cutover*.
- **Hosts publish through submissions.** The hook's scope publication, which
  today writes `refs/notes/ci-local/scope`, travels in the host's inbox
  submission; it never writes R2.
- **Planning reads inbox submissions.** Evidence verification consults open
  submissions as well as R2, through the shared client.
- **Contract re-baselined.** Decision application is specified against the
  real `VerificationResult`, which carries no plan, base, head, or tree
  identity. See *Discovery and library boundaries*.
- **Caller inventory extended** with r2's new planner callers.
- **"Nightly" selection is now "post-merge" selection** throughout: there is
  no nightly schedule (`2026-11-06-merge-triggered-os-runs`, ruling
  `no-nightly`); the push to `main` and a manually dispatched re-check of
  `main` share the post-merge queue.
- **No Windows release target** (ruling `planner-windows-target`).
- **Cutover is all-or-nothing,** and the non-code preconditions for bootstrap
  are stated (see *Cutover* and *Non-code preconditions*).

The neighboring implementation plan (`plan.md`) still describes the Worker
and a Windows asset. Reconcile its phases with this specification before
executing them.

## Why

[`scripts/ci/affected_scope.py`](../../scripts/ci/affected_scope.py) decides
which packages need validation and what each job must do. It is about 6,000
lines with an 11,000-line test file, and it is the hardest part of the system to
read or change. The R2 evidence prerequisite moves verification and
observation storage to Rust. This feature moves the remaining planning
and scope-receipt transport.

A **cell** is one Cargo package, execution environment, and required activity
(the `gate`, such as lint, compile checking, or a test tier). A package area
groups packages for presentation and job dispatch; it is never the stored cell
identity. One canonical resolved plan describes every required cell. Hosts and
CI consume that plan rather than independently deciding what to run.

## Outcome and boundaries

- One Rust planning library serves the hook, local commands, and CI. Its CLI is
  a thin adapter; callers in Rust use the library in-process.
- A valid published selection supplies ordinary change-based scope without
  repeating package discovery. Post-merge scope also requires fresh proof
  for any work it inherits from prior runs.
- The shared evidence library verifies current R2 records and open inbox
  submissions before deciding which selected cells can reuse results.
- Scope publication moves off `refs/notes/ci-local/scope`, the last remaining
  production Git-note path, into R2. Only GitHub Actions writes R2; a host's
  plan reaches it through the host's inbox submission.
- The replaced planner and its obsolete Python tests are deleted only after all
  production callers and required coverage have moved.
- Rules and command behavior are documented in `docs/` for developers new to
  this repository.

This is a behavior-preserving port. Writing down a rule and asking whether it
is needed does not authorize deleting live policy. Classify each rule as live
policy, a still-needed compatibility measure, or demonstrably unreachable code;
record the evidence for removal in the implementation log. Policy changes need
an explicit separate decision and their own expected outputs, so they cannot
be disguised as parity fixes.

The prerequisite, `2026-11-13-r2-evidence`, owns qualification,
whole-run validation reuse, post-merge anchor verification, credentials, inbox
submission and ingestion, the evidence authority switch, and report storage. This feature consumes those interfaces. The related
`2026-11-06-any-host-evidence` can broaden qualification independently; compare
planners against the same pinned verifier behavior, not against different
stages of that feature. New event scheduling is outside this port. Preserve the
environment table and policy present at implementation time, including any
separately landed scheduling changes.

Symbol-level change analysis remains outside scope, owned by
`2026-10-26-change-detection`. General retirement of the remaining Python tools
belongs to `2026-11-06-python-retirement`; this port must not leave executable
Python planning behind for that successor to remove.

## Preserved planning contract

Document these rules before porting them, using the current
[CI topic guide](../../docs/topics/ci-cd.md),
[test-input rules](../../docs/cicd/test-inputs.md), environment table, and frozen
planner outputs as authorities. These are the minimum inventory, not a license
to omit other live branches discovered in the code.

| Concern | Required behavior |
|---|---|
| Event scheduling | Only scheduled environments own cells. Deferred and already-proven environments stay distinct. An environment retained solely to build archives owns no execution cells. Preserve manual full-workspace requests, the `ci:all-os` override, and verified pull-request reuse on pushes. An event name supplied by a caller is not proof that its work passed. |
| Changed inputs | Preserve source ownership, embedded inputs, narrowed tests that read changed files, explicitly declared cross-package source inputs, CI suite ownership, and prompt exclusions. A manifest, lockfile, documentation file, or Just recipe does not become a blanket full-workspace trigger. |
| Dependencies | Report unchanged direct reverse dependencies by package name, without selecting their areas or cells. Compile their required targets inside the changed package's scheduled Linux check cell. Such a check cannot reuse package-only evidence. Do not select ordinary dependencies or transitive reverse dependencies. |
| Compile and test coverage | Preserve target kinds, features, filters, backends, companions, native prerequisites, build identities, archive producers/consumers, and the restricted L1-to-check substitution. A reused cell remains in the plan with its proof. |
| Post-merge coverage | Preserve per-environment anchors, missing-anchor full coverage, coverage-contract changes, and reopening inherited cells when the verifier finds a qualifying failure or conflict. Evidence changes can therefore require a different post-merge selection. This covers both the push to `main` and a manually dispatched re-check of `main` (there is no nightly), which share one post-merge queue. |
| Gaps and skips | Preserve governed capability gaps as distinct from passes, the plan's skip-policy snapshot, and producer completion requirements. No report is still missing proof even if a skip approval names the test. |
| Constraints | After verifying evidence, enforce the host's explicit execution bans on work it still owes. The same selection can serve a host with a ban and one without it. Never publish a host's bans as shared scheduling policy or let an outage override them. |
| Release readiness | Validate the requested package list and apply release eligibility before selecting all four environments. Preserve Linux-only lint and checks, the release-specific output, and rejection of incompatible event, diff, evidence, and constraint inputs. Release authorization verifies its own evidence. Preserve the release-guard call that `affected_scope.py` makes for pull-request and post-merge planning (`2026-10-27-release-process`, ruling `guard-planner-placement`). See [Release planning](../../docs/cicd/release-planning.md). |
| Dispatch | Derive rows, build owners, preflight runners, summaries, and legacy workflow outputs from the same plan. Preserve row-count and serialized-output limits and refuse an invalid plan before emitting runnable output. |

For example, a push already proven by its pull request must not acquire a
Linux dependent-check cell after Linux has been removed from cell-bearing
environments. Freeze the `a816f1447` regression as a self-contained fixture:
a changed library, an unchanged direct consumer, and no example or bench
targets. Test the repaired behavior, not a historical failing output. Also
cover a Linux archive producer that exists solely for WSL2; its presence must
not enable a Linux check cell.

## Discovery and library boundaries

Use Cargo metadata as the authority for workspace membership, declared
targets, and dependency declarations on a selection miss. Run
`cargo metadata --no-deps --offline` and construct edges between workspace
members as the current planner does. Use `sniff` for repository discovery
and area derivation from those members' manifest directories, including
nested areas. A tool-free plan hit uses the package and area records already
in the plan.

Use in-process `gix` for Git reads and `biscuit-hash` for identities. Reuse the
evidence client's canonicalization and compatible hashing where the existing
contract requires them; changing the implementation language does not authorize
changing canonical bytes, numeric handling, Unicode escaping, or digests.

Keep selection, plan validation, evidence application, and workflow projection
as explicit library operations. Evidence application, replacing the current
`--apply-to` operation, receives an already resolved plan and verified decisions;
it reads no manifests, environment table, or current policy and selects no new
work. Reject decisions for unknown cells or the wrong plan/context. Derive
rows and outputs again after applying evidence. The shared verifier remains
the only authority on whether evidence qualifies.

In the `evidence-client` library, [`VerificationResult`](../../evidence-client/lib/src/qualification/mod.rs)
returns one decision per requested cell in request order, accepted evidence,
rejections, blockers, and the gate-input policy digest. The result's
`consulted` entries record the R2 index and legacy keys it read and their
versions, including known absences. The planner binds the result to the
selection digest, planning context, and exact requested cell list at the
point of verification. It checks the policy digest and the complete decision
list before applying anything. Accept reuse only for cells whose decision
accepts it. The same binding applies across a process boundary. A bare
serialized result cannot authorize reuse.

The existing [evidence authority switch](../../docs/cicd/evidence-ingestion.md#the-evidence-authority)
controls reuse and publication. Cutover requires R2 authority. After
cutover, `paused` and an unreadable or unexpected authority disable shared
reuse and publication. Retain artifacts and plan required work, using full
coverage for scheduled post-merge environments without verified anchors.
The planner does not restore reads from retired notes.

Inventory every command, import, and caller before replacement. Include the
hook, `just ci-local`, plan display, CI scope and promotion jobs, seed and
cross-check tools, build-key and workflow projection consumers, contract
tests, and remaining Python helpers.
Also account for the evidence workflows and shared policy file:

- `.github/workflows/release-publication.yml` (calls `affected_scope.py
  --release-packages-file` to resolve a release-readiness plan);
- `.github/workflows/evidence-client-bootstrap.yml` (same mode, for the
  one-time client bootstrap);
- `scripts/ci/evidence_client.py authority`, read by the planner and by
  `ci.yml`, `evidence-ingest.yml`, `release-publication.yml`,
  `distribute-binaries.yml`, and `evidence-maintenance.yml`;
- `scripts/ci/gate-input-policy.json`, read by both `affected_scope.py` and
  `evidence-client`'s `git_inputs` policy; it stays one shared file with one
  digest, never two copies;
- the protected evidence ingestion job, which validates and publishes
  submitted selections.

Record each replacement or justified retirement in the implementation log,
including imports of planner-only helpers and resolved-plan version checks.
Preserve arguments and output for each retained entry point. This includes
deletion and rename information and NUL-delimited argument files for paths
containing spaces or newlines.
Use separate streams for machine JSON and diagnostics. Render human terminal
output with `biscuit-terminal`. Malformed input fails before it can emit
a plan. Write plan files atomically after validation.

## Reusing a published plan safely

**Reader's note:** a commit alone does not identify a plan. The same commit can
be planned for a pull request, a proven push, a manual run, or different
post-merge anchors. Reusing a plan without its context can silently omit required work.
Likewise, an earlier reuse decision is not permanent proof: a later qualifying
failure can require execution.

Separate the published selection from evidence decisions and host execution
constraints. Persist a validated selection document, with enough immutable
context to rebuild its execution decisions. Validate every retrieved document
against supported versions before it can reach dispatch.

A plan lookup binds at least:

- Stable repository identity, target integration ref, base, head, head tree,
  and a digest of the complete change inventory, including deletions and
  rename sources. Derive publication inputs from the committed tree and
  trusted event or push context. A caller-supplied partial list can serve a
  local diagnostic but cannot publish under a computed-diff context. An
  explicit full-workspace request, an empty diff, and an unavailable base
  have distinct identities.
- Event, all-environments/full-workspace options, and the verified whole-run
  proof that removed any already-proven environments.
- Planner/policy identity, relevant environment and coverage contracts, plan
  schema, and build-key contract versions. Include the planner implementation
  and its selection inputs in policy identity. Builds of the same
  implementation share an identity across platforms. Hash the actual policy
  inputs so edited worktree policy cannot borrow a committed selection.
- The effective gap and skip approval state at the trusted policy evaluation
  date. Record the date and the next policy boundary, if any. Key on the
  effective state so identical policy remains reusable on consecutive days.
  Recalculate when an approval becomes effective or expires.
- For post-merge selection, the verified anchor for each scheduled
  environment and the evidence state used to decide inherited and reopened
  cells. Revalidate whole-run proof before omitting proven environments.
  For inherited cells, recheck current evidence through the shared verifier,
  including the discovery of new inbox submissions and changes in submitter
  eligibility. A list of previously consulted R2 keys cannot detect a new
  inbox submission. If the prerequisite exposes no complete freshness check
  for inherited coverage, calculate post-merge selection afresh. A lookup
  hit for ordinary selection can still verify and apply current per-cell
  evidence without rediscovering packages.

Release-readiness mode calculates separately from its validated candidate
list and the given commit's eligibility policy. It publishes no reusable
selection lookup. The release workflow can continue storing its resolved
plan by digest when recording authorization.

A hook plan with ordinary pull-request environments cannot satisfy an
all-OS override. A plan for one integration base cannot satisfy another base.
Unsupported versions, missing context, failed integrity checks, and incompatible
policy yield a named cache miss and a fresh calculation. Dirty-tree previews
may be useful locally but cannot publish reusable committed-tree plans.

```mermaid
flowchart TD
    Request[Repository and planning context] --> Proof[Check proof that can change scope]
    Proof --> Lookup{Compatible selection with valid scope proof?}
    Lookup -->|yes| Load[Load validated selection]
    Lookup -->|no or lookup unavailable| Select[Calculate and validate selection]
    Load --> Verify[Verify current evidence for selected cells]
    Select --> Verify
    Verify --> Apply[Apply decisions and local execution bans]
    Apply --> Output[Validate final plan and derive dispatch outputs]
```

On a valid ordinary plan hit, no Cargo metadata call, compilation, or toolchain
installation is needed to apply evidence and project outputs. Current evidence
can remove an earlier reuse decision and restore execution without rerunning
package selection. Keep this safe path separate from post-merge selection, whose
inherited coverage itself depends on verified evidence.

If per-cell verification or application fails, schedule affected cells
from the validated selection. If proof used to omit an environment or
inherit coverage becomes invalid or unavailable, recalculate selection
with that proof removed. Use the normal full-coverage fallback for a
scheduled post-merge environment without a usable anchor. A selection
error fails the existing scope job before dispatch. Local bans still apply
after any fallback, and `ci-gate` continues folding the existing blocking
job results.

## Plan storage and scope-note cutover

**Reader's note.** Coverage anchors, promotion records, and release manifests
already identify a resolved plan by the digest of its exact bytes. Keep
those bytes at `rb/plans/sha256/{plan-digest}`. Put the new publication
metadata in the lookup record so those readers can continue validating
their existing references. The `evidence-client` library's
[`put_plan` and `get_plan`](../../evidence-client/lib/src/storage/plans.rs)
store and retrieve the exact bytes and verify their digest.

### What the lookup record contains

Use `rb/plans/context/sha256/{context-digest}.json`, where the key is the
SHA-256 of the versioned, canonical planning context. Version 1 of this
lookup record is the publication envelope. It carries the complete canonical
context (large inputs such as the change inventory may be represented by
digests), the selection's digest and resolved-plan version, the policy
evaluation date, and verified producer provenance. For example, with
digest values abbreviated:

```json
{
  "kind": "plan_context",
  "schema_version": 1,
  "context": {
    "repository_id": 1131837348,
    "integration_ref": "refs/heads/main",
    "base": "1a…",
    "head": "2b…",
    "tree": "3c…",
    "change_inventory_sha256": "4d…",
    "event": "pull_request",
    "full_workspace": false,
    "all_environments": false,
    "whole_run_proof": null,
    "planner_policy_sha256": "5e…",
    "approval_state_sha256": "6f…",
    "post_merge_proof": null,
    "resolved_plan_version": 7,
    "build_key_version": 1
  },
  "selection_sha256": "7a…",
  "policy_evaluated_on": "2026-11-19",
  "producer": {"kind": "inbox_submission", "id": "8b…"}
}
```

Define canonical context bytes and digest test vectors with the contract.
Use the existing 8 MiB plan limit for selection bytes and as a read ceiling
for the lookup record. Check the version before validating fields.
Readers recompute the context digest, compare the context to their request,
verify the selection bytes against the named digest, and validate the
resolved plan against the context. Store ordinary selection before per-cell
reuse and local bans are applied. CI still passes the final resolved plan to
jobs and evidence consumers using the existing workflow artifact contract.
Keep lookups separate from evidence indexes so publishing one does not
invalidate an evidence decision.

### Who reads and writes

- Only protected GitHub Actions jobs with the existing `evidence-operator`
  writer credential can publish. Keep the scope job read-only and keep
  publication outside `ci-gate`. A trusted default-branch run can hand its
  calculated selection to the existing protected ingestion path after that
  path verifies the originating run and selection context. A pull-request
  artifact alone cannot supply a shared selection. The pull request still
  uses its resolved plan to schedule its own run.
- A host submits the committed selection through `evidence/inbox/{id}`. In
  `scope-only` mode, send a selection-only submission even when there are no
  cell results. In modes that run tests, preserve the hook's existing point
  of scope publication before running gates. Give a selection or its retry
  its own submission identity if outcomes arrive later. It carries no
  outcome or reusable proof by itself.
- Ingestion and open-inbox readers share the submitter, repository, head,
  tree, digest, and context checks. Ingestion derives producer provenance
  from the submission or originating run. An untrusted or malformed
  submission cannot supply a selection or create a publication conflict.
- Readers with a read credential check R2 and eligible open inbox
  submissions. Readers without one check eligible inbox submissions. A
  lookup neither waits for ingestion nor assumes an unavailable source is
  empty. If a source needed to validate a candidate is unavailable, calculate
  from the request. Bound reads and retries.

### How publication handles retries and disagreements

The publisher stores selection bytes first, then creates the context record
only if absent. Retrying the same context and selection succeeds even when
the producer differs. An interruption before the context write leaves
unreferenced bytes for retention to classify. Readers that find a missing
or corrupt selection calculate afresh.

When two eligible publishers disagree on the selection for the same
context, leave the first lookup intact and have the protected writer record
an immutable conflict marker at
`rb/plans/conflicts/sha256/{context-digest}.json`. Readers check that marker
before reuse and also refuse a context when eligible open submissions
disagree with each other or with R2. Ingestion records a conflict before
acknowledging the conflicting submission so the disagreement stays visible
after its branch is removed. Log both digests and their verified sources for
repair. A conflict disables shared lookup for that context. Fix the
underlying planner or policy and use its new identity. Each caller can still
calculate from trusted inputs. Publication failures appear in producer
diagnostics and leave the resolved plan and any validation results available.

### Cutover

Cutover is **all-or-nothing**. There is no state, at any commit on `main`, in
which the hook or local tools use the Rust planner while CI uses
`affected_scope.py`, or the reverse; and no state in which one reader reads the
scope note while another reads R2. One change switches every planner caller in
the inventory above (hook, `just ci-local`, plan display, `ci.yml` scope job,
seed tools, `release-publication.yml`, and `evidence-client-bootstrap.yml`
unless r2 has already retired it) and
every scope publisher and reader together, after contract and parity checks
pass. Validation: on the cutover commit, a search of workflows, recipes, and
Rust sources finds no invocation of `affected_scope.py` and no reference to
`refs/notes/ci-local/scope` outside history and frozen fixtures; one real
adapter path each for the hook, local planning, and CI produces the same plan
for the same inputs. Stop fetching, writing, and reading the scope note, and remove its
transport glue. Existing refs may remain as historical data; do not delete
refs in this migration. There is no lasting dual-write or automatic fallback
reader. A coordinated rollback explicitly changes adapters; it must not
restore stale evidence qualification from notes.

## Bootstrap and compatibility

CI installs a version-specific, checksummed planner asset and verifies its
supported plan, plan-envelope, `evidence-client` compatibility, and policy
versions before use. Produce and verify the approved planner assets before
switching consumers. If installation fails, fail the calling job before it
can emit a plan.

Source and pin changes need focused owner and compatibility tests. Bind pin
files to the code or tests that read them using existing CI input rules, so a
pin-only change cannot silently prove nothing. Do not expand the event's OS
schedule or run the whole workspace to validate a pin. Release jobs use a
previously pinned compatible tool rather than the release being certified.

Keep the pre-push launcher's worktree-aware Cargo freshness behavior established
by `2026-11-01-rust-pre-push`. A developer hook may compile changed tooling;
it must not silently select a stale global prebuilt binary to avoid that cost.
CI calculation may require metadata and the pinned toolchain, while a valid
plan hit and evidence-only application must work without them.

Preserve compatible resolved-plan fields and canonical output. A language
port alone needs no plan-schema bump. The new publication envelope has its own
version; any changed persisted meaning or compatibility requirement follows
[the schema-version rules](../../docs/cicd/schema-versions.md), with every
reader and mirror updated together. Explicit compatibility checks matter
because a pinned prebuilt reader may differ from the checkout; the previous
assumption that only same-head code reads a plan is no longer sufficient.
Do not bump unrelated receipts or completion formats.

**Release targets.** `ci-planner-cli` ships no native Windows (x86_64 MSVC)
asset. The author's November 19 release-target decision limits the planner
to macOS and GNU Linux assets, each for aarch64 and x86_64. WSL2 uses the
x86_64 GNU asset. Test the package on native Windows through its usual
source build.

### Non-code preconditions

Check these prerequisites before the phase that needs them and name any
missing capability.

- **r2 complete through its retirement phase**, or at least through the phase
  that makes `r2` the evidence authority and puts plan writes in Actions; this
  spec does not run before r2's Phase 8 (readiness *Order of work*).
- **A merge to `main` before the bootstrap release.** Release workflows run
  only from `main`, so the `ci-planner` and `ci-planner-cli` packages must be
  merged before the first planner release. Use the existing approved release
  process and the Python planner to plan that release. Land the verified
  planner pin with the consumer switch in a later merge.
- **Four-environment portability evidence** for both packages on macOS,
  Linux, native Windows, and WSL2. Reuse qualifying results per environment.
  For publication, the existing release check verifies the CLI's complete
  release-readiness plan. Post-merge CI and qualifying seeded L1 evidence
  can contribute to it.
- **Release App credentials** present in the release environment
  (`RELEASE_APP_ID`, `RELEASE_APP_BOT_LOGIN`, `RELEASE_APP_PRIVATE_KEY`).
- **Release and distribution registration.** Add `ci-planner-cli` to the
  release allowlist, `release-plz.toml`, and distribution approval and target
  configuration. Apply the existing checksummed Release asset process with
  every package-manager channel disabled. Keep the release and distribution
  rosters in sync so publication can produce the asset the consumer pin names.
- **Existing release build floors.** Use the Linux glibc 2.35 and macOS 15
  floors from the repository's approved distribution images.

## Verification and acceptance

Use the rust-testing skill, repository test toolkit, nextest, and canonical Just
recipes. Most planning rules belong in fast in-process tests with frozen inputs;
use a local fake store for transport cases. Tests need no live credentials or
terminal/browser windows gaining focus. Register ownership through the existing
CI rules rather than adding another scheduler or full-workspace gate.

Before deleting Python, freeze representative real-push plans with their complete
inputs, schema/policy version, change inventory, and verifier responses. Replay
both implementations against identical inputs. Historical plans alone are not
an adequate replacement for branch and error coverage: map existing tests to
retained behavior, consolidate duplicates, and preserve focused synthetic
cases for rare conditions and failures. Historical bugs use corrected expected
behavior with their reason recorded. No unexplained mismatch is acceptable.

Acceptance requires:

- Equivalent selected packages, areas, cells, environments, build contracts,
  archive scope, rows, and output projections for the frozen corpus. Compare
  canonical contract fields; normalize only documented nonsemantic provenance.
- Focused decisions for every preserved rule above, including the proven-push
  regression, narrowed file readers, nested areas, deletion/rename handling,
  unchanged dependent checks, archive-only producers, release-readiness input
  and output, post-merge policy changes, and unimplemented packages with and
  without discovered tests.
- Validation refusing malformed plans, unsupported versions, unplanned cell
  environments, duplicate identities, and oversized dispatch output before
  runnable output is committed.
- Plan hits and misses covering changed base/event/override/policy, stale proof,
  post-merge anchor loss, newly visible inbox failures, changes in submitter
  eligibility, missing objects, corrupted bytes, and policy expiry. Cover a
  selection-only submission, an untrusted submission, a forged PR artifact,
  and the transition from an open submission to a published lookup.
- Publication tests cover permission failure, interrupted and repeated
  writes, concurrent disagreement, and the conflict marker remaining after
  ingestion removes the conflicting inbox branch.
- Exercise an ordinary plan hit with Cargo and Rust toolchain invocation
  disabled. Use the same check to prove that current per-cell evidence can
  restore execution without rerunning package selection.
- One real adapter path each for the hook, local planning, and CI projection,
  proving carried-plan application reuses selection and an invalid or
  unavailable selection fails the scope job before dispatch. Replaced production imports and invocations
  are absent before removing the Python planner and obsolete tests.
- Portability verification on macOS, Linux, native Windows, and WSL2, reusing
  qualifying evidence under the existing event schedule.
- Retention keeps cited plans and treats pruned lookups as misses. Cover a new
  reference arriving during a sweep and partial deletion followed by retry.
- Updated CI topic pages, command help, schema history where needed,
  dependencies documentation when crates change, and relevant rust-devops,
  sniff, and os skill instructions. Record departures in the implementation
  log.

## Spikes needed

- **Rule inventory.** Sort the planner into live policy, still-needed
  compatibility measure, and unreachable code, with removal evidence. This sets
  the true size of the port.
- **Golden-plan corpus.** Measure how much of the existing test file recorded
  real-push plans can replace; the focused synthetic cases above stay
  regardless.
- **Startup cost.** Confirm the prebuilt tool plans without compiling the
  workspace, and that a plan hit needs no toolchain, by observing invoked
  dependencies on one host. The hook's Cargo freshness and CI asset contracts
  already settle where compilation is permitted; no new benchmark is needed.

## Plan retention

The settled store retention decision (ruling `storage-budget-and-retention`
in `2026-10-26-next-gen-pipeline`) still applies, now enforced by r2's R2
retention (ruling `cleanup-coordination` in `2026-11-13-r2-evidence`, run as a
dispatched Actions workflow per `operator-work-in-actions`); plans get no
separate lifetime or allowance. The Worker's `/retention/certificates` plans
block no longer exists.

- Plans share the bucket's allowance. A plan is superseded once a plan for the
  same event and integration base exists on a strict descendant head, decided
  with the retention verifier's ancestry logic; this depends on the context
  lookup that `plan-context-lookup` rules on. Unsuperseded plans, and every
  plan cited by an anchor, promotion boundary, or release manifest, are kept.
- Superseded plans are pruned 14 days after supersession by r2's existing
  retention pass in `evidence-client`, extended to `plans/`, rather than by a
  second pruner. As of this revision `evidence-client`'s retention module does
  not classify `plans/` objects at all, so this extension is work this spec
  owns.
- When r2's capacity rule refuses new writes, a refused plan publication is
  advisory like any publication failure; the planner calculates locally and
  never drops required work.
- No automatic plan publisher switches on until a retention run that covers
  `plans/` has completed on the production bucket.

A missing or pruned plan only costs a recalculation; it never removes work.

## Open Questions

### Which package and release assets should own the planner?

**Ruled 2026-11-12 (`planner-package`):** A dedicated `ci-planner` library and `ci-planner-cli` package area, approved for versioned GitHub Release assets only (every package-manager channel disabled), mirroring rust-evidence-client's `evidence-cli-distribution-approval` ruling; CI's prebuilt planner carries none of repo-deps' other dependencies.

The hook needs an in-process library; CI needs a compatible prebuilt entry
point. The repo-deps package already has a `ci-plan` binary for rendering plans,
so do not silently replace its existing command behavior. The evidence-client
package has release approval for its own command, not for arbitrary new tools.
Choose ownership and authorize the required assets before consumer cutover.

- **Dedicated `ci-planner` library and `ci-planner-cli` package, with the hook
  depending on the library, approved for GitHub Release assets only
  (recommended; mirrors the evidence client's 2026-11-08 ruling).** Pros:
  gives planning a clear public boundary and independent, minimal release
  dependency set; follows the
  repository's library/CLI pairing convention. Cons: adds a package area and
  requires explicit asset approval and version coordination. Recommend this
  because hosts and CI need the same reusable planner without making the
  evidence client select work or shipping every repo-deps tool dependency.
- **Keep the library and a planning entry point in repo-deps.** Pros: uses the
  hook's existing package and shared plan-rendering code. Cons: needs careful
  feature isolation to preserve lightweight tools, a distinct command or
  compatible extension of `ci-plan`, and explicit approval/distribution of its
  assets. Choose this if avoiding a package area outweighs the dependency and
  release coupling; do not broaden default feature costs for `ci-rollup`.

### How does a reader find the plan for a context? (resolved: R2 context index)

Decided 2026-11-19: the immutable R2 context index object below. Plan bytes live at `plans/sha256/{digest}`, written only by Actions.
Lookup by complete context, conflict detection, and supersession need a
mapping from context to digest. This decides what the hook, local tools, and
CI read on a plan hit, and what retention can supersede.

- **Immutable R2 context index object (recommended).** For example
  `plans/context/sha256/{context-digest}.json` naming the plan digest and
  envelope version, written by the CI planning job or the ingestion job with
  create-if-absent; a second write with a different plan digest is a
  conflict. Pros: a point read from any host with a read credential and from
  inbox submissions; one retention pass; conflicts are detected by the store.
  Cons: one more key family for r2's retention and capacity accounting.
- **Workflow artifacts for lookup; R2 only for cited plans.** Pros: no new key
  family; artifacts expire on their own. Cons: hosts need a GitHub token and a
  run search to find a plan; no cross-run conflict detection; lookup differs
  between hosts and CI.

### Does `ci-planner-cli` ship a Windows asset? (resolved: no)

Decided 2026-11-19: no. r2 plan rule 22 says no package other than `evidence-client-cli` gains
Windows release targets. **Recommendation: no Windows release target.** CI
planning jobs run on Linux, WSL2 runs the x86_64 GNU asset, and a native
Windows developer host's hook compiles the in-process library; four-OS
portability is still proven by L1. Choose a Windows asset only if a native
Windows job must run the prebuilt planner, which would also require amending
r2 rule 22.
