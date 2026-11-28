---
$schema: feature-review.yaml
ready: false
findings:
  - 'R3-F1 (high): Native elevated Windows processes reject their own private files'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-26T07:12:21-08:00'
spec: 2026-11-06-rust-ci-planner/spec.md
implemented: true
description: 'A **feature** review of `2026-11-06-rust-ci-planner/spec.md`'
feature: 2026-11-06-rust-ci-planner/review-3.md
previous: 2026-11-06-rust-ci-planner/review-2.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/log.md
implemented_by: claude/opus
next: 2026-11-06-rust-ci-planner/review-4.md
---

# Review 3

The feature is not production ready. The previous findings are verified fixed, including the hook's hidden-file defect. A separate defect in evidence-client's existing Windows file protection prevents native elevated processes from using files they just created. This is a new finding, not an incomplete repair of the committed-input boundary.

No finding requires an author decision. The release targets, protected publication path, staged deployment, and dedicated rollback remain as decided. Neither earlier review contains pending Human rulings. The first release, its real pin, and live production rollout remain in the accepted deployment sequence; their absence is not a new code finding.

## Previous Finding Verification

Required instances include the repair ledger's additional sibling rows and its clean controls. The earlier findings already closed by review 2 are included to make the complete disposition explicit.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Duplicate plan identities reach runnable output | R1-F1.1–R1-F1.10: cells, packages, environments, areas, build owners, rows, other environment lists, package-name lists, existing unique collections, repeatable descriptors and derived lists | verified fixed | Read the shared plan validator and selection/application boundaries. Planner and evidence-client suites exercised duplicate identity refusals, public selection validation, and CLI apply/project refusal. Build/row guards remain; derived outcome lists are rebuilt. | None. |
| R1-F2 — Dirty selections share committed-tree lookup keys | R1-F2.1–R1-F2.13, including the hook portion carried into R2-F1 | verified fixed | CLI context/resolve and claim tests passed in the planner suite. Read the shared index guard and all hook cleanliness decisions; executed the real-binary ordinary-edit, assume-unchanged, skip-worktree and clean controls. R2-F1 below closes the previously partial hook repair. | None. This parent is now fully repaired; R3-F1 is a different file-ownership defect. |
| R1-F3 — Local plan previews bypass verification binding | R1-F3.1–R1-F3.13: preview, transplant, hosted scope, hook, withheld credit, notes, supplied plans, seed, verifier output, projections, blockers, bootstrap and release/cross-check | verified fixed | Read bound decision deserialization and application, the local recipe, and seed binding. Planner binding tests and 24 focused Python adapter/launcher cases passed, including transplanted decisions, verifier refusal, and preservation of the pristine selection on failure. Select-only and notes-authority paths do not introduce unbound production acceptance. | None. |
| R1-F4 — The rollback restores retired scope-note selection | R1-F4.1–R1-F4.18: transport, adoption, publication, qualification, forward exclusion, helpers, callers, package isolation, docs, patch freshness and inventory | verified fixed | Independently replayed all four exported patch routes in a temporary Git index. Inspected the resulting rollback workflow and hook: Python calculation returns, scope-note adoption/publication does not, the negative fetch refspec remains, and the evidence client remains the qualification boundary. Read the unchanged dedicated rollback hunks and historical-receipt rehearsal assertions. | None. The full deployment rehearsal was not rerun; patch reconstruction and source inspection were performed independently. |
| R1-F5 — Three L1 tests still compile the planner inside their deadlines | R1-F5.1–R1-F5.12: three consumers, warm control, setup, launcher, subprocess and compilation-fixture sweep, hook fixture, toolkit, Rust/Python suites | verified fixed | Read the Nextest setup filter and mandatory prebuilt checks. Canonical repo-deps run passed; the three consumers took 0.228 s, 0.215 s, and 0.136 s. Planner smoke and focused launcher cases passed. Compilation remains outside their test bodies; metadata and explicit compilation fixtures retain their separate purposes. | None. |
| R2-F1 — Hidden local policy edits still enter the hook committed selection | R2-F1.1–R2-F1.11, including evidence capture, Python callers, docs and regenerated deployment patches | verified fixed | Every instance is checked below. Both hidden-file real-binary hook tests pass and plan the committed temporary tree; public capture tests refuse hidden edits as tracked differences. All four patch routes reproduce the advertised trees. | None. |

### R2-F1 instance verification

| Child ID | Site and required result | Verification evidence |
| --- | --- | --- |
| R2-F1.1 | Hook initial status and tree selection must materialize committed inputs for either hidden flag | The shared repository predicate test passed in 0.206 s. Real-binary assume-unchanged and skip-worktree cases passed in 0.600 s and 0.606 s; ordinary-edit control passed in 0.594 s. Assertions check temporary-tree planning, no false execution-ban refusal, and cleanup. |
| R2-F1.2 | Context construction and execution-ban scope must describe the committed policy | The same real-binary cases edit the environment table to add a prohibited environment. Neither run imports that local policy into the committed selection. The context is built from the selected temporary root. |
| R2-F1.3 | Final claim drafting must withhold after a checkout departure | Read the final drafting path: checkout-based planning calls the hook departure function, which checks HEAD and the repaired shared status predicate. The edit-during-planning orchestration test passed in 0.024 s. Temporary-tree planning does not depend on subsequent edits to the developer checkout. |
| R2-F1.4 | Reviewed-plan handoff and validation eligibility must not certify the mutable checkout | Both the gate handoff and final withholding decision use the same predicate. Initial dirtiness withholds proof; a later departure discards the reviewed-plan handoff or withholds final publication. The dirty-checkout and changed-checkout orchestration tests passed. |
| R2-F1.5 | Planner CLI context/resolve and claim recheck must retain their stronger guard | The planner's existing hidden-index public API tests and CLI departure tests passed. The extracted helper still shares the original index implementation with the complete checkout guard. Absent sparse paths remain allowed. |
| R2-F1.6 | Hosted resolve must not publish a hidden-input preview | Clean by the same CLI invariant: hidden present inputs make the request unpublishable before candidate reuse or claim output. Hosted callers use this adapter. |
| R2-F1.7 | Local preview, seed, release and select-only adapters must not publish reusable selections through this boundary | Read their call paths; they do not create a shared selection claim. Preview and seed decision application remain bound and have their focused passing tests. |
| R2-F1.8 | Evidence capture must count hidden tracked inputs as differences | Read the native Git inspector's NUL-delimited flag handling and its consumers. The public capture test passed in the evidence-client suite: clean checkout, assume-unchanged edit, present skip-worktree edit, and absent sparse-path control. Existing snapshot/capture cases also passed. |
| R2-F1.9 | Python status checks must not bypass repaired publication or capture | Seed's status precheck is advisory; proof goes through cross-check and the repaired capture inspector. Release/distribution checks run in hosted fresh checkouts and do not create a host selection claim; consolidation does not publish one. No independent host proof boundary remains here. |
| R2-F1.10 | Documentation must describe the repaired behavior | Read the hook tree-choice documentation, planner hidden-file guard documentation, and evidence-client's tracked-check definition. They match the conservative hidden-entry policy and absent sparse-path exception. |
| R2-F1.11 | Deployment patches must include this repair without restoring retired transport | Temporary-index replay produced bootstrap `b7a8a8fd7607286cb313d6f0fbe8fa475eacb662`, cutover `dd45ec126bc1fdd3317c38a626495884daa3f5cb`, and rollback `84bd2b9258ead0ebbf429b30e18bc72631e3176a`. Both rollback routes agree. Inspected resulting workflow/hook and patch inventories. |

## Unblocked Findings

### R3-F1 (high): Native elevated Windows processes reject their own private files

**Authority — defect:** evidence-client creates files for its authority cache, operations journal, and provisioned credentials, then rejects those same files when run as a native elevated Windows process. A fresh journal opened through its public API fails before the first entry; the public provisioning fixture fails its empty private-file probe before any credential creation; authority cache persistence silently fails and the next disconnected read returns `paused` instead of the saved reading. These are existing public operations reached with their ordinary fixtures on the configured Windows build host, not adversarial file contents. The defect predates this review's hook repair and is reported independently as required for defects found outside the feature's changed code.

**Defect class:** a file-creation helper establishes an access list but leaves the default Windows owner unchanged, while its subsequent validator requires ownership by the process user.

In evidence-client, [`restrict_to_owner`](../../evidence-client/lib/src/config.rs#L322) delegates to the Windows [access-list setter](../../evidence-client/lib/src/config.rs#L626), which supplies only DACL security information. A DACL lists who may access a file; it does not set who owns it. In an elevated native session, a new file can be owned by the Administrators group (`S-1-5-32-544`). The [private-file validator](../../evidence-client/lib/src/config.rs#L506) requires the actual user SID. It therefore rejects the new file even though the writer has just installed the intended access list.

The [authority-cache writer](../../evidence-client/lib/src/migration/authority.rs#L139) checks its temporary file before persisting it. Its caller treats save failure as advisory, so the live authority read succeeds but no offline cache is saved. The [journal opener](../../evidence-client/lib/src/operator/journal.rs#L56) and [private secret-file operations](../../evidence-client/lib/src/operator/private.rs#L39) return the ownership error directly. These failures prevent useful native Windows operations; they do not demonstrate credential disclosure or unsafe reuse.

**Reproduction:** use the repair's unchanged Windows source snapshot, commit `91bc4b75f62d4c40bc803d21f6c287ab7ac45d42`, on `$BUILD_WIN`. From native PowerShell, run:

```powershell
cargo nextest run -p evidence-client --test l1 -E 'test(=activation::a_cached_r2_reading_reads_no_pin_and_stays_legacy)'
cargo nextest run -p evidence-client --test l1 -E 'test(=operator::journal_lines_carry_ids_and_no_secret_in_an_owner_only_file)'
```

The activation case failed both during a package run and alone (0.020 s alone), returning `AuthorityReading { authority: Paused, ... source: Unreadable("offline") }`. The journal case failed in 0.023 s, naming Administrators as the file owner and the current user SID as the expected owner. The source snapshot's tracked checkout was clean. The earlier archived Windows runs passed these identities; that does not rule out this independently reproduced native invocation. The canonical Just invocation is recorded separately below.

The sweep covers every creation helper that uses this protection and follows the resulting file into its readers and decisions. It also includes callers that remain functional because they do not apply the user-ownership check.

| Child ID | Site | Shape tested or invariant checked | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R3-F1.1 | Authority cache save/load through public authority resolution | Existing `cutover::cache_round_trips_and_updates_only_after_valid_live_reads`, fresh temporary home, native elevated process | Fails: the first offline reading is `paused` instead of cached `notes`; save did not establish an acceptable file | A successfully cached live reading is available on disconnection |
| R3-F1.2 | Activation's authority fallback decision | Existing `activation::a_cached_r2_reading_reads_no_pin_and_stays_legacy`, same native context | Fails alone and in package: unavailable/paused rather than local-cache/R2 with legacy activation | Cached authority is preserved; unavailable pin still prevents active writes |
| R3-F1.3 | Operations journal creation and subsequent ownership validation | Existing public journal round-trip fixture | Fails in 0.023 s: newly created journal is owned by Administrators | New journal satisfies the existing current-user ownership rule and accepts entries |
| R3-F1.4 | Secret-directory probe and secret/host-config creation | Existing `operator::created_secrets_land_only_in_owner_restricted_files_with_the_derived_s3_secret`; read the shared create/probe path and subsequent host-config load | Fails in 0.034 s at the empty probe with the same owner mismatch; real secret creation is consequently not reached. The same create/check implementation is used for secret files | Probe and newly created credentials satisfy the same protection rule before provisioning proceeds |
| R3-F1.5 | Windows host-config test fixture and reader | Existing `pending::a_host_file_whose_acl_reaches_beyond_the_owner_is_refused`; grants changed without setting owner | Fixture's intended positive control fails in 0.049 s because the file is owned by Administrators | Fixture explicitly establishes current-user ownership; reader continues refusing files owned by another principal |
| R3-F1.6 | Capture's initial plan/session files and session reopen | Existing public capture-begin/private-session round-trip | Clean for the functional refusal class: passes in 0.035 s; reopen reads and validates bytes rather than invoking private-config ownership validation | Preserve successful capture and restricted access |
| R3-F1.7 | Capture's copied report/proof members and qualification | Existing `capture::an_unavailable_listing_leaves_a_captured_pass_unproved_through_record_and_qualification`; inspected member creation/read path | Clean for the functional refusal class: passes in 0.268 s; copied bytes are read and checked without the current-user ownership gate | Preserve report copying and proof decisions |
| R3-F1.8 | Shared directory restriction and existing private-file readers | Code invariant: directory helper sets access but does not validate directory ownership; existing-file validator deliberately requires current-user ownership | Directory creation itself need not fail. Existing foreign-owned files are correctly refused; accepting Administrators ownership globally would weaken the stated contract | Repair newly created files at their creation boundary; retain existing-file refusal |

**Recommended repair:** make the Windows creation boundary establish the current user as owner as well as installing the existing restricted access list. Apply that to the new private files identified above, and make the Windows ACL fixture explicitly establish its intended owner. Preserve refusal of foreign-owned existing files; do not broadly accept Administrators-owned files. Add a bounded Windows regression for creation followed by validation in a context whose default owner differs from its user, and rerun the public cache, journal, provisioning, and capture controls. This needs no new wire format, broad permission framework, or author decision.

## Blocked Findings

None.

## Recurrence

No finding repeats an earlier defect class. R3-F1 concerns Windows ownership during private-file creation. R1-F2 and R2-F1 concern proving that planning inputs equal a committed Git tree; those are verified fixed. R1-F5's three planner consumer deadlines also remain fixed.

## Verification and acceptance coverage

These requirements need Level 1 verification: deterministic planning, Git and filesystem state, JSON/configuration, subprocess adapters, and fake-store publication. The spec promises no terminal input, glyph layout, or keyboard interaction requiring Level 2 or Level 3. Cross-OS proof is not added as a general readiness prerequisite; R3-F1 is a concrete reproduced failure, not missing portability evidence.

| Spec requirement | Verification inspected or executed | Result |
| --- | --- | --- |
| Scheduling, ownership, direct dependents, archive-only producers, nested areas, rename/deletion, narrowed readers and prompt exclusions | Planner decision tests and frozen reference replay in the canonical L1 run | Pass |
| Release eligibility and preserved release output; post-merge anchors, missing proof, policy changes and reopened work | Selection/release/anchor tests; admission refuses post-merge reuse and recalculates | Pass |
| Validation before runnable output, duplicate identities and output limits | Shared plan validation, planner public selection and projection tests, CLI wiring | Pass |
| Complete context, policy identity/expiry, ordinary tool-free hits and safe misses | Context/admission tests, real-Git checkout tests, toolchain-disabled prebuilt smoke | Pass |
| Fresh per-cell verification, exact request binding and failure fallback | Bound decision and application tests; focused Python preview and verifier tests | Pass |
| Trusted publication, selection-only submissions, retry/interruption/conflict behavior | Evidence-client publication, inbox, lookup and transport tests with local fakes | Pass |
| Retention citations, late references and partial-deletion retry | Evidence-client plan-retention tests and implementation inspection | Pass |
| Coordinated cutover, dedicated rollback, caller retirement and reproducible export | Four independent temporary-index patch replays; exported workflow/hook inspection; caller search | Pass; live rollout remains staged |
| Native Windows private state used by authority and operator commands | Existing public API tests run directly from native PowerShell | Fails: R3-F1 |
| Test placement and runnable tiers | Declared test targets/module lists and both tier-coverage audits | No stranded tests |

| Check | Result |
| --- | --- |
| `just test` in `ci-planner/` | 759 passed, zero skipped; none at or above 5 s |
| `just test repo-deps` | 1,169 passed, one skipped; none at or above 5 s |
| `just test` in `evidence-client/` | 1,274 passed, two skipped; none at or above 5 s |
| Focused Python preview, verifier and launcher cases, using the suite runner's timed result | 24 passed in 11.826 s total; no individual case at or above 5 s |
| `just check-tier-coverage ci-planner` and `evidence-client` | No stranded tests |
| Native Windows isolated/concurrent timing checks | 34 cases passed sequentially; all previously slow append identities below 5 s. Differential case: 1.608 s sequentially, 5.015 s with concurrent test activity, then 1.578 s alone |
| Native Windows authority/private-file sweep | Cache, activation, journal, provisioning probe and host-config fixture fail; capture controls pass; details in R3-F1 |
| Windows canonical `just _test evidence-client` | 1,178 passed, two skipped; none at or above 5 s; test execution 33.380 s. This wrapper run passes the cache/journal controls that fail when started directly from native PowerShell |
| Export replay | Every tree matches `trees.env`; both rollback routes agree |

The native Windows source snapshot is the repair's tested snapshot, not a newly claimed CI receipt. The direct native package run stopped at the activation failure; it is not described as a passing full suite. The canonical wrapper run completed separately. Previously flagged timing identities now have sequential measurements and a complete canonical package run below the limit; no slow-test finding remains. This does not establish a general timing improvement or explain away the native ownership failures. No production service or credentials were used by the targeted fixtures. No formatter, source-code fix, commit, push, deployment, or terminal/browser window was used.

## Input robustness matrix

Default for the new transport/configuration validators: an invalid shape gives a located error before a candidate, dispatch, or publication is accepted. Existing compatibility defaults are retained where the port explicitly defines them. The tests exercise shared validators through their public results; CLI wiring cases establish that the command invokes them.

| Loader or validator | Coverage inspected and exercised in the passing local suites | Defined exceptions |
| --- | --- | --- |
| Strict JSON document loader | Duplicate keys at root/nested depth, malformed/trailing content, non-object documents, unsupported versions, bounded reads | Lookup adapter snapshots have their own larger bounded transport ceiling |
| Context, claim, envelope, conflict, compatibility and candidate snapshot | Required/nullable fields, absence/null/type distinctions, invalid collection elements, empty values and nested consistency | Explicit nullable proofs and missing candidate bytes remain states rather than permissive defaults |
| Serialized verification decisions | Field/type errors, cell identity, completeness/order, head/tree/repository/scope/policy and selection binding | Aggregate accepted lists do not authorize the bound production path |
| Environment policy and package metadata | Public policy controls, invalid/null fields, mixed/all-invalid lists, empty collections, events, governance, producer contracts, features and input paths | Absent/null/empty environment events intentionally default to all events; absent package policy and explicitly documented legacy forms keep their defaults |
| TOML baseline, release/toolchain policy and manifests | Syntax/trailing-content refusal, duplicate/redefined keys, dates, eligibility and governance | Missing or zero-byte skip baseline explicitly means empty skip policy |
| Resolved plan and compatibility inputs | Shape/version validation, duplicate identity sweep, environment/build/row consistency and command refusal | Historical/compatibility operations retain supported shapes; production reuse uses bound decisions |

The reader scan included `serde(default)`, `Option`, `filter_map`, `unwrap_or_default`, and `.ok()` in context, adapter, policy and decision readers. Inspected uses either follow validation or implement documented compatibility/default behavior. No additional realistic malformed-input defect was established. R3-F1 occurs after valid data is created on disk; it is not a serialized-field shape defect.

## Implementation-record corrections

The repair's Windows timing record described ten slow append tests; its third run actually contains nine. The record is corrected in place with a dated note. Nextest assertion success is distinguished from clearance of the runtime budget; a repeated fast package result is not substituted for an isolated measurement. The review's measured timings and the native ownership failures are recorded separately from the earlier archived runs.

The Windows skill now records the newly verified elevated default-owner behavior. The spec body is unchanged; its review counter is advanced. The previous review receives only its requested `next` link; its implementation claims remain intact.
