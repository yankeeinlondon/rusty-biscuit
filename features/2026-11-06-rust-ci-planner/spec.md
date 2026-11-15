---
kind: feature
name: rust-ci-planner
date: 2026-11-06
status: finalized-spec
depends-on:
  - 2026-11-06-rust-evidence-client
next_spec: 2026-11-06-python-retirement
related:
  - 2026-11-06-any-host-evidence
  - 2026-11-13-r2-evidence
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
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-12
review_iterations: 0
implemented: false
needs_rulings: false
rulings:
  - id: planner-package
    decided_by: Ken Snyder
    decided_on: 2026-11-12
    decision: >-
      A dedicated `ci-planner` library and `ci-planner-cli` package area, approved for versioned GitHub Release assets only (every package-manager channel disabled), mirroring rust-evidence-client's `evidence-cli-distribution-approval` ruling; CI's prebuilt planner carries none of repo-deps' other dependencies.
---

# Port the planner to Rust

## Why

[`scripts/ci/affected_scope.py`](../../scripts/ci/affected_scope.py) decides
which packages need validation and what each job must do. It is about 6,000
lines with an 11,000-line test file, and it is the hardest part of the system to
read or change. The evidence
client prerequisite moves verification and observation storage to Rust; this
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
- Evidence is freshly verified through the prerequisite's shared library before
  deciding which selected cells can reuse results.
- Scope publication moves off `refs/notes/ci-local/scope`, the last remaining
  production Git-note path, into the shared store through its authenticated API.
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

The prerequisite, `2026-11-06-rust-evidence-client`, owns qualification,
whole-run validation reuse, nightly anchor verification, authentication, and
report storage. This feature consumes those interfaces. The related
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
| Nightly coverage | Preserve per-environment anchors, missing-anchor full coverage, coverage-contract changes, and reopening inherited cells when the verifier finds a qualifying failure or conflict. Evidence changes can therefore require a different nightly selection. |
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

Inventory every command, import, and caller before replacement: the hook,
`just ci-local`, plan display, CI scope job, seed tools, contract tests, and
remaining Python helpers. Record each replacement or justified retirement in
the implementation log. Preserve existing argument and output behavior at
adapters until all readers migrate, including deletion/rename information and
NUL-delimited argument files that preserve paths containing spaces or newlines.
Machine JSON and diagnostics use separate streams; human terminal output uses
`biscuit-terminal`. Malformed input exits nonzero and never produces an empty
successful plan. Write plan files atomically after validation.

## Reusing a published plan safely

**Reader's note:** a commit alone does not identify a plan. The same commit can
be planned for a pull request, a proven push, a manual run, or different nightly
anchors. Reusing a plan without its context can silently omit required work.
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
- For nightly selection, the verified anchors and the evidence snapshot used
  to decide inherited and reopened cells. Reject stale nightly selection when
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
package selection. Keep this safe path separate from nightly selection, whose
inherited coverage itself depends on verified evidence.

If evidence verification or application fails, reuse no affected cells and
retain the validated selection with required work scheduled. Never retain an
old passing overlay as fallback. If selection cannot be calculated or validated,
fail visibly rather than dispatch an empty or partial plan. Local bans can
still prevent execution. These errors do not add a new merge gate or change
`ci-gate` from its policy-free fold of blocking jobs.

## Plan storage and scope-note cutover

Extend the prerequisite Worker's authenticated API with immutable plan records;
the proposed model in `2026-10-26-next-gen-pipeline` has no plan table yet.
Consume the extension through the shared Rust client, without database access,
SQL from clients, or a second service. Keep plans separate from observations
and completed evidence evaluations: none has the same meaning or lifetime.
Package areas must not become storage keys.

A record contains its context key, canonical selection bytes and digest,
producer provenance, and supported schema/policy versions. The API derives
repository and write authority from authentication. A client-supplied digest
or authenticated publisher alone does not establish a valid selection: readers
also validate structure and context. Preserve the existing trust boundary;
untrusted pull-request code receives no publication credential and cannot
choose authoritative policy or overwrite a trusted plan.

Identical publication is idempotent. Different canonical bytes for the same
complete context are a visible conflict, never last-writer-wins. Refuse reuse
of a conflicting record and calculate from trusted inputs, retaining the
conflict diagnostic for repair. Plan publication must not advance the
observation/report revision used to invalidate evidence evaluations; otherwise
publishing a plan could invalidate the evaluation used to prepare it.

Specify API versioning, request/response examples, payload bounds, access
checks, and the retention below before cutover.
Use bounded network timeouts and retries. Lookup failure calculates locally;
publication failure remains advisory after a successful review and does not
erase the plan or validation results. A store outage does not revive note
reads or an unvalidated local cache.

Switch all scope publishers and readers together after contract and parity
checks pass. Stop fetching, writing, and reading the scope note, and remove its
transport glue. Existing refs may remain as historical data; do not delete
refs in this migration. There is no lasting dual-write or automatic fallback
reader. A coordinated rollback explicitly changes adapters; it must not
restore stale evidence qualification from notes.

## Bootstrap and compatibility

CI installs a version-specific, checksummed planner asset and verifies its
supported plan, API, and policy versions before use. Settle package ownership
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
  unchanged dependent checks, archive-only producers, nightly policy changes,
  and unimplemented packages with and without discovered tests.
- Validation refusing malformed plans, unsupported versions, unplanned cell
  environments, duplicate identities, and oversized dispatch output before
  runnable output is committed.
- Plan hits and misses covering changed base/event/override/policy, stale proof,
  nightly evidence changes, missing objects, corrupted bytes, conflicts,
  unauthorized writes, expiry, outages, and interrupted/idempotent publication.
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

Resolved by the settled store retention decision (ruling
`storage-budget-and-retention` in `2026-10-26-next-gen-pipeline`, enforced by
ruling `evidence-store-retention-before-producers` in
`2026-11-06-rust-evidence-client`); plans get no separate lifetime or
allowance.

- Plan records share the store's allowance. A plan record is superseded once a
  plan for the same event and integration base exists on a strict descendant
  head, decided with the retention verifier's ancestry logic. Unsuperseded
  plans and plans whose head carries release-cited evidence are kept.
- Superseded plans are pruned 14 days after supersession by the same
  verifier-certified prune job: extend the evidence client's
  `retention certify` to cover plan records rather than adding a second pruner.
- At 80% of the allowance the store refuses new writes and never evicts. A
  refused plan publication is advisory like any publication failure; the
  planner calculates locally and never drops required work.
- No automatic plan publisher switches on until a certificate covering plan
  records has been accepted and its prune job completed on the deployed store.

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
