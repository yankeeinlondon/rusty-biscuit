---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): Duplicate plan identities reach runnable output'
  - 'R1-F2 (high): Dirty selections share committed-tree lookup keys'
  - 'R1-F3 (high): Local plan previews bypass verification binding'
  - 'R1-F4 (high): The rollback restores retired scope-note selection'
  - 'R1-F5 (high): Three L1 tests still compile the planner inside their deadlines'
human_review: true
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-26T01:39:59-08:00'
spec: 2026-11-06-rust-ci-planner/spec.md
implemented: true
description: 'A **feature** review of `2026-11-06-rust-ci-planner/spec.md`'
feature: 2026-11-06-rust-ci-planner/review-1.md
human_review_items:
  - 'R1-F3: `just ci-local --plan` over a diff now plans as `--event pull_request` (Linux and macOS, not all four) so its context can bind a verified decision; a context has no event-less form'
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/log.md
implemented_by: claude/opus
next: 2026-11-06-rust-ci-planner/review-2.md
---

# Review 1

The implementation is not production ready. Five findings remain. Each has a recommended repair within the existing design; none needs an author ruling. Production release, credentials, pins, and live acceptance remain deployment steps already allowed by the plan, rather than additional findings.

The review covered the specification, the revised plan, the implementation log, planner selection and discovery, context construction and admission, verification binding, workflow projection, the changed transport and retention interfaces, caller migration, and the deployment rehearsal. Two sub-agents independently collected implementation decisions from the log and the spec/plan in parallel. This is the first review, so there are no earlier findings to reconcile.

## Findings

### R1-F1 (high): Duplicate plan identities reach runnable output

**Authority — spec:** acceptance requires “Validation refusing malformed plans, unsupported versions, unplanned cell environments, duplicate identities, and oversized dispatch output before runnable output is committed.” Retaining the predecessor's permissive validator does not satisfy that explicit requirement.

**Defect class:** identity collections are validated record by record without enforcing uniqueness before their records drive selection admission and dispatch.

The shared [resolved-plan validator in evidence-client](../../evidence-client/lib/src/plan_contract/validate.rs) inserts areas and packages into maps and collects cell identities into a set, losing the evidence of repetition. It does not reject repeated environment names either. In ci-planner, [selection validation](../../ci-planner/lib/src/decisions.rs), [workflow projection](../../ci-planner/lib/src/projection.rs), and [carried application](../../ci-planner/lib/src/apply.rs) accept these documents. Verification later rejects duplicate requested cells, but projection and compatibility application already emit runnable output without verification.

Reproduction: copy `ci-planner/tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json`, append a copy of the first record in one collection, and serialize as compact, sorted JSON. The untouched control succeeds. Run both:

```sh
target/debug/ci-planner project --plan edited.json
target/debug/ci-planner apply --selection edited.json
```

The same documents were also passed to the public `ci_planner::validate_selection` API by a standalone Rust probe linked against the built library. No production source or test was changed for the probe.

| Child ID | Identity collection | Shape tested | Observed result through selection validation / project / apply | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Cells | Exact duplicate `{package, environment, gate}` | All accept; selection grows from 9 to 10 cells; both commands emit output | Reject before output |
| R1-F1.2 | Packages | Exact duplicate package record | All accept; workflow package output grows | Reject before output |
| R1-F1.3 | Environments | Exact duplicate named environment | All accept | Reject before output |
| R1-F1.4 | Areas | Exact duplicate area record | All accept; projected area output grows | Reject before output |
| R1-F1.5 | Build owners | Exact duplicate first build record | All reject: one build key has two owners; stdout empty | Clean |
| R1-F1.6 | Dispatch rows | Duplicate first `darkmatter/test` row | All reject: one cell dispatched from two rows; stdout empty | Clean |

The downstream sweep also checked lookup admission: `admission::check_candidate` calls `validate_selection` and then checks context fields, with no additional uniqueness check. Thus the public validation reproduction reaches the same unchecked decision on that path. `verify_selection` constructs `VerificationRequest`, whose duplicate-cell guard is a useful later defense, but does not protect callers that only project a plan. Build ownership and row uniqueness already have independent guards, as the clean reproductions above demonstrate.

**Repair:** reject duplicate area, package, environment, and cell identities in the shared resolved-plan validator, before building maps or sets. Keep the existing build and row guards. Add a control and one duplicate case per identity collection through the public result, plus a CLI wiring case asserting empty stdout and no new plan file. This is a bounded validation repair; it needs neither a new format nor a schema redesign.

### R1-F2 (high): Dirty selections share committed-tree lookup keys

**Authority — spec:** “Dirty-tree previews may be useful locally but cannot publish reusable committed-tree plans.” The discovery contract also requires publication inputs to come from the committed tree. The revised plan's discovery decision requires validating that membership and inputs belong to the requested committed snapshot for publishable requests.

**Defect class:** a context identifies committed inputs while selection reads mutable filesystem inputs that the context does not bind.

In ci-planner, [the command adapter's context constructor](../../ci-planner/lib/src/adapter.rs) always sets `worktree_preview: false`. [Policy identity](../../ci-planner/lib/src/context.rs) hashes ten fixed files and relies on the head tree for other inputs, including member manifests. The CLI then selects through `FsWorkspace` and Cargo metadata from the filesystem. Neither context nor resolve proves that this filesystem is the requested tree.

A realistic case is a developer editing a package's CI features and running the context/resolve commands before committing. The dirty request can publish a second selection for the original context, causing a durable conflict, or reuse the committed selection and hide the edited behavior.

Reproduction used a scratch `git archive HEAD` copy with read-only access to the original object database. To run the current planner against that earlier committed fixture, its `scripts/Cargo.toml` control removed the two retired companion-suite declarations, as the corpus replay similarly does. That common amendment was held fixed throughout. Commands used `--all --event pull_request`, the same base/head, repository ID, integration ref, policy files, and implementation. The only edit between control and experimental runs was `biscuit-hash/lib/Cargo.toml`: `all-features = true` became `false`.

| Child ID | Decision site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | CLI `context` | Control versus edited member manifest | Both say `publishable: true` with context key `86d5f439…09a8191` | Detect the preview, or read the committed snapshot |
| R1-F2.2 | CLI `select` / Cargo discovery | Same member edit | Control package has `test_args: --all-features`; dirty package has empty `test_args` | A committed selection must use committed feature policy |
| R1-F2.3 | CLI `resolve`, absent candidate | Same context file, member edit | Both calculations succeed and write publication claims for different selections under that key | Dirty calculation must not produce a reusable claim |
| R1-F2.4 | CLI `resolve`, existing candidate | Control selection/claim supplied in a valid lookup snapshot, dirty manifest retained | Reports reuse and returns `--all-features`, although fresh dirty calculation returns no flag | Dirty preview must not borrow the committed selection |
| R1-F2.5 | Fixed policy inputs | Member-manifest edit compared with policy framing | Member manifests are outside `POLICY_INPUTS`; fixed files are explicitly framed with their bytes | Fixed-file framing is clean for identity separation, but cannot establish whole-tree cleanliness |
| R1-F2.6 | Hook adapter | Dirty checkout or pushed revision different from HEAD | Existing `review.rs` guard materializes the committed tree before selecting; rechecks checkout departure | Clean by the explicit committed-tree guard |
| R1-F2.7 | Hosted adapter | Scope checkout at the admitted revision | Workflow uses the selected revision in its checkout; no user edits are part of this path | Clean for the normal hosted input; retain the library/CLI guard |
| R1-F2.8 | Library context API | Explicit `ContextRequest.worktree_preview = true` | Existing context tests prove no shared key or claim | Clean when caller marks the request correctly |

This sweep follows the mistaken identity through calculation, claim creation, and admission, rather than stopping at the context hash. The hook's guard is the model for the intended separation; setting a boolean to false is not equivalent to that guard.

**Repair:** establish a committed-input boundary for publishable CLI context/resolve requests. Either select from the specified committed snapshot or verify the checkout matches it and make mismatches unpublishable. Include member manifests, test/source inputs, area recipes, untracked discovery inputs, and a requested head different from the checkout head. Recheck before producing a claim so edits between context and resolve cannot publish. Preserve the existing local preview behavior. Reuse the repository's discovery facilities rather than adding a separate shell-based status parser.

### R1-F3 (high): Local plan previews bypass verification binding

**Authority — spec:** “The planner binds the result to the selection digest, planning context, and exact requested cell list at the point of verification”; “The same binding applies across a process boundary. A bare serialized result cannot authorize reuse.” The revised plan explicitly requires fresh bound decisions for a committed `just ci-local --plan` preview.

**Defect class:** one production adapter discards the verifier's binding fields and sends only accepted cells into the compatibility application path.

The [local preview recipe](../../just/ci-local.just) still invokes `scripts/ci/evidence_client.py verify`, captures an accepted-cell array, and calls `planner calc apply --accepted-cells …`. The [Python verifier adapter](../../scripts/ci/evidence_client.py) projects the full decision down to accepted cells, rejections, and blockers. This drops the plan digest, repository, head/tree, requested scope, complete ordered decisions, and policy digest before ci-planner sees it. The new bound application API exists but is not used here.

The raw CLI's compatibility behavior is not itself an extra requirement to remove. The defect is that a required production adapter still uses it to authorize reuse.

| Child ID | Adapter/site | Shape tested or invariant checked | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Local committed `--plan` preview | Verifier success under R2 credit | Recipe passes only accepted/rejected projections to raw apply | Pass the complete bound decision and receiver-derived context |
| R1-F3.2 | Raw application reached by that recipe | Copy the darkmatter fixture, change plan head to forty `2` digits, supply a passing reusable L1 cell carrying head forty `1` digits | CLI exits 0 and marks that cell `state: reused`, `execution: reuse` | Production binding must refuse the different head/plan before reuse |
| R1-F3.3 | Hosted scope on R2 | Same mismatch class | Uses `--verification`, `--context`, and explicit `--scope`; passing adapter tests refuse another digest, head/tree, scope, policy, or decision order | Clean |
| R1-F3.4 | Hook on R2 with credit | Same mismatch class | Calls `verify_selection` then `apply_evidence` with receiver-derived context; passing binding tests reject transplant/incomplete results | Clean |
| R1-F3.5 | Paused/withheld-credit hook and workflow | No verified credit | Apply no accepted evidence | Clean: no reuse authorization exists to transplant |
| R1-F3.6 | Notes compatibility branches | Historical authority | Still use the compatibility interface | Outside the R2 cutover's allowed production authority; do not use this as a model for the R2 local path |
| R1-F3.7 | Local `--plan-in` | Already-reviewed execution plan | Projects the supplied execution instructions; does not obtain fresh accepted cells in this preview block | Distinct contract; preserve it |

The edited-head reproduction exercises the exact raw apply command the local recipe uses. The bound route's passing tests cover the same class with full decision documents, including rejection of another selection/context and missing or reordered decisions.

**Repair:** have the committed local preview retain `evidence-client verify --output json`, build its own context and scope, and call bound apply. On verification or binding failure, keep the pristine selection and show that nothing was reused. Add one test through the local recipe proving valid binding, one transplanted decision rejection, and that no reselection occurs during the overlay. Keep the compatibility seam for frozen parity callers if still useful.

### R1-F4 (high): The rollback restores retired scope-note selection

**Authority — design:** the revised plan's deployment decision requires a coordinated rollback that “keeps R2 verification and uses fresh Python-calculated scope without scope-note reuse or publication.” Phase 6 requires that rollback to be rehearsed. The spec requires historical scope refs to remain historical after the coordinated transport switch.

**Defect class:** the rollback reverses the entire transport migration instead of changing the planner adapter while preserving the retired transport boundary.

The [rehearsal's rollback step](deployment/rehearse.sh) reverse-applies `cutover.patch` and asserts that the result equals the bootstrap. Its checks then positively require scope-note fetching, verification without an authority guard, and hook publication under R2. The [deployment instructions](deployment/README.md) acknowledge this divergence but still prescribe that operation. This is not the rollback the plan selected.

| Child ID | Rolled-back site | Input/condition | Observed result from patch and rehearsal assertions | Expected result |
| --- | --- | --- | --- | --- |
| R1-F4.1 | `ci.yml` evidence fetch | R2 authority | Fetches `refs/notes/ci-local/scope` | Leave historical scope notes unfetched |
| R1-F4.2 | `ci.yml` ordinary PR scope | Matching base/head/tree/event/generation receipt, including a pre-cutover receipt | `scope-verify` can adopt its selection; policy date and planner identity are not bound | Calculate fresh scope with the predecessor |
| R1-F4.3 | Hook scope publisher | R2 authority | Restored `publish_scope` records and publishes scope receipts again | No scope-note write/publication |
| R1-F4.4 | Evidence qualification | R2 authority | Validation notes remain notes-only; qualification stays on R2 | Clean; preserve this separation |
| R1-F4.5 | Current forward cutover | Normal planning | Retires live scope-note invocation; negative fetch refspec is deliberate | Clean; retain it in rollback |

Verification was by reading the exported cutover reversal and `rehearse.sh`'s explicit assertions at step g, alongside its recorded successful run. The defect is the asserted target state itself, not a missing external production test. No production rollback was attempted during review.

**Repair:** export a dedicated coordinated rollback patch that restores the Python planner calls but keeps the scope-note fetch exclusion, removes receipt adoption, and leaves scope-note publishers disabled. Rehearse with an otherwise matching historical receipt present: scope must calculate afresh and make no note write. Keep R2 qualification. Update the checklist and rollback file inventory to name this patch instead of a plain cutover reversal. This stays within the existing decision and needs no author choice.

### R1-F5 (high): Three L1 tests still compile the planner inside their deadlines

**Authority — spec/testing contract:** verification must follow the Rust testing skill. The review's explicit readiness rule makes an L1 test over five seconds failing, and ten seconds or longer fails even on a loaded host. The implementation log records three 30-second timeouts and attributes them to a 26-second cold planner build. Warming the build cache does not remove that failure mode.

**Defect class:** tests of a downstream plan consumer perform a production tooling build inside the measured test body.

In repo-deps, [the archive consumer tests](../../scripts/ci-build-archive-tests.rs) and [the rollup consumer test](../../scripts/ci-rollup-tests.rs) call `ci-planner.sh calc`. Without `BISCUIT_CI_PLANNER`, that launcher executes `cargo build` before selecting. The existing Nextest setup builds and exports `ci-build`, not `ci-planner`. A source edit or relocated archive can therefore charge planner compilation and Cargo-lock contention to all three tests.

| Child ID | Test/site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F5.1 | `ci-build archive::tests::every_build_record_the_shipped_planner_writes_round_trips_through_this_reader` | Cold planner after implementation source edits | Implementation log: 30-second timeout; shared helper still calls `calc` | Build outside the test; test finishes within L1 budget |
| R1-F5.2 | `ci-build archive::tests::every_real_build_record_declares_only_payloads_the_producer_can_emit` | Same cold input and helper | Implementation log: 30-second timeout | Same |
| R1-F5.3 | `ci-rollup tests::the_real_planners_plan_rolls_up` | Same cold input, separate launcher call | Implementation log: 30-second timeout | Same |
| R1-F5.4 | All three on warm checkout | Review's canonical `just test repo-deps` | 1,165 passed, one skipped, none at or above five seconds | Clean warm control; does not exercise or repair cold compilation |
| R1-F5.5 | Existing `ci-build` fixture setup | Downstream tests needing built `ci-build` | Nextest setup exports its prebuilt path before tests | Clean pattern to extend for the planner |
| R1-F5.6 | Planner prebuilt smoke tests | Toolchain-disabled operations and one canned metadata miss | Passed in the 746-test planner run, none slow | Clean; keep the launcher build test separate from consumer-shape tests |

The sweep covers both call sites of `shipped_planner_plan` and the separate rollup spawn. The implementation measured the cold build alone at 26 seconds with load average 7.5, then the tests warm at 1.1–1.5 seconds and a warm package run with none slow. The current source still contains the identified build dependency; this finding does not depend on manufacturing another expensive cold build during review.

**Repair:** build the checkout's planner once before Nextest starts these tests and inject `BISCUIT_CI_PLANNER`, following the existing setup-script pattern. For relocated archive execution, supply the compatible prebuilt tool explicitly. Keep a separate bounded launcher test for source freshness. Verify the three consumer tests with an otherwise cold target directory and in their package run. Do not increase timeouts, retry, or rename them into a skipped tier.

## Verification and acceptance coverage

All relevant automated behavior here is appropriately Level 1: planning, filesystem/Git inputs, machine JSON, subprocess wiring, and fake-store transport do not require a real terminal or physical keyboard. The spec does not require a terminal rendering interaction that would need Level 2 or Level 3. No terminal or browser window was opened.

| Requirement | Strongest evidence inspected or run | Review conclusion |
| --- | --- | --- |
| Preserved selection, scheduling, dependent checks, archive-only owners, narrowed readers, nested areas, rename/deletion, release inputs | In-process planner decision tests, frozen replay, CLI wiring | Passed; 19 frozen cases plus five reference helper tests |
| Plan validation before dispatch | Public selection probe and CLI mutations, plus existing invalid-version/budget/environment tests | Duplicate-identity gap is R1-F1 |
| Complete context identity and publishability | Context/admission tests plus actual context/select/resolve scratch reproductions | Dirty adapter gap is R1-F2 |
| Fresh bound evidence without reselection | Library binding tests, toolchain-disabled CLI smoke, hook and workflow wiring | Local preview gap is R1-F3 |
| Trusted publication, conflicting producers, interruption/retry, selection-only inbox, forged sources | evidence-client L1 publication/inbox/transport tests using local fakes | Passed in scoped suite; no live credentials used |
| Retention citations, racing references, partial deletion/retry, unknown inventory | evidence-client L1 retention tests using local fake store | Passed in scoped suite |
| Coordinated bootstrap/cutover and rollback | Exported patch boundaries, rehearsal code and recorded runs | Forward boundaries documented; rollback divergence is R1-F4 |
| Fast, live test placement | Declared L1 modules/targets, canonical test runs, tier coverage | No stranded tests; historical cold timeout remains R1-F5 |
| Release assets/pins and first live adoption | Fixture installation/checksum/compatibility tests and recorded rehearsal | Live release/pins/acceptance are explicitly staged deployment work |

Commands run for this review:

| Command | Result |
| --- | --- |
| `just test` in ci-planner | 746 passed, no skips, none at or above five seconds |
| `just reference-replay` in ci-planner | 24 passed: 19 cases and five helpers |
| `just test` in evidence-client | 1,267 passed, two skipped, none at or above five seconds |
| `just test repo-deps` at root | 1,165 passed, one skipped, none at or above five seconds in this warm run |
| `just check-tier-coverage ci-planner` | No stranded tests |
| `just check-tier-coverage evidence-client` | No stranded tests |
| Shipped CLI duplicate/control reproductions | Results in R1-F1 |
| Standalone public-library selection probe | Same duplicate acceptance and build/row refusal as R1-F1 |
| Shipped CLI context/select/resolve reproductions | Same-key divergent calculation, claim emission, and old-selection hit in R1-F2 |
| Shipped raw apply with a different head | Reused cell as reported in R1-F3 |

No formatter, production deployment, commit, or push was run. Cross-OS evidence was not made a review readiness condition.

## Input robustness review

The default for newly versioned transport and adapter documents is a located error before selection, dispatch, or publication. The existing public tests exercise the strict loader and shared field validators; repeating every field across every document would add cost without testing another decision.

| Loader/validator family | Public coverage inspected and executed | Exceptions and limits |
| --- | --- | --- |
| Strict JSON loader | Duplicate keys, invalid/trailing bytes, document type, unsupported versions; context/transport/decision APIs and CLI wiring | Exact plan-byte limit differs from larger adapter snapshot limit; both are bounded |
| Context, claim, envelope, conflict, compatibility, lookup snapshot | Required/nullable fields, absent/null/type/empty distinctions, collection elements, nested versions and cross-field rules in `plan_transport` and planner adapter tests | Nullable proof digests and absent selection bytes are explicit states, not silent defaults |
| Environment table and build contracts | Field shapes, capability governance, dates, malformed event lists, producer/guest consistency | Plan intentionally authorizes absent/null/empty `events` as default events; tests explicitly state this deviation from Python |
| Package CI metadata and sidecars | Defaults versus explicit null, mixed/every-invalid list elements, native maps, tool names, unknown fields, source-input paths | Some absent package policy means the declared default; explicit null is rejected for typed load-bearing leaves |
| Baseline/release TOML | Duplicate/redefined keys, invalid/trailing syntax, dates, invalid versions, governance and candidate validation | Absent/zero-byte skip baseline is explicitly empty policy; empty `tests` is preserved |
| Request JSON readers | Release candidates, constraints, failures, accepted compatibility inputs, rejections, anchors, release comparison | Legacy compatibility readers retain documented predecessor shapes; production R2 binding must use the strict bound path (R1-F3) |
| Resolved plan | Existing shape/version/environment/build/row tests and review's duplicate mutation sweep | Collection identity validation is incomplete (R1-F1) |

The source sweep searched `serde(default)`, `Option`, `filter_map`, `unwrap_or_default`, and `.ok()` uses. Many are post-validation projections or explicit compatibility behavior. No blanket claim of stricter-than-spec parsing is made. The actionable defects found at these boundaries are listed in the findings inventory above.

## Implementation decisions (informational)

These decisions do not need an author stop. Unless a repair is named, the recommendation is to keep the implementation's choice. The items that violate an explicit requirement already have ordinary, unblocked findings above. Previously deferred work that later landed is identified so it is not mistaken for outstanding scope.

### Reference baseline and parity fixtures

- Freeze branch commit `8c245898a`, preserving the landed post-merge environment schedule rather than older main behavior. This follows the spec's baseline rule.
- Keep the corpus in the owning planner area, with 2,426 loose content-addressed blobs, roughly 60 MB; preserve large realistic cases rather than dropping coverage or introducing an opaque archive.
- Minimize recorded inputs only when predecessor replay stays identical; recapture an affected case without minimization if future selection reads more input.
- Record canned verifier and release-guard responses. This tests planner interpretation independently of those tools' own suites and network availability.
- Initially run the reference guard in the Python suite, then transfer it to Rust before retirement. That transfer is complete.
- Preserve the otherwise-unused `--proven-event` interface for the required proven-push regression.
- Use branch commit `34a581e8f` for deletion/rename coverage and synthetic alpha/beta workspaces for the historical dependent-check regression.
- Amend frozen release configuration to register the new CLI, rather than recapturing unrelated workspace changes.
- Amend retired companion names in frozen inputs and normalize only their affected records/contracts in comparison. A dedicated test guards the amendment; all 19 corpus cases remain live.

### Library shape and compatibility behavior

- Keep insertion-ordered JSON plan internals with typed public requests, selections, and bound decisions. This is a reversible internal structure that protects canonical parity.
- Generate policy constants and the suite registry once from the predecessor; do not keep a production Python generator dependency.
- Use a synchronous verifier closure, with production adapters supplying the shared client's decisions.
- Keep bound `apply_evidence` and raw `apply_carried_evidence` over one overlay core. Retaining the compatibility seam is reasonable; its production local-preview use must be repaired under R1-F3.
- Require canonical selection bytes rather than accepting multiple byte forms for one value. This matches stored plans and simplifies exact binding.
- Reject ineligible acceptance for pending/prohibited cells and mismatched filters; preserve already-settled gaps/omissions. The verifier should not contradict selection policy.
- Use each requested cell's own decision, not the aggregate accepted-evidence array; leave L1-to-check substitution with the shared verifier.
- Keep execution-ban evaluation in callers after evidence application. No host ban is published as common scheduling policy.
- Accept absent/null/empty environment events as defaults, as the revised plan explicitly chooses; preserve invalid nonempty shapes as errors.
- Conservatively refuse inherited reuse under notes authority; retain the existing authority tool boundary when a value was not supplied.
- Skip symlinked directories and infer unlisted corpus directories as links for replay compatibility.
- Fold Windows path identity while reading the stored spelling. The earlier Windows check motivated that bounded portability repair.
- Use `tempfile` as a normal dependency for same-directory atomic replacement.
- Evaluate policy dates explicitly in UTC. Independent commands crossing midnight may refuse their mismatched context and should be rerun together; no stronger clock guarantee is required.
- Preserve the predecessor's runtime exit 1 for a missing arguments file.
- Rename two tests whose ordinary descriptive names accidentally selected a non-L1 tier. This is completed coverage repair.
- Accepting duplicate cell identities was proposed as parity preservation. R1-F1 recommends the explicit spec requirement instead; no author decision is needed.
- Keep three private representation helpers for now. Consolidation was deferred as mechanical cleanup, not unfinished public functionality.
- Treat an expiry of `9999-12-31` as having no representable next boundary, so a generated claim remains readable.
- Keep the retired scope-receipt row advertised in the existing compatibility table. It does not restore a live reader.

### Context, transport, publication, and retention

- Represent whole-run and post-merge proofs by nullable digests; keep both `diff_kind` and `full_workspace` with their consistency rule.
- Separate producer-free submitted claims from verified publication envelopes. The protected writer derives provenance after the submission ID exists.
- Add optional selection attachments without bumping inbox submission generation 2 or receipt generation 1. Older strict readers refuse the extension safely; activation and pin compatibility checks still matter.
- Require a submission to carry selection or results, never both. Give later outcomes a distinct identity.
- Publish an eligible selection before its source lands, while result ingestion retains its landing checks. This preserves pre-PR usefulness under existing submitter trust rules.
- Permit only the shared writer's empty `collections/` subtree for selection-only submissions.
- Restrict hosted publication to admitted main push/manual runs and refuse PR/scheduled artifacts. Retain the existing tested-head check for an admitted later main tip.
- Treat oversized/corrupt/unavailable candidates as conservative named misses rather than adding a separate public error taxonomy for each transport failure.
- Keep candidate snapshot types and collection in evidence-client; workflow callers enforce authority before collection.
- Retain earlier retention readers while introducing sweep generation 3, certificate generation 2, and the supersession page. Old clients fail safely until repinned.
- Withhold every plan deletion when plan inventory is uncertain, while allowing unrelated evidence retention to proceed. Record partial deletion/withholding and leave the pointer unmoved.
- Count post-merge records and historical anchor certifications as plan citations. Keep conflict markers without treating both conflicting selections as live citations forever.
- Group supersession by exact integration base. Main-push lookups may accumulate and are not reused; the spec explicitly chooses this grouping, so changing it is not a review repair.
- Frame the implementation's source files with normalized line endings and require a repository checkout to build its assets. Asset-only distribution makes this acceptable.
- Hash ten fixed policy paths and effective capability/skip declarations, relying on the tree for committed member inputs. The design is reasonable once R1-F2 establishes that the inputs really are committed.
- Always recalculate push/recheck selection. Exclude anonymous, preview, partial-path, release, manual-full, and unbound-path requests from publication.
- Treat request/context contradictions as usage errors; prefer published provenance when all eligible candidates agree.
- Keep plain `apply --context` identity checks separate from bound application. The bound command checks verification identity before reuse.
- Allow nested JSON member order to differ in reused projections while preserving semantic output and canonical plan bytes.

### Caller migration and deployment

- Move hook diff integration, the repo-deps dependency, derived context binding, and adapter wiring in later phases. Those early phase deferrals are complete.
- Have the hook publish without collecting selection candidates. Push contexts calculate afresh; ordinary hosted PR lookup remains useful.
- Withhold hook publication unless authority, activation, repository identity, and context publishability permit it. Model a null-base push explicitly as unavailable-base context.
- Require an explicit, main-only failure-overlay flag. Other contexts conservatively execute unproved work.
- Do not upload manual recheck selections while their claim event differs from the originating run's event. Recheck selection is always fresh anyway.
- Keep the evidence-client bootstrap workflow until its first provenance-bearing release has completed.
- Use `calc` for fresh local planning/overlay and `carried` for supplied-plan projection; recheck host bans against units actually executed.
- Register Rust area-rule and registry input ownership in the existing selection guards.
- Allow companion suites/area-drift tools to build a planner if none is injected. Consumer L1 tests must get a prebuilt planner under R1-F5.
- Keep the release allowlist in both current owning surfaces with equality validation. Consolidation is cheap to do later and not needed for this port's correctness.
- Delete the retired Python planner path from gate-input policy rather than inventing a global source trigger. The current Rust/Python global-input projections both subtract orchestration-only paths; no demonstrated qualification error from that removal was found. Preserve the narrow selection contract.
- Record bootstrap and cutover as reproducible patches from a temporary Git index instead of making unauthorized commits.
- Use baseline `f7cc37c24` because earlier branch history interleaves prerequisite work; document that history must land before the bootstrap patch applies to main.
- Redraw bootstrap to contain the final planner/evidence-client and plan-aware maintenance guard. Hold four live-registry audit tests for cutover while Python suites remain active.
- Land the plan-aware evidence-client pin before the retention sweep/cutover. Generate the real planner pin only from the published first release. Fail installation without a legitimate pin.
- Use existing fake-store L1 tests for rehearsal steps that cannot point the HTTPS-only CLI at an in-memory endpoint.
- Reverse-applying cutover is not an acceptable final rollback. R1-F4 provides the plan-compliant repair; no new ruling is necessary.
- Leave unrelated preexisting lifecycle-name documentation alone. No CI caller skill exists to republish; sniff's existing area helper documentation does not need a planner-specific rewrite.

### Deferred verification and rollout work

- The real-workspace comparison against Cargo's full resolve was not ported because it requires a full resolve; small-workspace Cargo comparisons remain. The gap is documented. No concrete graph regression was found in this review.
- The broken unchanged-consumer compilation fixture was not ported. Selection/seam assertions, build records, and existing consumer command tests remain; the port does not change the downstream compile command. No separate finding is raised solely for duplicating that verification.
- Historical three-commit documentation replay was not ported. Frozen real-push replay and focused narrowed-input tests preserve the relevant selection requirements; no uncovered required branch was identified from that omission.
- Consolidation of private representation helpers remains optional cleanup.
- Live main/PR/scope-only acceptance, release/pin generation, a production retention certificate, secret provisioning, and prerequisite history landing remain in the plan's deployment sequence. The recorded missing R2/Release App capabilities are not evidence of a code defect or a request for a review-cycle stop.
- TypeScript and unrelated package suites were not rerun in the bootstrap rehearsal; bootstrap CI owns those checks. Phase 6 reused the prior cross-OS checks after documentation, fake-store-test, script, and whitespace changes. Neither choice adds a review readiness condition.

## Implementation-record corrections

The implementation log was corrected in place, with a dated November 26 note, for three verified inaccuracies: the six restored Just-recipe cases, the completed `CLAUDE.md` update, and the distinction between 19 corpus cases and 24 reference-module tests. These are record corrections, not findings or human-review items. The specification body was left unchanged; only `review_iterations` was set to 1.
