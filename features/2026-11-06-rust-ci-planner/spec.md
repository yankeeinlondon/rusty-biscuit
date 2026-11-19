---
kind: feature
name: rust-ci-planner
date: 2026-11-06
status: draft-spec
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
reviewed: false
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-12
review_iterations: 0
implemented: false
needs_rulings: true
required_rulings:
  - id: plan-context-lookup
    question: >-
      How does a reader find the plan for a complete planning context now that
      plan bytes live at `plans/sha256/{digest}`: an immutable R2 context index
      object (`plans/context/sha256/{context-digest}.json`, naming the plan
      digest, written only by Actions with create-if-absent), or keep context
      lookup in workflow artifacts and use R2 only for plans that anchors and
      release manifests cite?
    recommendation: >-
      The R2 context index object. It keeps lookup a point read for the hook,
      local tools, and every workflow (artifacts are per-run and unreadable to
      hosts without a GitHub token), reuses the client's write and retention
      machinery, and makes "different bytes for the same context" a detectable
      conditional-write conflict instead of a silent second artifact.
  - id: planner-windows-target
    question: >-
      Does `ci-planner-cli` publish a native Windows (x86_64 MSVC) release
      asset? r2 plan rule 22 says no package other than `evidence-client-cli`
      gains Windows release targets.
    recommendation: >-
      No Windows release target, consistent with r2 rule 22. Every CI planning
      job runs on Linux; WSL2 uses the x86_64 GNU Linux asset; a native Windows
      developer host's hook compiles the in-process library. Portability is
      still proven by L1 on all four environments.
rulings:
  - id: planner-package
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      A dedicated `ci-planner` library and `ci-planner-cli` package area, approved for versioned GitHub Release assets only (every package-manager channel disabled), mirroring rust-evidence-client's `evidence-cli-distribution-approval` ruling; CI's prebuilt planner carries none of repo-deps' other dependencies.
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
  `evidence-client`), written only by Actions. How a reader finds a plan by
  its context is open (required ruling `plan-context-lookup`). See *Plan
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
- **"Nightly" selection is now "post-merge" selection** throughout: the push
  to `main` and the recovery schedule share the post-merge queue.
- **Windows release target** is open (required ruling
  `planner-windows-target`).
- **Cutover is all-or-nothing,** and the non-code preconditions for bootstrap
  are stated (see *Cutover* and *Non-code preconditions*).

## Why

[`scripts/ci/affected_scope.py`](../../scripts/ci/affected_scope.py) decides
which packages need validation and what each job must do. It is about 6,000
lines with an 11,000-line test file, and it is the hardest part of the system to
read or change. The r2-evidence
prerequisite moves verification and observation storage to Rust; this
feature moves the remaining planning and scope-receipt transport.

A **cell** is one Cargo package, execution environment, and required activity
(the `gate`, such as lint, compile checking, or a test tier). A package area
groups packages for presentation and job dispatch; it is never the stored cell
identity. One canonical resolved plan describes every required cell. Hosts and
CI consume that plan rather than independently deciding what to run.

## Outcome and boundaries

- One Rust planning library serves the hook, local commands, and CI. Its CLI is
  a thin adapter; callers in Rust use the library in-process.
- A valid published plan supplies selection without recalculating it. A missing
  or incompatible plan is calculated once for the requested context.
- Evidence is freshly verified through the prerequisite's shared library,
  over R2 and open inbox submissions (r2 ruling `planning-reads-inbox`),
  before deciding which selected cells can reuse results.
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
| Post-merge coverage | Preserve per-environment anchors, missing-anchor full coverage, coverage-contract changes, and reopening inherited cells when the verifier finds a qualifying failure or conflict. Evidence changes can therefore require a different post-merge selection. This covers both the push to `main` and the recovery schedule, which share one post-merge queue. |
| Gaps and skips | Preserve governed capability gaps as distinct from passes, the plan's skip-policy snapshot, and producer completion requirements. No report is still missing proof even if a skip approval names the test. |
| Constraints | Explicit execution bans remain local and are enforced after evidence resolution. Never publish a host's bans as shared scheduling policy or let an outage override them. |
| Dispatch | Derive rows, build owners, preflight runners, summaries, and legacy workflow outputs from the same plan. Preserve row-count and serialized-output limits and refuse an invalid plan before emitting runnable output. |

For example, a push already proven by its pull request must not acquire a
Linux dependent-check cell after Linux has been removed from cell-bearing
environments. Freeze the `a816f1447` regression as a self-contained fixture:
a changed library, an unchanged direct consumer, and no example or bench
targets. Test the repaired behavior, not a historical failing output. Also
cover a Linux archive producer that exists solely for WSL2; its presence must
not enable a Linux check cell.

## Discovery and library boundaries

Use `sniff` for package and area discovery, with nested areas derived from
manifest directories rather than a committed area mapping. Read the Cargo
graph with registry-free `cargo metadata --no-deps --offline` and construct
workspace-member edges as the current planner does. Do not switch to Cargo's
resolved dependency graph or introduce a registry/network requirement.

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

**Decision contract, as built.** The verifier's result is
`evidence_client::qualification::VerificationResult`: per-cell `decisions`
(one per requested cell, in request order), `accepted_evidence`,
`rejections`, `blocked` (cell to reason), `policy_digest` (the gate-input
policy used), `consulted` (every index and legacy key read with the version
seen), and `rounds`. It carries **no** plan identity, base, head, or tree.
Binding decisions to "the right plan/context" is therefore the planner's job:
the planner records the plan digest and context it passed to the verifier and
pairs that record with the result it got back; it never trusts a result
detached from the call that produced it. It also checks that the result's
`policy_digest` matches the plan's gate-input policy and that the decided
cells are exactly the requested cells. Adding identity fields to
`VerificationResult` is a change to `evidence-client`, not an assumption this
spec may make; if the implementation needs one, it is made in that package with
its own tests and recorded in the implementation log.

**Evidence authority.** The current planner reads the evidence authority
(`notes`, `paused`, or `r2`) through `scripts/ci/evidence_client.py authority`
and calls `evidence_client.verify`. The Rust planner reads the same authority
in-process through `evidence-client` and behaves identically for each value:
`paused` and an unreadable authority add work and never remove it.

Inventory every command, import, and caller before replacement: the hook,
`just ci-local`, plan display, CI scope job, seed tools, contract tests, and
remaining Python helpers. r2 added further callers that the inventory must
include:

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
- the r2 ingestion job, which validates submitted plans and writes them.

Record each replacement or justified retirement in the implementation log. Preserve existing argument and output behavior at
adapters until all readers migrate, including deletion/rename information and
NUL-delimited argument files that preserve paths containing spaces or newlines.
Machine JSON and diagnostics use separate streams; human terminal output uses
`biscuit-terminal`. Malformed input exits nonzero and never produces an empty
successful plan. Write plan files atomically after validation.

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

- Stable repository identity, base/head and head tree, and complete change
  inventory, including deletions and rename sources. Explicit full-workspace
  selection is distinct from an empty diff or an unknown base.
- Event, all-environments/full-workspace options, and the verified whole-run
  proof that removed any already-proven environments.
- Planner/policy identity, relevant environment and coverage contracts, plan
  schema, and build-key contract versions. Include the planner implementation
  and its selection inputs in policy identity; a binary version alone cannot
  describe edited worktree policy.
- An explicit policy evaluation date and revalidation of time-dependent gap
  and skip approvals. A plan published before an approval expires cannot
  preserve that allowance after its expiry.
- For post-merge selection, the verified anchors and the evidence versions
  (the verifier's `consulted` keys and versions, including any inbox
  submissions read) used to decide inherited and reopened cells. Reject stale
  post-merge selection when
  relevant evidence or anchor validity changes; recalculate through the one
  planner rather than patching cells in a reporter.

A hook plan with ordinary pull-request environments cannot satisfy an
all-OS override. A plan for one integration base cannot satisfy another base.
Unsupported versions, missing context, failed integrity checks, and incompatible
policy yield a named cache miss and a fresh calculation. Dirty-tree previews
may be useful locally but cannot publish reusable committed-tree plans.

```mermaid
flowchart TD
    Request[Repository and planning context] --> Lookup{Compatible published selection?}
    Lookup -->|yes| Load[Validate and load selection]
    Lookup -->|no or store unavailable| Select[Calculate and validate selection once]
    Load --> Verify[Verify current evidence through shared client]
    Select --> Verify
    Verify --> Apply[Apply decisions and local execution bans]
    Apply --> Output[Validate final plan and derive dispatch outputs]
```

On a valid ordinary plan hit, no Cargo metadata call, compilation, or toolchain
installation is needed to apply evidence and project outputs. Current evidence
can remove an earlier reuse decision and restore execution without rerunning
package selection. Keep this safe path separate from post-merge selection, whose
inherited coverage itself depends on verified evidence.

If evidence verification or application fails, reuse no affected cells and
retain the validated selection with required work scheduled. Never retain an
old passing overlay as fallback. If selection cannot be calculated or validated,
fail visibly rather than dispatch an empty or partial plan. Local bans can
still prevent execution. These errors do not add a new merge gate or change
`ci-gate` from its policy-free fold of blocking jobs.

## Plan storage and scope-note cutover

**Decided by r2 (follows from its rulings, not a new decision here):**

- There is no Worker API, D1 table, or service to extend. Plans are stored in
  the R2 evidence bucket as content-addressed objects at
  `plans/sha256/{digest}` (under the bucket's `rb/` prefix), through
  `evidence-client`'s existing `storage::plans::put_plan` / plan key. Anchors
  and release manifests already cite plans this way. Writing identical bytes
  is the same write; different bytes under one digest is an integrity error.
- **Only GitHub Actions writes plans** (ruling `actions-central-writer`). A
  CI planning job running trusted default-branch code writes the plan it
  calculated, through the writer credential r2 assigns to that job. A host's
  hook places its plan in its `evidence/inbox/{id}` submission; the r2
  ingestion job validates it as it validates the submission's cells
  (ruling `submission-trust-by-merge-rights`) and writes it. No host holds a
  bucket write credential, and pull-request code holds none either
  (ruling `pr-protected-ingestion`).
- **Reading.** A reader with an R2 read credential reads plans from R2; per
  `planning-reads-inbox`, it also reads plans carried by open inbox
  submissions, applying ingestion's checks read-only. A host without a read
  credential uses only inbox submissions and calculates the rest
  (`availability-not-host-roles`).

**Context lookup — open (required ruling `plan-context-lookup`).** A digest
names bytes; it does not say which plan answers a planning context. Readers
need a lookup from the complete context key (see *Reusing a published plan
safely*) to a plan digest, and retention needs it to decide supersession. The
two candidates are an immutable R2 context index object written only by
Actions (recommended) or keeping context lookup in GitHub workflow artifacts
and using R2 only for plans that anchors and releases cite. Whichever is
ruled, these rules hold:

- Keep plans separate from observations and completed evidence evaluations:
  none has the same meaning or lifetime. Package areas must not become storage
  keys.
- A stored plan's envelope carries its context key, canonical selection bytes
  and digest, producer provenance (the run or ingested submission that wrote
  it), and supported schema/policy versions. A digest or a trusted writer alone
  does not establish a valid selection: readers also validate structure and
  context.
- Identical publication is idempotent. Different canonical bytes for the same
  complete context are a visible conflict, never last-writer-wins. Refuse reuse
  of a conflicting plan and calculate from trusted inputs, retaining the
  conflict diagnostic for repair.
- Plan publication must not change any evidence index or legacy key the
  verifier reads (its `consulted` set); otherwise publishing a plan could
  invalidate the evaluation used to prepare it.

Before cutover, specify the envelope version, the lookup object or artifact
shape with an example, payload bounds (the client's `PLAN_SIZE_LIMIT`), and the
retention below. Use bounded network timeouts and retries. Lookup failure
calculates locally; publication failure remains advisory after a successful
review and does not erase the plan or validation results. A store outage does
not revive note reads or an unvalidated local cache.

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
versions before use. Settle package ownership
and distribution authorization below, and produce the required assets before
switching consumers. Do not infer approval from the evidence client's release
assets: its approval covers that command only. A failed installation cannot
silently skip planning.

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

**Release targets.** Whether `ci-planner-cli` ships a native Windows (x86_64
MSVC) asset is open (required ruling `planner-windows-target`). r2's plan
rule 22 extends Windows release handling to `evidence-client-cli` alone and
says other packages gain no Windows targets; the `planner-package` ruling
mirrors the evidence client's distribution approval but does not say whether
that includes its Windows asset. Until ruled, plan for macOS (aarch64,
x86_64) and GNU Linux (aarch64, x86_64) assets only, with WSL2 executing the
x86_64 GNU asset.

### Non-code preconditions

These are author or operator steps an agent cannot perform; each plan phase
that needs one opens with a capability check that names what is missing
(readiness plan rules 2, 3, and 5):

- **r2 complete through its retirement phase**, or at least through the phase
  that makes `r2` the evidence authority and puts plan writes in Actions; this
  spec does not run before r2's Phase 8 (readiness *Order of work*).
- **A merge to `main` before the bootstrap release.** Release workflows run
  only from `main`, so the `ci-planner` and `ci-planner-cli` packages must be
  merged before their first release, and the planner pin lands in a second
  merge (mirroring r2 ruling `secrets-before-merge`).
- **Four-OS post-merge evidence** for both packages at the released commit
  (macOS, Linux, native Windows, WSL2), proven by the post-merge run or
  `just ci-seed`, before r2's publish check will release them.
- **Release App credentials** present in the release environment
  (`RELEASE_APP_ID`, `RELEASE_APP_BOT_LOGIN`, `RELEASE_APP_PRIVATE_KEY`).
- **Release-set edits:** add `ci-planner-cli` to `APPROVED_RELEASE_SET` and to
  `release-plz.toml` with every package-manager channel disabled, per
  `planner-package`; the author approves these as part of the merge.
- **Windows and WSL2 hosts reachable** (see the `os` skill) for portability
  L1 and seeding, and the Linux runner floor (glibc 2.35) and macOS 15 floor
  that r2 rule 22 uses.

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
  unchanged dependent checks, archive-only producers, post-merge policy changes,
  and unimplemented packages with and without discovered tests.
- Validation refusing malformed plans, unsupported versions, unplanned cell
  environments, duplicate identities, and oversized dispatch output before
  runnable output is committed.
- Plan hits and misses covering changed base/event/override/policy, stale proof,
  post-merge evidence changes, missing objects, corrupted bytes, conflicts,
  writes attempted without a writer credential, expiry, outages,
  interrupted/idempotent publication, and plans read from open inbox
  submissions (accepted when ingestion's checks pass read-only, refused when
  they fail).
  A valid hit avoids selection; current failures still defeat old reuse.
- One real adapter path each for the hook, local planning, and CI projection,
  proving carried-plan application does not rediscover selection and failures
  cannot produce a green empty run. Replaced production imports and invocations
  are absent before removing the Python planner and obsolete tests.
- Portability verification on macOS, Linux, native Windows, and WSL2, reusing
  qualifying evidence. Keep this separate from performance measurement and
  from changing the event schedule.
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

### How does a reader find the plan for a context? (`plan-context-lookup`)

Open. Plan bytes live at `plans/sha256/{digest}`, written only by Actions.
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

### Does `ci-planner-cli` ship a Windows asset? (`planner-windows-target`)

Open. r2 plan rule 22 says no package other than `evidence-client-cli` gains
Windows release targets. **Recommendation: no Windows release target.** CI
planning jobs run on Linux, WSL2 runs the x86_64 GNU asset, and a native
Windows developer host's hook compiles the in-process library; four-OS
portability is still proven by L1. Choose a Windows asset only if a native
Windows job must run the prebuilt planner, which would also require amending
r2 rule 22.
