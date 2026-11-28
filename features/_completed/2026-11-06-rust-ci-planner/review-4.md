---
$schema: feature-review.yaml
ready: false
findings:
  - 'R4-F1 (high): Two recorded Windows L1 tests still exceed the runtime budget'
  - 'R4-F2 (high): Cross-check sends execution-only options to the test lister'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-26T08:04:01-08:00'
spec: 2026-11-06-rust-ci-planner/spec.md
implemented: true
description: 'A **feature** review of `2026-11-06-rust-ci-planner/spec.md`'
feature: 2026-11-06-rust-ci-planner/review-4.md
previous: 2026-11-06-rust-ci-planner/review-3.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-rust-ci-planner/log.md
implemented_by: claude/opus
next: 2026-11-06-rust-ci-planner/review-5.md
---

# Review 4

The feature is not production ready. The Windows ownership repair is verified fixed, including every ledger instance. Two new findings remain: two tests exceeded the runtime budget in the repair's recorded package run, and the command used to measure them forwards execution options to a listing command that rejects them. Neither finding requires an author decision.

The specification, revised implementation plan, all three previous reviews, implementation record, repair ledger, relevant source, test registration, and deployment exports were reviewed. Earlier reviews contain no Human rulings section. The approved release targets, protected publication path, staged bootstrap/cutover, and dedicated rollback remain accepted. Live release, pin, bucket sweep, and rollout receipts remain deployment steps in the agreed sequence, not new readiness findings.

## Previous Finding Verification

Every finding from review 3 is included. Earlier findings are also listed to distinguish an original repair from a newly discovered sibling. Required instances include the repair ledger's additions, rather than only the first review's examples.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R3-F1 — Native elevated Windows processes reject their own private files | R3-F1.1–R3-F1.10: cache, activation, journal, provisioning, host-config fixture, capture/session, copied reports, directories/foreign owners, rendezvous sibling, forced-owner regressions | verified fixed | Inspected every child below. Independently ran 109 native Windows public-operation tests; all passed. Confirmed a fresh file in that PowerShell session defaults to `BUILTIN\\Administrators`; the two forced-owner regression tests also passed separately. | None. The runtime findings below do not reopen the ownership repair. |
| R1-F1 — Duplicate plan identities reach runnable output | R1-F1.1–R1-F1.10: cell/package/environment/area identities, build owners, rows, other identity lists and derived projections | verified fixed | Read shared validation and its selection/projection/application consumers. Current planner and evidence-client suites execute duplicate-identity and CLI refusal cases. Derived projections are rebuilt after application. | None. |
| R1-F2 — Dirty selections share committed-tree lookup keys | R1-F2.1–R1-F2.13, including the hook sibling completed by R2-F1 | verified fixed | Read CLI checkout/claim guards, hidden-entry helper, hook status and final drafting paths. Current planner suite exercises public checkout departure, preview/admission and CLI context/resolve refusals. | None. |
| R1-F3 — Local plan previews bypass verification binding | R1-F3.1–R1-F3.13: preview, transplant, hosted/hook callers, withheld credit, compatibility paths, supplied plans, seed, verification and projections | verified fixed | Read the local recipe's `--context --verification --scope` call, seed's binding, the strict decision reader, and the public verifier/application boundary. Planner binding/wiring and evidence-client decision tests pass. Failed binding leaves the pristine selection in the local recipe. | None. |
| R1-F4 — The rollback restores retired scope-note selection | R1-F4.1–R1-F4.18: transport, adoption/publication, qualification, helper/caller retirement, package isolation, docs, exports and rehearsal inventory | verified fixed | Independently reconstructed all four patch routes in a temporary index. Every tree matches `trees.env`; both rollback routes agree. Resulting rollback workflow excludes the scope ref from fetching and has no `scope-verify`; rollback hook has no scope publisher. Inspected dedicated rollback hunks and historical-receipt rehearsal assertions. | None. Full deployment rehearsal was not rerun. |
| R1-F5 — Three L1 tests still compile the planner inside their deadlines | R1-F5.1–R1-F5.12: three consumers, warm control, setup, launcher, subprocess/compilation fixtures, hook fixture, toolkit and suite setup | verified fixed | Setup filter still names all three consumers; each refuses an unset prebuilt planner. Compilation belongs to the setup recipe, outside their test bodies. Planner's prebuilt smoke and the final 1,169-test repo-deps run pass; all measured tests are below five seconds. | Original instances are fixed. R4-F1 reports different expensive test bodies; it does not claim the compilation repair regressed. |
| R2-F1 — Hidden local policy edits still enter the hook committed selection | R2-F1.1–R2-F1.11: initial/final hook decisions, validation handoff, CLI/hosted/preview boundaries, capture, Python callers, docs and deployment exports | verified fixed | Hook `Repository::is_dirty` combines ordinary status with the planner's shared hidden-entry guard; initial tree choice and final drafting use it. Evidence capture independently accounts for hidden tracked entries. Public checkout/capture regressions pass. The final repo-deps suite passes the real-binary hidden-input and orchestration cases, and regenerated exports replay exactly. | None. |

### R3-F1 instance verification

The Windows run used native PowerShell on `BUILD_WIN`, in its standing `B:\coding\bolt--main\rusty-biscuit` clone at repair snapshot `16ebc6835af0c18c022cbfe2f79b28b70b98db53`, with no tracked edits. This is targeted behavioral verification, not a new CI receipt. The local source and remote source both contain the two-step DACL/owner change.

| Child ID | Required site and result | Verification evidence |
| --- | --- | --- |
| R3-F1.1 | Authority cache survives an offline read | Public cache round-trip is among the 109 passing Windows tests. Cache save restricts its temporary file before the unchanged private-file check and persistence. |
| R3-F1.2 | Activation retains cached R2 authority and stays legacy without a pin | Existing cached-R2 activation test passes in the same native run. Authority and activation behavior remain distinct. |
| R3-F1.3 | New journal accepts entries and reopens | Public journal test passes; independent forced-owner regression passes in 0.057 s and checks two appended entries and reopening. |
| R3-F1.4 | Provisioning probe, secret files and host config meet the protection contract | Public provisioning fixture passes. Probe and creation share `private::create`, which restricts before writing and checks afterward; host-config loading retains ownership validation. |
| R3-F1.5 | ACL fixture establishes its intended owner and still rejects foreign owners | Native host-config fixture passes. It explicitly assigns the current user, tests Administrators ownership when permitted, restores the owner, then tests forbidden Everyone/Users grants. |
| R3-F1.6 | Initial capture plan/session and reopen remain functional | Capture group passes. Its private writes use the repaired helper; reopening and session binding remain unchanged. |
| R3-F1.7 | Copied report/proof members still qualify correctly | Capture's unavailable-listing/report-copy test passes with the rest of the capture group; copied bytes and proof validation remain unchanged. |
| R3-F1.8 | Directories work; existing foreign-owned files remain refused | Shared directory helper reaches the repaired restriction. `protected::verify` still compares owner with the current user. Cache and journal regressions replace/create a foreign-owned file and expect refusal. |
| R3-F1.9 | Other creation helpers with the same access-list/owner coupling | Read rendezvous-daemon's `current_user_descriptor` and `create_private`: owner is already specified in `O:{sid}D:P...` and applied through `CreateDirectoryW` at creation. It never had this defect. No rendezvous test rerun was needed for this unchanged invariant. |
| R3-F1.10 | Regression forces the default-owner mismatch independently of shell | Test helper uses `SetTokenInformation(TokenOwner)` in the isolated nextest process. Both registered Windows regressions pass independently: cache 0.041 s, journal 0.057 s. A separate ordinary file creation in the same native shell reports Administrators ownership. |

The 109-test run finished in 3.801 s. Tests are compiled by the declared `l1` target and module list; the helper is Windows-gated alongside its imports. Neither new test carries a tier marker. The protection change sets the current user as owner after installing the existing protected access list; it does not broaden the validator to accept Administrators-owned existing files.

## Unblocked Findings

### R4-F1 (high): Two recorded Windows L1 tests still exceed the runtime budget

**Authority — required test rigor:** this review requires a finding for “any slow test ... in the implementer's recorded runs or your own.” It explicitly says that a test fast alone but over budget in its package run has a shared-resource defect. The loaded-host exception requires evidence of other load and an isolated measurement; a later clean package run alone does not clear an earlier failure.

**Defect class:** substantial fixture reads or repeated real subprocess operations remain inside a single L1 test, allowing ordinary package concurrency to push the test over its deadline.

The repair's actual Windows archive run in `/tmp/r3-xc-win.log` records **5.806 s** for evidence-client's [qualification-corpus integrity test](../../evidence-client/lib/tests/l1/fixture_corpora.rs) and **5.368 s** for its [saved-submission recovery test](../../evidence-client/lib/tests/l1/inbox.rs). The former traverses the corpus and decodes its 1,365 case files plus referenced graph/snapshot metadata in one test. The latter performs several real Git-backed submission/recovery operations in one test. These are ordinary existing fixtures, not manufactured stressful inputs.

The repair's isolated measurements are 0.757 s and 2.251 s, respectively. Its second package run is also faster, at 2.945 s and 3.812 s. Those results demonstrate sensitivity to concurrent work; they do not identify independent host load during the first run. The record itself attributes the difference to contention within the package. No contemporaneous external-load measurement or identified competing heavy job is recorded to establish the loaded-host exception. The current macOS results are faster as well, but cannot establish the Windows runtime margin.

The sweep parsed all 1,180 measured tests in each recorded Windows package run, then inspected the sibling corpus guard and every test sharing `Saved::new` or the nearby real saved-submission round trip. Exactly these two tests exceed five seconds in the first run; none exceeds ten seconds. The current macOS evidence-client run has 1,274 measured passes, maximum 3.107 s.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F1.1 | `fixture_corpora::qualification_cases_and_their_stores_are_complete` | Full existing corpus in the normal Windows package run | 5.806 s; alone 0.757 s; later package 2.945 s | Complete integrity coverage within the L1 budget |
| R4-F1.2 | `inbox::a_saved_ref_closed_after_creation_recovers_only_through_its_durable_disposition` | Existing closed-ref, pending, ingested and refused recovery fixture | 5.368 s; alone 2.251 s; later package 3.812 s | Preserve all recovery assertions within the L1 budget |
| R4-F1.3 | `fixture_corpora::parity_manifest_names_exactly_the_files_on_disk` | Sibling manifest/disk inventory guard | Clean: 0.077 s in both package runs | Preserve |
| R4-F1.4 | `inbox::a_saved_submission_rejected_before_creating_its_ref_retries_once_the_remote_accepts` | Shared `Saved` setup; refusal/retry/idempotence | Clean: 4.646 s, then 3.242 s | Preserve; include when checking shared setup changes |
| R4-F1.5 | `inbox::a_saved_push_with_no_remote_status_stays_refused_until_its_lifetime_is_known` | Shared `Saved` setup; unknown lifetime | Clean: 1.926 s, then 1.181 s | Preserve |
| R4-F1.6 | `inbox::inbox_pending_replay_uses_exact_staged_bytes_and_refuses_replaced_members` | Other real saved-submission round trip | Clean: 3.007 s, then 2.426 s | Preserve |
| R4-F1.7 | Remaining tests in the recorded evidence-client Windows package runs | Complete timing inventory, including new owner regressions | Clean: no other test at or above five seconds | Preserve complete suite and deadline |

**Smallest repair:** bound the corpus-reference work into independently scheduled groups, retaining a guard that every manifest case belongs to exactly one group, or remove redundant work enough to leave runtime margin. For recovery, separate independent disposition scenarios or replace repeated transport work with the existing in-process seam while retaining a real Git round-trip control. Do not drop cases, raise deadlines, rename tests into another tier, or reduce package concurrency as the fix. Re-measure the changed tests alone and in the normal Windows package run. If contemporaneous evidence of independent host load already exists, record it with the isolated timings to apply the existing exception instead of inventing a new exemption.

### R4-F2 (high): Cross-check sends execution-only options to the test lister

**Authority — defect:** the shipped `cross-check` command accepts forwarded nextest execution options, but a realistic `-j 1` invocation passes that option to `cargo nextest list`, which rejects it. The repair's own `/tmp/r3-xc-win-slow.log` records `cross-check-manifest-exit: 1` and an unexpected `-j` error before the two timing tests run. A developer serializing a diagnostic run therefore loses its expected-test manifest and completion verification. The test timings remain valid; this is a separate failure in the command's listing step.

**Defect class:** one argument array is reused for two subcommands whose supported options differ.

In repo-deps' [cross-check script](../../scripts/cross-check.sh), every captured native/archive route sends the same execution arguments to `just _expected_manifest` and `just _test`. The shared [manifest recipe](../../just/devops.just) forwards those arguments directly to `nextest list`; archive mode drops build flags but does not remove execution-only flags. `-j 1` and `--status-level fail` both fail through that public recipe. This is not a provisioning failure, despite its generic diagnostic.

Independent reproductions used the real `_expected_manifest` recipe with `BISCUIT_CI_ENVIRONMENT=macos-latest`, an explicit workspace root and a temporary report directory. The unchanged control produced a manifest naming 735 expected ci-planner tests. Adding only `-j 1` failed in 0.361 s; adding only `--status-level fail` failed in 0.314 s. Both returned exit 1, naming the rejected option, without executing tests. The existing `CrossCheckHarness.ship` fixture then invoked the shipped cross-check CLI with `--mode <mode> -j 1` for each route below; each generated listing command still contains `-j 1`. SSH and SCP were stubbed, so these additional checks contacted no remote host.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R4-F2.1 | Shared `_expected_manifest`, native listing | Valid control, then `-j 1` and `--status-level fail` individually | Control succeeds; both options produce unexpected-argument errors | Preserve selection arguments; omit execution-only options from listing |
| R4-F2.2 | Shared `_expected_manifest`, archive listing | Recorded real Windows archive run with `-j 1`; archive/build filtering inspected | Listing fails; tests still run; manifest exit 1 | Same listing as the control, with the execution option retained for the run |
| R4-F2.3 | Linux native / archive route generation | Same shipped-CLI fixture plus `-j 1` in each mode | Both forward it to listing | Apply the shared correction |
| R4-F2.4 | macOS native / archive route generation | Same reproduction | Both forward it to listing | Apply the shared correction |
| R4-F2.5 | Windows native / archive route generation | Same reproduction; archive also has the real failing run | Both forward it to listing | Apply the shared correction |
| R4-F2.6 | WSL2 native / archive route generation | Same reproduction | Both forward it to listing | Apply the shared correction |
| R4-F2.7 | Implicit build-flag fallback on all four OS routes | Shipped CLI with `--features extra -j 1`, no explicit mode | Clean: direct `nextest run` retains `-j`; no manifest listing is invoked | Preserve this separate smoke path |
| R4-F2.8 | Completion/publication decision after listing failure | Repair's actual archive log and existing failed-manifest tests | Clean safety boundary: missing manifest prevents qualification; failed listing does not become passing proof | Preserve refusal; repair argument handling rather than suppressing manifest failure |

**Recommended repair:** separate listing arguments from execution arguments at the shared recipe boundary. Retain test-selection, feature and archive/remapping inputs; remove execution-only options and their operands only from listing. Cover the common thread-count and output-control forms with public recipe tests, plus one native and one archive wiring case. This needs a bounded argument projection for the supported CLI, not another scheduler or a broad shell parser. Keep failed-manifest refusal and the distinction between smoke measurements and qualifying evidence.

## Blocked Findings

None. Both findings have repairs within the existing scope and decisions.

## Recurrence

R4-F1 is a sibling missed by the earlier runtime sweep of the L1 runtime-budget class reported in **review-1.md, R1-F5 — Three L1 tests still compile the planner inside their deadlines**. The original compilation instances are repaired. These siblings spend their time on fixture reads and repeated Git operations, rather than planner compilation; they are not a regression caused by the prebuilt setup script. The runtime sweep should include every measured test in the related package's recorded runs and the shared fixture consumers, not only the original three identities. The complete current list and clean controls are above. No stronger runtime rule is being invented: this review explicitly makes recorded over-budget L1 tests findings.

R4-F2 is a different class from earlier context, verification-binding, rollback and ownership findings. It was exposed by the repair's ordinary serial timing invocation; it is not a newly constructed malformed configuration case.

## Verification and acceptance coverage

Planning, filesystem/Git state, serialized documents, subprocess adapters, fake-store publication and private-file protection require Level 1 verification. The spec makes no terminal-input, keybinding or rendered-layout promise requiring Level 2 or Level 3. Cross-OS proof remains part of CI/release; the targeted Windows run verifies a concrete previous failure rather than adding a general cross-OS evidence gate.

| User-facing requirement | Strongest relevant verification inspected or executed | Assessment |
| --- | --- | --- |
| Scheduling, source/test ownership, direct dependents, archive-only producers, nested areas, deletion/rename, prompts and release/post-merge policy | Public planner decision tests and frozen reference corpus in the current L1 run | Pass |
| Validation before runnable output; duplicate identities and output limits | Shared validator, planner public selection/application, CLI project/apply refusal cases | Pass |
| Complete committed context; changed event/base/policy/approval state; ordinary tool-free reuse | Public context/admission/checkout tests and toolchain-disabled prebuilt CLI smoke | Pass |
| Fresh per-cell decisions, exact binding, no reselection during overlay, safe fallback | Public verifier/application tests, CLI binding cases; local/seed caller inspection | Pass |
| Trusted selection-only submissions, forged/untrusted producers, retries, interruption and lasting conflicts | Public evidence-client publication/transport/inbox tests with local fakes | Pass |
| Retention citations, new references during sweep, partial deletion/retry and pruned misses | Public retention-plan tests and admission controls | Pass |
| Coordinated bootstrap/cutover and rollback preserving retired transport boundary | Four independent export replays; resulting source and rehearsal assertions inspected | Pass for reviewed implementation; live rollout remains staged |
| Native Windows creation and subsequent protected reads | 109 targeted native public-operation tests; two isolated forced-owner regressions | Pass; R3-F1 closed |
| Forwarded cross-check options and runtime gate | Real manifest-recipe control/mutations, all route generators, recorded Windows package timings | Fail: R4-F1 and R4-F2 |
| Test registration and tiers | Declared targets/modules; both tier-coverage audits | No stranded tests |

Current executed checks: repo-deps L1 **1,169 passed, one skipped, none at or above five seconds** (24.514 s test execution; 7m 44s including build/setup); planner L1 **759 passed, zero skipped, none at or above five seconds**; evidence-client L1 **1,274 passed, two skipped**, every measured test below five seconds (maximum 3.107 s). Evidence-client's automatic slow-log recording warned that its JUnit report was unavailable, so the latter timing statement comes from parsing all 1,274 nextest PASS durations in the captured output, not from a successfully recorded receipt. Native Windows targeted tests: **109 passed**, then the two forced-owner regressions passed separately. Both tier audits found no stranded tests. Deployment patch replay matched bootstrap `147b64ed961e3c733be058220a281fa6add8eb7e`, cutover `9028ea7a9c06743ae96719bdddf44c2ea7d535ff`, and rollback `5280b67b950a9680aa61894b315b5a60434c9003` by both routes.

## Input robustness matrix

Default: invalid local configuration or transported documents produce a located error before runnable output or publication. Invalid remote candidates cause a named miss and fresh validated selection. The specification's existing compatibility defaults remain exceptions. No new serialized loader was added by the ownership repair or these review probes.

| Shared loader/validator | Public-result coverage inspected and exercised | Exceptions preserved |
| --- | --- | --- |
| Strict JSON loader | Root/nested duplicates, trailing/invalid content, non-object documents, unsupported versions, read ceilings; public plan/transport/adapter cases | Lookup snapshots have a larger bounded transport limit |
| Context, claims, envelopes, conflicts, snapshots and decisions | Absent/null/wrong scalar type, mixed/all-invalid collection members, empty values, identifiers, cell uniqueness and cross-field binding | Explicit nullable proof/data slots remain distinct from required members |
| Environment and package metadata validators | Control and malformed-field cases, events, governance, native/build contracts, features, paths and collection elements | Absent/null/empty environment events mean all events; documented legacy package-policy forms retain defaults |
| TOML baseline, manifest, toolchain and release loaders | Duplicate/redefined keys, invalid/trailing syntax, supported comments/dates, public policy/release results | Missing or zero-byte baseline means empty skip policy |
| Resolved plans and carried application | Version/shape, duplicate identities, package/environment/build/row consistency and refused CLI output | Versioned optional projections and compatibility application keep their existing contract; production reuse uses bound decisions |

The source scan included `serde(default)`, `Option`, `filter_map`/string conversions, `unwrap_or_default`, and `.ok()` in policy/context/adapter readers. Inspected permissive projections follow validation or implement the explicit compatibility defaults above. No additional realistic configuration-shape defect was established. R4-F2 concerns command arguments, not a file/configuration loader, so inventing a serialized-field matrix for it would add no coverage.

## Implementation-record corrections

The review updates the review-3 completion record in `log.md` to distinguish the verified ownership repair from the uncleared runtime gate. A dated note gives the actual package/isolated timings and the failed manifest step. The test measurements are retained; the serial cross-check invocation is not described as successful completion verification. No spec body, production source, test, deployment artifact, commit, push or publication was changed by this review.
