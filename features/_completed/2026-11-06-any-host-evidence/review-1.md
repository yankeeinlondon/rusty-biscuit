---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): Proofless test passes bypass the new qualification requirements'
  - 'R1-F2 (high): Execution facts are invented, omitted, or not compared'
  - 'R1-F3 (high): Local producers omit required reusable activities'
  - 'R1-F4 (high): Activation restrictions are not honored across callers'
  - 'R1-F5 (high): A remote retry produces a collection with a missing predecessor'
  - 'R1-F6 (high): A failed inbox push prevents retry of the saved submission'
  - 'R1-F7 (high): Producer and source-ref restrictions still exclude eligible host evidence'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: 2026-11-21T13:41:22-08:00
spec: 2026-11-06-any-host-evidence/spec.md
implemented: true
description: A **feature** review of `2026-11-06-any-host-evidence/spec.md`
feature: 2026-11-06-any-host-evidence/review-1.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-any-host-evidence/log.md
implemented_by: claude/opus
next: 2026-11-06-any-host-evidence/review-2.md
---

# Review 1

The feature is **not production ready**. The implementation has working versioned
proof storage, freshness checks, advisory reporting, and guard selection, but
several required producer paths cannot supply reusable evidence. More seriously,
missing execution proof and incomplete compatibility checks can credit work that
has not established the requested requirements.

All seven findings can be repaired within the existing specification. There are
no blocked findings, author decisions to collect, or previous review findings.
Production cutover, client publication, and cross-OS evidence are not readiness
findings in this review.

## Findings

### R1-F1 (high): Proofless test passes bypass the new qualification requirements

**Authority: spec.** “An older record may earn credit only when its existing
fields and retained proof establish the same requirements.” Acceptance also
requires dirty/changing inputs, incompatible execution, and missing proof to be
rejected. The exception in
[execution_refusal](../../evidence-client/lib/src/qualification/resolve.rs:960)
in the evidence-client package accepts a test observation without attempt proof
unless the new plan requires companions. Such an observation establishes neither
checkout isolation nor architecture, compiler, or native/archive compatibility.

**Class:** absence of supplemental execution proof is treated as permission to
skip validation, rather than as an unproved requirement.

A public `decide_with` probe copied the existing passing observation fixture in
`execution.rs`, used its contracted version-9 plan, and omitted only the proof.
The result was `Accepted`, with `accepted_evidence.execution == None`. A second
probe used public capture entry points with `Isolation::Shared` and removed the
expected listing from the passing-run fixture. Capture reported smoke and
unproved work, but staged a version-2 record with an empty proof map. The first
probe demonstrates the qualification result of that proofless projection.
This is reachable when a capture or expected-listing step fails, and with
retained older observations; it does not require fabricated report contents.

| Instance | Site | Shape tested or checked | Observed result | Expected result |
|---|---|---|---|---|
| R1-F1.1 | `qualification/resolve.rs::execution_refusal` | Valid full-tier pass, version-9 plan, no attempt proof | Accepted without an execution mode | Unproved unless retained evidence establishes every execution requirement |
| R1-F1.2 | `recording/capture.rs::finish`, expected-listing branch | Shared-checkout smoke run, listing unavailable | Stages an empty proof map, losing the checkout refusal in the stored projection | Preserve a nonqualifying execution result or prevent passing credit |
| R1-F1.3 | `qualification/lookup.rs`, durable and inbox candidate projections | Observation with no proof-map entry | Both reach the same proof-optional resolver | Both retain the same conservative decision |
| R1-F1.4 | New-plan companion requirement | Same missing proof with a required companion | Clean: explicit `execution-companions` refusal | Refuse missing companion proof |
| R1-F1.5 | Command scheduling | Passing command without attempt proof | Clean: `execution-unproved` | Refuse missing execution proof |
| R1-F1.6 | Failure resolution | Failure with unusable or absent proof | Clean: remains a failure | Keep failures visible |
| R1-F1.7 | Advisory and release readers | Decisions from the shared test resolver | Advisory reports the accepted result; release uses that test resolver too | Missing execution proof must not become a pass downstream |

The existing `execution::a_legacy_pass_without_proof_keeps_its_standing...`
test asserts the permissive behavior, and the lifecycle fixture supplements its
Windows proof with proofless observations for other environments. Those controls
do not establish compatibility with the new requirements.

**Repair:** require the missing facts under the activated contract, while keeping
legacy reading and failure preservation. A legacy record can still qualify when
its retained evidence actually proves the requirements. Do not solve this by
loosening proof validation or by dropping retained failures. Add an end-to-end
capture → record → qualification case for an unavailable listing.

### R1-F2 (high): Execution facts are invented, omitted, or not compared

**Authority: spec.** The qualification contract requires “compatible tools and
build settings,” and acceptance rejects “incompatible builds.” Plan rule 6
specifies the committed Rust toolchain, effective build settings, and the
backend/browser runtime actually exercised. In evidence-client,
[tools_refusal](../../evidence-client/lib/src/qualification/execution.rs:100)
never compares the recorded Rust compiler. Producers also substitute expected
or constant build facts for observations. Conversely, the hook emits a linker
value that cannot match any current native environment contract.

**Class:** execution identity is incompletely observed and checked, causing both
false acceptance of incompatible work and false rejection of matching work.

The public execution probe kept each of the four environment fixtures unchanged
as its control. All four qualified. Changing only the linker to the hook's
literal `default` rejected all four; changing only `tools.rust` to `1.90.0`
accepted all four. The committed toolchain is `1.98.1`. A command-resolution
probe also accepted a changed profile, linker, and compiler. These are realistic
differences introduced by a Rust override or user-level Cargo configuration.

| Instance | Site | Shape tested or checked | Observed result | Expected result |
|---|---|---|---|---|
| R1-F2.1 | Hook `just/ci-local.just` build-facts writer and `scripts/ci-push/capture.rs::build_facts` | Default local native run | Writes linker `default`; current contracts require `cc` or `link.exe`; test proof is refused | Record the resolved linker identity in the contract's spelling |
| R1-F2.2 | Hook Cargo configuration capture | User-level Cargo configuration | Always hashes an empty configuration list | Observe the effective settings, or explicitly withhold proof when they cannot be established |
| R1-F2.3 | Remote native `cli/src/producers.rs::actual_build` | Native run with Cargo configuration or linker override | Assumes empty configuration and chooses linker from the target suffix | Bind proof to actual build facts |
| R1-F2.4 | Hosted native capture in `_package-ci.yml`, check/test/lint jobs | Native execution | Copies target/profile/flags/config/linker from the plan | Establish what ran; expected values alone are not an observation |
| R1-F2.5 | Hosted archive capture in `_package-ci.yml` and `_wsl-ci.yml` | Verified archive | Clean for source of build settings: reads verified manifest identity and archive verdict | Preserve manifest-derived facts |
| R1-F2.6 | Shared test and command tool qualification | Compiler override, unchanged committed inputs | Different Rust version accepted | Compare the resolved compiler with the committed toolchain requirement |
| R1-F2.7 | Shared command build qualification | Different command profile/linker | Both ignored by `build_refusal(..., false)` | Compare settings relevant to the planned command rather than blanket-exempt command builds |
| R1-F2.8 | Hook and remote `Tools` construction; hosted workflow arguments | Planned runner-tool requirement | Hook/remote always supply `others: []`; hosted workflows pass no `--tool`; matching runs cannot prove these requirements | Capture required executable versions and non-executable runner capabilities in suitable forms |
| R1-F2.9 | Browser qualification | Browser cell | No dedicated comparison establishes the actual browser/runtime family; generic tool presence is the only additional mechanism | Capture and compare the browser/runtime the planned recipe used |
| R1-F2.10 | Shared test build qualification controls | Changed flags/config/profile/linker, features, platform, or pinned nextest | Clean when a truthful proof is supplied: existing execution mismatch tests reject them | Preserve these checks while repairing producer observation |
| R1-F2.11 | Scheduling, advisory, and release projections | Accepted test decision or command readiness decision | Consume the preceding eligibility results; release command policy deliberately reads no supplemental execution proof | Enforce the applicable compatibility contract before credit is projected |

The implementation record's claim that unobserved user-level Cargo configuration
is conservative was corrected in place. An empty claimed identity matches the
empty planned identity; it cannot reveal a real configuration override.

**Repair:** observe or control effective settings at execution, compare the
committed toolchain, and capture required runtime facts. Prefer a small shared
representation for runner capabilities rather than pretending `l2-serial` is a
versioned executable. Extend the existing public decision matrix and include
at least one producer → verifier control using actual hook-emitted facts.

### R1-F3 (high): Local producers omit required reusable activities

**Authority: spec.** “The shared recorder handles reusable runs from `ci-local`,
the pre-push hook, `cross-check`, `ci-seed`, and hosted CI.” Lint reuse must use
verified command completion, and companion work must accompany reusable test
proof. Plan wave 3 explicitly calls for standalone private-checkout execution
and native test, lint, direct-check, and companion recording. The
[hook finish request](../../scripts/ci-push/evidence.rs:448) supplies empty
commands and companions, and standalone `ci-local` unconditionally records nothing.

**Class:** producer adapters execute required activities but omit their reusable
observations or completion proof.

| Instance | Site | Selection checked | Observed result | Expected result |
|---|---|---|---|---|
| R1-F3.1 | `just/ci-local.just`, standalone execution | Clean committed input, ordinary run or `--plan-in` | Prints smoke and never records evidence | Provide the specified isolated reusable path; preserve explicit smoke cases |
| R1-F3.2 | `scripts/ci-push/evidence.rs::finish_request` | Hook lint/direct check | `commands: Vec::new()` | Stage actual status/completion-backed command observations |
| R1-F3.3 | Same hook adapter | Test cell with ordinary companion work | `companions: Vec::new()` | Carry successful companion completions and their report bytes |
| R1-F3.4 | Public command projection and inbox metadata | Honest local command run identity | Only `.github/workflows/ci.yml` is admitted | Admit a bounded, truthful local identity through the existing authorization model |
| R1-F3.5 | Remote adapter and seed's remote leg | L1 selection requiring companions | Remote finish also supplies no companions; seed cannot obtain that missing proof through this adapter | Record required attached activities, or explicitly run the unsupported work through the shared producer |
| R1-F3.6 | Hosted adapters | Tests, command status/completion, companion reports | Clean for adapter presence: corresponding capture/artifact paths exist and library hosted tests run | Retain the working hosted path |
| R1-F3.7 | Shared recorder/verifier | Supplied commands and companions versus missing companions | Clean: records supplied proof; rejects missing required companion activity | Complete adapters rather than weaken these checks |

The 27 hook capture tests pass, but assert staging and capture properties rather
than proving that a real hook result satisfies a planned lint/companion cell.
The implementation log explicitly confirms these omissions. Its concern about
an extra build is addressable using the existing isolated hook cache strategy;
it does not authorize dropping the standalone producer.

**Repair:** finish the local adapters and public metadata admission in this
feature. Add focused producer → verifier tests for standalone tests, hook lint,
and one companion-bearing cell. No extra CI environment or new test tier is
needed.

### R1-F4 (high): Activation restrictions are not honored across callers

**Authority: spec/design.** Plan rule 15 requires that, once the trusted pin
enables the new contract, “missing or mismatched runtime capability disables
evidence credit and new writes.” The rollout must keep old writers from
stripping newer proof. The Python
[activation fallback](../../scripts/ci/evidence_client.py:203) grants legacy
credit and writes after any launcher or protocol error, while hosted producers
ignore the scope job's `evidence_writes` output altogether.

A realistic transition is an open PR still using an older client pin after
canonical main enables the new generation. Verifying the PR's own older binary
does not establish that main still permits legacy credit. Failure to run the
capability command must not silently decide that question in favor of reuse.

**Class:** an unavailable capability decision or an explicit refusal becomes a
less restrictive mode at a downstream boundary.

| Instance | Site | Shape tested or checked | Observed result | Expected result |
|---|---|---|---|---|
| R1-F4.1 | `scripts/ci/evidence_client.py::activation` | Missing `writes`, wrong types, unknown fields, invalid JSON, missing executable, or failed command under R2 | Existing tests confirm `legacy`, `credit: true`, `writes: true` for all | Refuse when an enabled compatible deployment cannot be established; retain legacy only when verified authority/pin supports it |
| R1-F4.2 | Scope → `_area-ci.yml` → `_package-ci.yml`, check/lint/test producers | Explicit `refused`, `evidence_writes=false` | Only proof-generation string is passed; legacy recording and status-based ingestion remain possible | Prevent new evidence publication while preserving diagnostic gate reports |
| R1-F4.3 | Scope → `_wsl-ci.yml` | Same explicit refusal | Legacy observation emission remains selected | Honor the same write restriction |
| R1-F4.4 | `just ci-local --plan` | R2 authority with a refused or active capability decision | Reads authority and verifies directly; never reads activation, defaults to plan 8 | Use the same activation, generation, and credit restriction as the hook |
| R1-F4.5 | Hook | Refused activation | Clean: test asserts no credit, staged bundles, inbox attempts, or store writes | Keep the restriction |
| R1-F4.6 | Cross-check | Refused activation | Clean by wiring: one retained decision gates predecessor lookup and publishing | Keep the restriction |
| R1-F4.7 | Seed | Refused activation | Clean: selects `nothing_verified` and passes the decision through planning/execution | Keep the restriction |
| R1-F4.8 | Core Rust activation | Notes/paused, prior pin, capable pin, incompatible runtime, malformed pin | Clean: explicit legacy/active/refused states; invalid existing pin refuses | Do not undo the core decision in adapters |

The Python activation tests and preview tests were rerun. Hosted refusal follows
directly from workflow inputs: neither reusable workflow accepts a write
permission argument, and the caller passes only `evidence-proof`. This is a
missing code path, not uncertainty requiring a live deployment experiment.

**Repair:** propagate the existing credit/write decision through every caller;
retain ordinary completion/status diagnostics independently of evidence
publication. For an unreadable capability result under R2, execute work and
withhold credit/writes unless a verified prior-contract pin establishes legacy
operation. No new production switch or author ruling is needed.

### R1-F5 (high): A remote retry produces a collection with a missing predecessor

**Authority: defect, also spec.** A realistic second `just cross-check` at the
same main commit obtains a predecessor before running. In evidence-client,
[stage_rig](../../evidence-client/cli/src/producers.rs:1024) puts that ID into
the new observation, but builds a collection containing only the new run.
The public collection parser correctly rejects it because the predecessor is
absent. The spec requires deliberate retries to work under the prerequisite's
original-context checks; naming a predecessor cannot make the resulting attempt
unrecordable.

**Class:** retry producers capture a predecessor ID without retaining the
original context and predecessor evidence required to validate the link.

| Instance | Site | Shape tested or checked | Observed result | Expected result |
|---|---|---|---|---|
| R1-F5.1 | `cross-check.sh` and `main_retry_predecessor` | One existing whole-tier main observation at this head | Captures its ID before launch, including when the prior observation passed | Carry that valid relationship into a recordable retry |
| R1-F5.2 | `cli/src/producers.rs::stage_rig` and `collection_of` | New rig run with that predecessor | New one-run collection contains a dangling `retry_of`; parsing refuses it | Retain the required context, observation, and evidence |
| R1-F5.3 | Hook capture/public hook publishing | Deliberate retry | Hook binds no predecessors; hook publish explicitly rejects `--retry-of` | Provide the supported deliberate retry mechanism without inventing ordering |
| R1-F5.4 | Shared command capture/recording | Bound external predecessor, current command only | Existing capture test reaches recording but still returns an error because predecessor is not retained | Retain the allowed original-run chain when supporting command retries |
| R1-F5.5 | Test collection reader and command record reader | Missing predecessor or wrong original context | Clean: refuse broken graphs | Preserve these restrictions |
| R1-F5.6 | Shared resolution | Complete valid retry chain; unordered same-commit attempts; divergent commits | Clean: valid retry clears its predecessor; unrelated passes do not | Preserve failure ordering |

The passing decision tests place predecessor and retry together in a manufactured
valid collection. `documents::retry_predecessors_stay_in_their_original_group`
and `command_groups_keep_runs_apart_and_retry_links_resolve` verify the missing
predecessor refusals. They do not prove that the actual remote producer can
create the valid relationship.

**Repair:** make the producer retain and carry the prerequisite's valid original
context and predecessor evidence through recording, without rewriting old
observations or joining independent histories merely by cell key. Test two
separate executions through the producer, with the second clearing a first
failure at the same commit. Keep the existing parser protections.

### R1-F6 (high): A failed inbox push prevents retry of the saved submission

**Authority: spec.** “A submission that fails to push retains the attempt and
proof locally for an explicit retry.” In evidence-client,
[Once::create](../../evidence-client/lib/src/inbox_transport.rs:212) writes
`inbox-create-attempt` before pushing. If the push fails without creating a ref,
the next saved-submission attempt refuses to create it because the marker
exists. There can be no ingestion acknowledgment for a ref that never existed.

**Class:** durable local state records an attempted transport operation as if
the remote ref had existed, making a recoverable failure permanently ambiguous.

A temporary public-API probe copied
`inbox_pending_replay_uses_exact_staged_bytes_and_refuses_replaced_members`.
A rejecting pre-receive hook on its temporary bare remote made the first push
fail before a ref was created. After removing that hook, retrying the same
bundle failed with “an absent previously submitted ref needs its durable
lifetime acknowledgment.” No real remote or credentials were used.

| Instance | Site | Shape tested or checked | Observed result | Expected result |
|---|---|---|---|---|
| R1-F6.1 | `submit_saved` → `Once::create` | First push rejected, remote later available | Retry refused despite no remote ref ever existing | Retry the retained immutable submission safely |
| R1-F6.2 | `submit_saved_with_recovery` | Same absent ref, no lifetime ever recorded | Needs remote-lifetime disposition that cannot establish a never-created ref from the local marker | Distinguish never-created and previously closed submissions |
| R1-F6.3 | Generic `inbox::submit` | Failed push acknowledgment | Clean: rechecks a matching remote tip; generic transport can retry identical bytes | Preserve immutable ref/commit matching |
| R1-F6.4 | Saved replay | Ref still exists with identical commit | Clean: idempotent success in existing test | Keep idempotence |
| R1-F6.5 | Saved replay after deletion/ingestion | Previously existing ref absent | Clean protection: refuses blind recreation; recovery checks lifetime acknowledgment | Preserve protection against resurrecting a closed lifetime |
| R1-F6.6 | Hook and remote publishers | Failed submission | Retain the bundle, but their explicit retry reaches the same saved transport defect | Retention must lead to a usable retry |

**Repair:** distinguish attempted, confirmed-created, and uncertain transport
state using the existing recovery policy. Add a narrowly verified recovery for
the never-created case; do not permit blind recreation of an ingested ref.
Changing this internal recovery state is within the requested scope and needs
no author decision. The low-level lost-acknowledgment test bypasses `Once`, so it
does not cover this defect.

### R1-F7 (high): Producer and source-ref restrictions still exclude eligible host evidence

**Authority: spec.** “Remove special eligibility based solely on the `rig`
producer kind,” and “Any eligible submission tied to a verified commit reachable
from `origin/main` may be stored under `main/`. Other submissions use their
verified PR or branch scope.” The new remote
[publish path](../../evidence-client/cli/src/producers.rs:775) still requires
every rig head to be an ancestor of `origin/main` and hardcodes main scope.
Separately, inbox routing classifies by source-ref spelling instead of checking
whether the tested commit is already reachable from main.

**Class:** storage and read eligibility depend on producer/source-ref labels
instead of the verified commit's repository context.

The remote CLI test `a_rig_leg_is_judged_by_its_captured_facts_not_by_its_producer`
actually stops at the `origin/main` restriction after its capture qualifies.
Code inspection confirms that the same check rejects an ordinary unmerged PR
head, even with `--proof-writes attempt-proof`.

| Instance | Site | Shape tested or checked | Observed result | Expected result |
|---|---|---|---|---|
| R1-F7.1 | Remote `captured_rig` | Valid captured run on an unmerged same-repository PR/branch commit | Rejects because head is not an ancestor of main | Submit under verified PR/branch scope |
| R1-F7.2 | Remote `FinishRequest` construction | Eligible remote attempt | Always sets `Scope::Main`, source `refs/heads/main` | Derive scope/source truthfully from the verified context |
| R1-F7.3 | `VerifiedInbox::landed_scope`, consumed by protected inbox ingestion | Source branch and main both point at the tested commit; no merged PR is needed | Returns branch scope | Admit main scope based on verified reachability |
| R1-F7.4 | `VerifiedInbox::eligible` for a main reader | Same branch submission, tested commit already at main, no merged PR | Demands merged-PR context and excludes it | Include eligible evidence reachable from main |
| R1-F7.5 | Merged-PR promotion and late reconciliation | PR evidence promoted after merge | Clean for its separate contract: checks merged PR and input/context proof | Retain squash/rebase safety; it must not be the only route for an already-main host attempt |
| R1-F7.6 | Local branch recording and branch inbox lookup | Matching same-repository source branch | Clean: branch-scoped recording and lookup are implemented | Reuse this scope model for remote producers |
| R1-F7.7 | Legacy rig environment allowlist | Version-1 rig record | Intentionally retains old restrictions during rollout | Keep legacy behavior without applying it to activated proofs |

The public scope probe used a verified inbox fixture and a fake forge with both
main and the source branch at the tested commit. The branch reader accepted its
pass, `landed_scope` returned branch scope, and the main reader accepted zero
cells. This isolates scope from report validity and execution qualification.

**Repair:** derive remote source scope from verified repository context, and
apply the spec's main-reachability rule consistently in ingestion and open-inbox
lookup. Preserve authorization, input-equivalence checks, and merged-PR checks
where promotion actually depends on a merge. Add a remote feature-branch
producer test and the already-main branch-submission control.

## Implementation decisions (informational)

Two independent readers examined the specification, plan, and implementation
log in parallel before this review compared implementation behavior. Neither
found broad permission to omit acceptance requirements. The following inventory
includes the implementer's author-flagged choices and deferrals; none needs a
human to choose a repair.

- **Plan numbering:** keep version 9. The prerequisite already uses version 8;
  version 9 preserves the author's requirement for a distinguishable newer
  contract and a compatible-reader release interval. Renumbering to occupied
  version 8 would defeat that purpose.
- **Proof storage:** keep separately versioned proof on the cell record,
  existing attachments with `attempt-proof-member`, original observation IDs,
  and refusal when required proof bytes are unavailable.
- **Readable facts:** individual platform/build fields support specific refusal
  reasons. The representation is reasonable; missing observation/comparison is
  R1-F2.
- **Checkout state:** distinguish unchecked from failed; shared checkouts do not
  qualify merely because before/after checks pass. Keep isolated hook runs
  independent of changes to the developer checkout and share their dedicated
  `target/ci-push` cache.
- **Reporting representation:** keep coverage objects, deferred-only
  `reporting_only` packages, expanded package gate lists, and explicit empty
  reporting/guard arrays.
- **Old plans:** conservatively select Schematic guard producers for old plans,
  including reused test cells. Keep the hook limited to the plan generations
  its own planner emits, require receipt/embedded-plan generation agreement,
  and retain strict plan-7 compatibility in readers that need it.
- **Internal loader reuse:** using `#[path]` for the strict JSON loader and
  gating its date helpers is an internal organization choice.
- **Environment classification:** the `wsl2-` prefix is the current environment
  naming convention; other execution requirements come from the plan. A future
  explicit environment flag can replace this cheaply if naming changes.
- **Tool matching:** nextest `latest` need not trigger a network lookup.
  Omitting compiler comparison, ignoring command build settings, and treating
  runner capabilities as missing versioned tools require the repairs in R1-F2.
- **Unavailable sources:** retain known failures when inbox reads fail;
  distinguish intentionally unconfigured readers from failed configured reads.
  Per-cell unavailable results after bounded freshness retries are appropriate;
  preserving older whole-operation errors without inbox lookup is compatible.
- **Command scheduling:** let the new-plan Rust verifier decide lint/check
  eligibility and L1 substitution; represent direct command coverage without
  synthetic test counts. Keep dependent compilation and archive-path scans
  executable. Separate command/test ordering implementations are acceptable
  provided they preserve the same ordering rules.
- **Planning order:** keep version 8 as the dormant default and select version 9
  through activation. Select requirements before evidence/constraints, keep
  anchor requirements stable, and compute deferred PR rows separately while
  preserving dispatched rows from the dispatch selection.
- **Evidence overlays:** keep evidence before execution constraints for narrowed
  cells, stable guard demand, and ordinary companion-cell reuse only when the
  companion proof is present.
- **Hook command/companion deferral:** the stated workflow-identity allowlist
  obstacle is real, but adding truthful local admission is part of R1-F3.
- **Standalone smoke-only choice:** avoiding a second build does not justify
  removing the specified reusable path; R1-F3 recommends using isolation with a
  persistent build cache.
- **Legacy smoke publication:** retaining legacy notes behavior for non-checkout
  preflight reasons is consistent with staged rollout. New-contract proof must
  obey the stricter qualification contract.
- **Declared build facts:** plan-derived hosted facts, constant linker/config
  values, and omitted runner observations are reviewed in R1-F2, rather than
  reserved for an author decision.
- **Smoke proof:** recording truthful nonqualifying proof is appropriate. Losing
  that proof when the listing is unavailable is R1-F1. A host-compatible
  planner-narrowed run should retain the specified cross-environment allowance;
  capture's current smoke warning is conservative, but must not become a
  producer veto when completing the reusable paths.
- **Retry deferral:** enforcing preselected predecessors but not constructing a
  valid recordable chain is incomplete work, addressed by R1-F5.
- **Public proof payloads:** keep bounded public tokens, references restricted
  to carried bytes, and automatic inbox generation selection from records.
- **Hosted transport:** temporary one-observation binding followed by checked
  rebinding during import is reasonable. Separate command proof artifacts avoid
  replacing status uploads after completion exists.
- **Remote capture:** before/after remote sessions with local finishing,
  building the tested client's binary per leg, and cleaning native disposable
  clones are implementation choices consistent with existing remote execution.
  Main-only producer eligibility is R1-F7.
- **Workflow seam:** `evidence-proof` is a reasonable internal input when fed by
  the single capability decision. It must also honor refused writes, R1-F4.
- **Capabilities:** exact advertised generations, rather than greater-than-or-
  equal comparison, correctly describe protocol compatibility.
- **Offline behavior:** an unavailable pin must not silently grant stronger
  credit than can be established. The broad launcher fallback and refusal
  propagation are R1-F4. Authority-specific pause restrictions still apply
  separately from the activation object's legacy flags.
- **Two planning jobs:** promotion and scope each need a retained capability
  decision when each resolves a plan; reading it in both jobs is not by itself
  an acceptance defect.
- **Advisory binding:** overlay changes plan bytes, so validating head and exact
  requirement cells rather than comparing the final plan digest is reasonable.
  Keep the documented format-only digest check and diagnostic rendering of
  invalid flags outside the merge gate.
- **Guard-only owners:** do not save incomplete shared caches; count extra
  guard-only jobs; preserve the old-planner fallback when its guard flag is
  absent. Selected guard plus archive work shares one owner/invocation.
- **Cross-check activation:** one retained decision supplies authority and write
  mode for every leg. Scope receipts remain separate from outcome evidence.
- **Release fallback:** retaining the older plan during the compatible-reader
  release interval is appropriate; activation failure must still obey R1-F4's
  credit/write restrictions.
- **Workflow test harness:** modeling earlier step outputs is preferable to
  hardcoded activation values.
- **Inbox command deferral:** this was completed in Phase 3. The final inbox
  command test qualifies before and after ingestion; the stale present-tense
  frontmatter statement was corrected in the implementation log.
- **Failed push deferral:** preserving existing lifetime safety is sensible, but
  the explicit saved retry still needs to work; R1-F6 covers the missing
  recovery rather than moving it into another feature.
- **Test seams:** stubbed SSH shell tests, separate hosted/inbox tests, omission
  of an unsupported-mode case when all current transports support both modes,
  and separate anchor tests are not independent blockers. The findings identify
  the specific producer-to-reader gaps those tests missed.
- **Deployment deferral:** live cutover, release/pin updates, and protected-main
  deployment checks are explicitly operator/merge prerequisites. Fixture
  rehearsal is useful and does not claim deployment. Cross-OS smoke runs that
  could not publish evidence are not reused proof, but their publication status
  does not itself block this code review.

## Input robustness and verification

The default outcome for malformed stored proof, session, plan, or advisory
documents is a located error and no qualifying credit. Fields use explicit
validators and strict JSON loaders rather than serde's absent/null conflation.
The important exceptions are versioned absence of supplemental proof, explicit
empty selections, and optional filter/runtime fields. R1-F1 concerns the semantic
credit given to absent proof; R1-F4 concerns the Python caller undoing an invalid
activation result's conservative outcome.

| Boundary | Field/document shapes checked | Result |
|---|---|---|
| Cell-record proof map and shared proof validators | Valid control; absent, null, wrong whole type, mixed/all wrong entry values, empty proof object, binding mismatch; empty map separately | Malformed forms produce located errors; v2 empty map is structurally valid, but its qualification is R1-F1 |
| Capture session | Required-field absence/null/type changes; empty identity/selection fields; optional filter/features; duplicate keys and trailing JSON | Existing public `SessionDocument::load` matrix passes |
| Reporting plan | Required arrays, null/type/member changes, explicit empty selection, contradictory dispatch coverage, guard selection, integer generation; strict JSON | Public `Plan` tests pass; explicit empty lists remain meaningful |
| Advisory | Required identity, source, version and outcome fields; absent/null/wrong-type/empty forms; duplicate keys and trailing content | Library and rendered-report tests pass; errors degrade advisory output without changing the merge gate |
| Capability decision adapter | Positive legacy/active/refused controls; malformed/missing fields, type errors, invalid/trailing JSON and failed executable | Existing Python tests pass while asserting the permissive fallback reported in R1-F4 |

The smell sweep covered `serde(default)`, `Option<T>`, `filter_map`,
`unwrap_or_default`, and `.ok()` in the new proof/session/reporting/advisory and
activation readers. Optional Rust representations are parsed through explicit
presence-aware validators. The capture backend list's `filter_map` follows a
validated observation; this is not a separate permissive parser defect.

Tests run during this review:

- `evidence-client/just test`: **699 passed, 1 skipped**, 11.551 seconds of
  test execution; no test reached five seconds.
- Hook capture through `just _test repo-deps --lib ci_push::tests::capture`:
  **27 passed**; no test reached five seconds.
- Advisory rendering through `just _test repo-deps --bin ci-rollup advisory`:
  **116 passed**; no test reached five seconds.
- Python activation, preview, plan-generation/guard, and seed-authority checks:
  **57 passed** in 9.772 seconds total.
- Temporary public-API probes: four qualification/capture probes and one saved
  failed-push probe passed their assertions of the observed defects; each test
  took less than one second. The scope probe separately checked the branch/main
  routing result and passed in 0.047 seconds. Temporary Rust additions were
  removed after execution.

An initial hook test invocation with an unescaped filter expression failed in
the Just wrapper before running tests; the simpler supported name filter above
completed successfully. No formatter, repository commit, push, production
workflow, or credential mutation was performed.

Level 1 is appropriate for the requirements reviewed here: immutable records,
Git/transport behavior, command completion, qualification, planning, and report
text. These are not keyboard-encoder or terminal-rendering promises. The
implementation's portability evidence remains distinct from these fake-host
decision tests, and cross-OS proof is left to CI as requested. The record's
reported L1 runs contain no recorded slow-test failures.

## Implementation record corrections

On 2026-11-21, corrected two statements in `implementation-log.md`, with dated
verification notes: inbox command candidates were completed after the earlier
phase deferral; and invented empty Cargo configuration is not inherently a
conservative refusal. The spec's review count is now 1. Its completion flag was
not set because findings remain.
