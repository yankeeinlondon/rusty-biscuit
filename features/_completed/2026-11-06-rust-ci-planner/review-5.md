---
$schema: feature-review.yaml
ready: true
findings: []
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-26T12:35:18-08:00'
spec: 2026-11-06-rust-ci-planner/spec.md
implemented: false
description: 'A **feature** review of `2026-11-06-rust-ci-planner/spec.md`'
feature: 2026-11-06-rust-ci-planner/review-5.md
previous: 2026-11-06-rust-ci-planner/review-4.md
---

# Review 5

The feature is production ready for the implementation review. Both findings from review 4 are verified fixed, including the additional instances in the repair ledger. No new findings remain. Earlier repairs remain intact; no partial repair is being described as complete.

This review read the specification, earlier reviews, implementation record and repair ledger, then checked the planner, affected evidence-client code, caller boundaries, tests, and deployment exports. Earlier reviews contain no Human rulings section. The existing decisions about release targets, protected publication, staged bootstrap and cutover, and coordinated rollback remain accepted. Publishing the release, installing its pin, completing the production retention sweep, and collecting rollout evidence remain deployment steps in that sequence; this review did not perform them.

## Previous Finding Verification

The required instances below include the repair ledger's child rows. Earlier closed findings are also included to make their status explicit. None was blocked on an unresolved author decision.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R4-F1 — Two recorded Windows L1 tests still exceed the runtime budget | R4-F1.1–R4-F1.12: corpus, saved-submission recovery, clean controls, complete timing inventory, differential, append, replay, release-comparison and Git transport siblings | verified fixed | Checked each instance below against source and measured output. Independently parsed both final Windows logs: 1,198 measured passes each, maximum 3.447 s and 3.714 s. Current macOS evidence-client run: 1,292 passes, maximum 3.006 s. | None. The planner audit's separately cleared loaded-run measurement is described under verification. |
| R4-F2 — Cross-check sends execution-only options to the test lister | R4-F2.1–R4-F2.8: shared native/archive listing, all four OS routes, build fallback and completion refusal | verified fixed | Inspected shared argument projection and every caller. Independently ran all 81 completion tests and 129 cross-check tests, including real native/archive listing controls and route assertions. | None. |
| R3-F1 — Native elevated Windows processes reject their own private files | R3-F1.1–R3-F1.10: cache, activation, journal, provisioning, host-config fixture, capture/session, copied reports, directories/foreign owners, rendezvous sibling and forced-owner regressions | verified fixed | Current creation helper retains both protected access-list installation and current-user owner assignment; existing-file ownership refusal remains. The forced-owner tests remain registered. Review 4's native evidence is supplemented by both repaired Windows package logs and the current macOS public-operation suite. | None; this review did not repeat the native Windows invocation. |
| R2-F1 — Hidden local policy edits still enter the hook committed selection | R2-F1.1–R2-F1.11: initial/final hook decisions, validation handoff, CLI/hosted/preview boundaries, capture, Python callers, documentation and exports | verified fixed | Hook initial selection and final claim checks still use the shared dirty predicate, including hidden tracked entries. Planner departure and CLI tests pass. Split capture cases retain assume-unchanged, present skip-worktree and absent sparse-path assertions. All four exported patch routes replay exactly. | None. |
| R1-F1 — Duplicate plan identities reach runnable output | R1-F1.1–R1-F1.10: cells, packages, environments, areas, build owners, rows, other identity lists and derived consumers | verified fixed | Shared validation rejects repetitions before identity maps lose them; selection admission, projection and application retain that validator. Current planner and evidence-client suites pass the public duplicate-identity and refused-output cases. | None. |
| R1-F2 — Dirty selections share committed-tree lookup keys | R1-F2.1–R1-F2.13, including the hook sibling repaired by R2-F1 | verified fixed | CLI checkout/context and final claim guards remain in place; public departure, preview, admission and command wiring cases pass. Hook committed-tree materialization and hidden-entry checks remain connected. | None. |
| R1-F3 — Local plan previews bypass verification binding | R1-F3.1–R1-F3.13: local preview, transplant, hosted/hook callers, withheld credit, compatibility, supplied plans, seed, verification and projections | verified fixed | Local preview passes the full decision with its own context and scope to bound application and keeps the pristine selection on failure. Hook calls the bound verifier; hosted and seed callers preserve the same boundary. Current public decision/application and CLI binding tests pass. | None. |
| R1-F4 — The rollback restores retired scope-note selection | R1-F4.1–R1-F4.18: transport, adoption/publication, qualification, helper/caller retirement, package isolation, documentation, exports and rehearsal inventory | verified fixed | Independently replayed baseline→bootstrap, bootstrap→cutover, cutover→rollback and bootstrap→rollback-hunks using a temporary index. Every tree matches `trees.env`; both rollback routes agree. Resulting rollback workflow excludes scope-note fetching and has no scope verification/adoption step. Dedicated rollback changes retain retirement of the hook publisher. | None; full deployment rehearsal was not repeated. |
| R1-F5 — Three L1 tests still compile the planner inside their deadlines | R1-F5.1–R1-F5.12: three consumers, warm control, setup, launcher, subprocess/compilation fixtures, hook fixture, toolkit and suite setup | verified fixed | Nextest setup still builds and exports the planner before the three consumers; their mandatory prebuilt checks remain. Current toolchain-disabled planner smoke tests pass. Review 4 and the repair's repo-deps package run supply the unchanged downstream evidence. | None. The later runtime siblings do not reopen the original compilation instances. |

### R4-F1 instance verification

Windows timings below are independently extracted from `/tmp/r4f1-xc-win-final3.log` and `/tmp/r4f1-xc-win-final4.log`; they are recorded repair runs, not newly executed Windows receipts. Source inspection establishes what changed and what assertions remain. The current macOS package run independently exercises those changes.

| Child ID | Required instance | Verification evidence and outcome |
| --- | --- | --- |
| R4-F1.1 | Complete qualification corpus integrity | Inventory, eight case-reference shards, graph-object and snapshot-blob checks remain. The guard checks that each shard index has exactly one correctly wired test and limits shard size. All 13 corpus tests pass; Windows module maxima 1.967/1.197 s, current macOS 0.131 s. |
| R4-F1.2 | Closed saved-submission recovery | Four tests retain no-recovery refusal, missing-disposition refusal, ingested lifetime staying stored, and refused lifetime recreation. One performs the real push/deletion and compares the saved marker and receipt with the smaller starting fixture. The other cases execute the public recovery operation. All pass within budget. |
| R4-F1.3 | Parity manifest/disk inventory | Exact inventory comparison remains, with its positive corpus-size guard. Passes in both Windows logs and current suite. |
| R4-F1.4 | Rejected submission retry and accepted replay | Retry still crosses a real refusing/accepting remote. Separate accepted-replay test installs a refusing hook, proving replay does not push. Windows inbox module maxima 2.904/2.986 s; macOS 1.082 s. |
| R4-F1.5 | Unknown push status and lifetime | Existing uncertain-attempt marker and absent-lifetime refusal assertions remain. Passes in both Windows logs and current suite. |
| R4-F1.6 | Exact staged bytes and replaced-member refusal | Public saved-listing/staged-member round trip and replacement refusal remain. Passes in both Windows logs and current suite. |
| R4-F1.7 | Every other measured package test | Parsed every PASS duration: 1,198 in each Windows log and 1,292 in the current macOS log; none reaches five seconds. The added capture split retains clean, assume-unchanged, present skip-worktree and absent sparse-path cases; capture module maxima 1.993/2.104 s on Windows and 2.410 s on macOS. |
| R4-F1.8 | Differential main-tip family | Collection parsing/hashing is shared across records; member integrity is still checked at staging and untrusted reads. Differential fixtures use the explicitly test-only store without durable acknowledgment writes. Production publication retains them; pending/replay tests retain persistence coverage. Windows module maxima 3.091/2.655 s; macOS 1.711 s. |
| R4-F1.9 | Append family | Module is registered as `append_protocol`; the assertions are retained. Windows maxima 0.091/0.113 s; macOS 0.096 s. The recorded Windows command-line scanning behavior is documented in the OS skill. |
| R4-F1.10 | Replay family | Fixtures use unflushed staging while keeping acknowledgment persistence; the test-only no-acknowledgment setting is separate. Windows maxima 1.848/1.688 s; macOS 0.271 s. |
| R4-F1.11 | Release-comparison family | Read-only fixtures share the seeded repository and read trees through gix; the fetching/mutating case keeps its private repository. Windows maxima 2.173/2.186 s; macOS 0.533 s. |
| R4-F1.12 | Inbox Git creation and fetching | Creation and fetching have separate tests, retaining create-only, exact-tip deletion and tracking-ref assertions. Direct configuration and deterministic seeding reduce subprocess work. Windows maxima 2.316/2.038 s; macOS 0.406 s. |

The product optimization in evidence-client's staging path returns the manifest it just validated after its own successful rename. A competing writer's existing bundle still receives read-back validation, and publication rereads and verifies staged members under its lock. The test-only acknowledgment switch is behind `test-fixtures`, enabled by the package's own dev-dependency; ordinary store constructors keep acknowledgments enabled. These changes preserve the public trust and recovery boundaries rather than weakening validation to improve timing.

### R4-F2 instance verification

The correction is at the shared `_expected_manifest` recipe boundary in `just/devops.just`: listing drops run-only options; `_test` continues receiving the original arguments. Archive listing first removes build-only flags. Test selection, features, archive/remapping arguments and the separator's trailing arguments remain available to listing.

| Child ID | Required instance | Verification evidence and outcome |
| --- | --- | --- |
| R4-F2.1 | Native expected-test listing | Real scratch-crate tests compare control with separated and joined thread/output options. Same package/test listing; forwarded options remain recorded. Pass. |
| R4-F2.2 | Archive expected-test listing | Real `cargo nextest archive` control and execution-option mutation produce the same listing. Pass. |
| R4-F2.3 | Linux native/archive | Both route tests prove original execution arguments reach both recipes; shared recipe then projects only listing. Pass. |
| R4-F2.4 | macOS native/archive | Same route assertions and shared projection. Pass. |
| R4-F2.5 | Windows native/archive | Both PowerShell route assertions retain execution arguments; common manifest correction applies. Pass. |
| R4-F2.6 | WSL2 native/archive | Archive route test and route-inventory guard pass. Native probe uses the same `_expected_manifest` boundary; no separate unfiltered listing remains. |
| R4-F2.7 | Implicit build-flag fallback | Bash and PowerShell smoke paths retain execution options on direct `nextest run` and invoke no listing. Pass. |
| R4-F2.8 | Failed listing and qualification | Unknown-option reproduction still fails without writing a manifest. Failed-manifest route tests and completion refusal still pass. No listing failure is suppressed to manufacture proof. |

## Unblocked Findings

None.

## Blocked Findings

None. No author decision is needed to close this review.

## Recurrence

No new finding repeats an earlier class. The additional runtime siblings discovered during repair are included in R4-F1's verified inventory above; they are not partial repairs or newly open findings. The original planner-compilation finding remains separately closed.

## Verification and acceptance coverage

The user-facing requirements here are planning results, machine-readable documents, Git/filesystem state, subprocess adapter behavior, publication, and retention. They require Level 1 verification. The specification makes no promise about terminal key encoding, keyboard interaction, rendered layout, mouse input or browser behavior that needs Level 2 or Level 3.

| Requirement | Strongest relevant verification inspected or executed | Assessment |
| --- | --- | --- |
| Preserved scheduling, dependencies, archive-only producers, nested areas, rename/deletion and narrowed readers | Current Level 1 public selection/decision tests and frozen reference replay | Pass |
| Release eligibility/output, post-merge anchor recovery, policy changes and reopened work | Current Level 1 release/anchor/admission cases; post-merge reuse is deliberately recalculated | Pass |
| Invalid plan refusal before dispatch, identities and output limits | Current Level 1 shared validation, selection/projection/application and CLI refusal tests | Pass |
| Committed context identity, expiry, safe misses and tool-free ordinary hits | Current Level 1 context/admission/checkout and toolchain-disabled prebuilt CLI tests | Pass |
| Fresh per-cell decisions, exact binding and no reselection during overlay | Current Level 1 verifier/application and CLI tests; local, hosted, seed and hook caller inspection | Pass |
| Trusted selection-only submissions, producer checks, interruption/retry and lasting disagreement | Current Level 1 evidence-client transport/publication/inbox tests using local stores and forge fixtures | Pass |
| Retention citations, late references, partial deletion/retry and pruned misses | Current Level 1 plan-retention tests and retained admission fallback | Pass |
| Expected-test listing and completion with forwarded execution options | Shipped Just recipe over a compiled native/archive crate; all route and completion tests | Pass |
| Coordinated deployment and rollback with retired transport kept retired | Four independent temporary-index patch replays and resulting workflow inspection | Pass for implementation; live deployment remains staged |
| Test compilation, registration and runnable tiers | Declared targets/module lists and both current tier-coverage checks | No stranded tests |

### Executed checks and runtime clearance

| Check | Result |
| --- | --- |
| `just test` in `ci-planner/`, confirmation without the other package suite | 759 passed, zero skipped; none at or above five seconds; 5.056 s test execution, slowest 2.534 s |
| `just test` in `evidence-client/` | 1,292 passed, two skipped; none at or above five seconds; 18.771 s test execution, slowest 3.006 s |
| `python3 scripts/ci/test_completion.py` | 81 passed in 13.862 s total |
| `python3 scripts/ci/test_cross_check.py` | 129 passed in 261.853 s total |
| `just check-tier-coverage ci-planner` and `evidence-client` | No stranded tests |
| Deployment exports | Bootstrap `68f48aa524380029c2f8baf1fb8b648195b0906a`, cutover `1447db1a57e972ec8171a3f6959df3ea2705675e`, rollback `935d47af6e7724694b34f9d1dcdffaa9edc1e061`; every route matches |

The **first** planner package run is not an unqualified passing timing result: its workspace source-input audit took **5.499 s**. That run overlapped the independently executing **1,292-test evidence-client suite** and Python cross-check suite launched by this review. Both Rust suites used the normal package concurrency. Their captured logs finish at 20:38:35 UTC and 20:38:40 UTC, with 11.735 s and 18.771 s test execution respectively, corroborating the overlap. The cross-check suite finished later at 20:40:31 UTC.

The testing skill's `test-speed.md` defines a loaded host as high load average **or other visibly running heavy jobs**, and requires an isolated measurement for a result between five and ten seconds. That independent heavy-job condition is established here; it is not inferred merely from a later fast run. The audit then passed **alone in 2.526 s** and in the package confirmation **in 2.534 s**, after the other suites finished. A subsequent `uptime` reading was 10.20/9.33/10.74 on 10 logical cores; that reading alone is not claimed to be well above the core count. The known overlapping heavy jobs, isolated result and complete confirmation provide the clearance.

The timing sweep includes all 759 planner and 1,292 evidence-client results. All six workspace-audit cases were checked: the real sidecar audit took 0.180 s, its three small controls 0.024–0.054 s, and the source-input fixture 0.040 s in the first package run. The related 111 input-scanner tests, 24 reference cases and 158 selection tests also remained below five seconds. No test reached ten seconds. The Windows package measurements above are separate evidence and are not replaced by these macOS results.

Logs for this review are `/tmp/r5-planner.log`, `/tmp/r5-planner-confirm.log`, `/tmp/r5-source-audit-isolated.log`, `/tmp/r5-evidence.log`, `/tmp/r5-completion.log` and `/tmp/r5-cross-check.log`. An attempted filtered `just test -E` invocation failed in shell argument parsing before running tests; the isolated measurement used an exact nextest filter instead. No result is credited to that failed invocation.

## Input robustness matrix

Default: invalid local configuration or transported documents return a located error before runnable output or publication. An invalid or unavailable remote candidate causes a named miss and fresh validated calculation. The port retains the specification's declared compatibility defaults. Shared field validators are exercised through public results; command tests prove wiring.

| Loader or shared validator | Coverage inspected and exercised by the current suites | Defined exceptions |
| --- | --- | --- |
| Strict JSON loader | Root/nested duplicate keys, malformed/trailing content, non-object documents, versions and bounded reads | Lookup snapshots have a distinct, larger bounded ceiling |
| Context, claim, envelope, conflict, snapshot and serialized decisions | Required/nullable members, absent/null/type distinctions, mixed/all-invalid collection members, empty values, uniqueness and cross-field binding | Explicit nullable proof slots and missing candidate bytes represent distinct supported states |
| Environment table and package CI policy | Public control/mutation cases for required members, governance, events, producer/runtime contracts, features, native inputs and list elements | Absent/null/empty environment events mean all events; documented legacy package-policy/default forms remain supported |
| TOML manifests, baseline, toolchain and release policy | Invalid/trailing syntax, duplicate/redefined keys, supported TOML syntax, governance dates and release eligibility | Missing or zero-byte skip baseline means empty policy |
| Resolved plans and carried application | Shape/version refusal, duplicate identity collections, environment/build/row consistency and CLI refusal before output | Versioned optional projections and compatibility application retain their contract; production evidence reuse is bound |

The scan included `serde(default)`, `Option`, `filter_map`, `unwrap_or_default` and `.ok()` in policy, discovery, context, adapter, selection and decision readers. Inspected permissive reads either follow validation or implement the explicit defaults above. No new realistic configuration defect was established. The listing repair processes command arguments; it introduces no serialized configuration loader requiring a separate field-shape matrix.

## Implementation-record corrections

No newly verified false behavioral statement was found in `log.md` or `implementation-log.md`, so neither record required correction. Earlier dated corrections remain. This review preserves the previous review's `implemented` and `implemented_by` claims, adds its `next` link, and advances the specification's review counter and completion flag. No production source, tests, deployment artifacts, Git commits, pushes or publication were changed by this review.
