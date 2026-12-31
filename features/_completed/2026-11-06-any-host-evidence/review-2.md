---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F3 (high): Local producers omit required reusable activities'
  - 'R2-F1 (high): Hosted captures reject their companion dependency directories'
  - 'R2-F2 (medium): Browser observation misses the supported Playwright cache'
  - 'R2-F3 (high): The bootstrap workflow test exceeds the Level 1 time budget'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: 2026-11-21T18:03:48-08:00
spec: 2026-11-06-any-host-evidence/spec.md
implemented: true
description: A **feature** review of `2026-11-06-any-host-evidence/spec.md`
feature: 2026-11-06-any-host-evidence/review-2.md
previous: 2026-11-06-any-host-evidence/review-1.md
next: 2026-11-06-any-host-evidence/review-3.md
log: /Volumes/coding/rusty-biscuit/features/2026-11-06-any-host-evidence/log.md
implemented_by: claude/opus
---

# Review 2

The feature is **not production ready**. Six previous findings are verified
fixed. The companion-producing paths are partially repaired: they now refuse
incomplete evidence correctly, but some still cannot produce the complete work
required for reuse. Two newly found siblings concern hosted output directories
and browser discovery. A measured test-speed failure also remains.

All findings have a repair within the existing specification. No author decision
is needed. Deployment, the client release and pin, and cross-OS proof remain
outside this code review's readiness decision. There is no `Human rulings`
section in review-1, and this review preserves its accepted implementation
decisions, including plan generation 9, the standalone hook handoff, explicit
smoke for hand-fed plans, and the prerequisite's exact-head release command proof.

## Previous Finding Verification

The required-instance lists below include **all child rows in the repair's
Finding Ledger**, including its additional discoveries. Passing tests were
checked against the relevant implementation paths; ledger dispositions alone
were not treated as evidence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Proofless test passes bypass the new qualification requirements | R1-F1.1–R1-F1.10: observations; unavailable listings; durable/inbox projections; companions; commands; failures; advisory/release; receipts; L1 substitution; capture's reusable flag | **verified fixed** | evidence-client's [resolver](../../evidence-client/lib/src/qualification/resolve.rs) requires proof for v9 passes, including receipts. Its [command projection](../../evidence-client/lib/src/qualification/mod.rs) refuses proofless L1 substitution. Passing tests include `execution::a_receipt_without_proof_is_unproved_under_a_version_9_plan`, proofless observation/advisory tests, `inbox::a_version_9_plan_leaves_a_proofless_pass_unproved_in_the_inbox_and_in_its_durable_copy`, capture's unavailable-listing test, and the v9 lifecycle/release test. Missing proof still does not hide failures. | None. |
| R1-F2 — Execution facts are invented, omitted, or not compared | R1-F2.1–R1-F2.14: hook linker/config; remote/hosted native facts; archive facts; compiler; command build settings; tools/capabilities; browser comparison; existing build checks; scheduling/advisory/release; schema mirrors; lint flags; full remote observation | **verified fixed** | [Observation](../../evidence-client/lib/src/recording/observe.rs) is wired into hook, remote and hosted producers. [Execution qualification](../../evidence-client/lib/src/qualification/execution.rs) compares compiler, flags, configuration, linker, applicable tools and browser family. `observe`, `execution`, and command qualification tests pass; hook tests exercise emitted build facts against committed contracts; hosted workflow contracts pass. Archive facts still come from manifests. Schema/plan Python checks are included in this review's verification. Release command semantics remain the explicitly allowed prerequisite behavior. | The newly added browser detector has a separately identified missed discovery site, R2-F2; this is not the original absent browser comparison. |
| R1-F3 — Local producers omit required reusable activities | R1-F3.1–R1-F3.13: standalone; hook commands/companions; public local identity; remote/seed companions; hosted adapters; verifier; reusable flag; per-command builds; lint flags; seed unsupported handling; artifact names; hook Node outputs | **partially fixed** | [Hook activity collection](../../scripts/ci-push/evidence.rs) now stages commands and companions under `local:capture`; per-command builds/names and finish refusals are implemented. Clean standalone execution delegates to the hook. Hook command/companion and inbox public-projection tests pass. The two nested Node directories are declared hook outputs. However, [remote finishing](../../evidence-client/cli/src/producers.rs) still supplies no companion outcomes, and the hook launches test-audit suites without installing their dependencies in its fresh worktree. | R1-F3.5's remote producer remains incomplete. R1-F3.3's complete fresh-worktree companion path also needs dependency preparation. The remainder and every clean sibling are enumerated below. |
| R1-F4 — Activation restrictions are not honored across callers | R1-F4.1–R1-F4.13: Python fallback; native/WSL workflows; preview; hook; cross-check; seed; Rust rule; status ingestion; promotion; release; malformed cross-check output; publication | **verified fixed** | [Python activation](../../scripts/ci/evidence_client.py) refuses unavailable decisions where the pin must be established. Workflow input guards propagate withheld writes; `ci-evidence-writes-refused` prevents status-artifact ingestion from undoing that choice. Promotion/publication are guarded. Preview, cross-check and release callers honor refusal. Activation/producer/hosted tests, Python adapter tests and workflow guard-model tests pass. Legacy authorities that require no runtime decision retain their agreed behavior. | None. |
| R1-F5 — A remote retry produces a collection with a missing predecessor | R1-F5.1–R1-F5.10: predecessor selection; collection construction; hook retry policy; command original-run chains; reader restrictions; ordering; filtered legs; uncarryable predecessors; cross-run command refusal; stderr | **verified fixed** | [Retry-chain recording](../../evidence-client/lib/src/recording/retry.rs) carries original predecessor observations and digest-checked attachments. Producer staging and `FinishRequest::retried` consume the chain. `capture::a_retry_in_a_later_run_carries_its_recorded_predecessor_and_clears_it` passes, including retained-chain/compaction and unlinked controls. Invalid-context/altered/missing-byte cases and command within-run/cross-run checks pass. Cross-check preserves diagnostics and requests no whole-tier predecessor for filtered work. Hook attempts remain deliberately unlinked and direct explicit retries to cross-check. | None. |
| R1-F6 — A failed inbox push prevents retry of the saved submission | R1-F6.1–R1-F6.6: rejected push replay; durable recovery; generic transport; identical replay; closed lifetime; publisher retry instructions | **verified fixed** | [Saved transport](../../evidence-client/lib/src/inbox_transport.rs) distinguishes never-created, uncertain and observed-created state. The real temporary-bare-remote rejection/retry test passes, alongside unknown-status, closed-lifetime recovery and idempotent replay tests. Generic submit still checks the exact commit. Hook and remote errors name the saved-bundle retry command. An uncertain push still requires its lifetime disposition, as designed. | None. |
| R1-F7 — Producer and source-ref restrictions still exclude eligible host evidence | R1-F7.1–R1-F7.9: unmerged remote heads; truthful source/scope; main landing; main inbox reads; squash promotion; local branch behavior; legacy allowlist; scoped retries; hook explanation | **verified fixed** | [Scope selection](../../evidence-client/lib/src/recording.rs) uses verified main reachability or the named branch, and cross-check forwards the branch. [Inbox scope/eligibility](../../evidence-client/lib/src/qualification/inbox.rs) checks main reachability before source-ref spelling. Tests cover already-main branch submissions, off-main branches, same-repository squash merges, producer scope refusal/acceptance, and branch-scoped retry lookup. Legacy-only restrictions and merged-PR safety remain intact. | None. |

## Unblocked Findings

### R1-F3 (high): Local producers omit required reusable activities

**Authority: spec.** “The shared recorder handles reusable runs from `ci-local`,
the pre-push hook, `cross-check`, `ci-seed`, and hosted CI,” and “Reuse only when
all planned companions have completion proof and matching inputs, tools, and
environment.” Review-1 required the remote adapter to record the attached work
or explicitly run it through the shared producer. Merely reporting it unproved
is safe qualification, but leaves that implementation requirement unfinished.

**Class:** producer paths omit execution or preparation of required companion
activities, so their passing Rust run cannot supply a reusable cell.

In evidence-client-cli, [rig](../../evidence-client/cli/src/producers.rs:823),
the remote-run publisher, still constructs `FinishRequest` with
`companions: Vec::new()`. The remote shell executes the Rust suite alone. For
example, a Linux cross-check of `test-toolkit` owes the registered test-audit
suites; it cannot qualify even when Rust, Node, and pnpm are available and all
Rust tests pass. New `unproved` diagnostics correctly describe the omission;
they do not perform the omitted work.

The hook now runs companions, but a private worktree contains no installed
Node dependencies. [run_companions](../../just/ci-local.just:737) directly
launches `pnpm --dir tools/test-audit typecheck` and `test` through the registry.
Neither the hook nor those recipes installs the dependencies. A direct control
on the existing installed test-audit checkout exited 0. Copying the same source
and configuration without `node_modules`, then running the same typecheck,
exited 2 with missing Node type definitions and pnpm's missing-install warning.
The author's installation in the original checkout cannot populate the hook's
new private directory. This is distinct from the now-fixed ignored-output check.

| Instance | Site | Shape tested or invariant checked | Observed result | Expected result |
|---|---|---|---|---|
| R1-F3.1 | Bare standalone `ci-local`; explicit hand-fed plan | Clean committed branch versus smoke invocation | Clean: bare invocation delegates to isolated hook; explicit plan stays smoke | Preserve this accepted handoff and smoke distinction |
| R1-F3.2 | Hook lint/check staging | Command status/completion, argv, per-command build | Clean: supplied to capture; command qualification tests pass | Preserve truthful command evidence |
| R1-F3.3 | Hook test-audit companion execution and staging | Same sources with dependencies versus fresh private worktree without them | Installed control typechecks; fresh copy fails; hook performs no install | Prepare dependencies in the isolated checkout, run suites, carry their actual completions |
| R1-F3.4 | Public command identity and inbox admission | Local identity versus claimed hosted workflow | Clean: local identity admitted; fake CI identity refused | Preserve authorization boundaries |
| R1-F3.5 | Remote shell → rig finish; seed consumer | Existing Linux L1 cell with test-audit/Python/frontend companions | Remote runs no companion recipes and always supplies an empty list; missing companions stay unproved. Seed calls the same adapter and marks companion-bearing cells unsupported | Run required attached work through the remote/shared producer and carry its proof. Preserve seed's L1-only limit |
| R1-F3.6 | Hosted companion adapters | Status and completion-backed companion records | Clean for activity execution/staging; Node checkout qualification has the separate R2-F1 defect | Keep working activity proof; repair output declarations separately |
| R1-F3.7 | Shared verifier | Complete versus omitted companion outcomes | Clean: passing supplied outcomes qualify; missing outcomes refuse with `execution-companions` | Preserve conservative qualification |
| R1-F3.8 | Capture reusable result | Missing/failed planned companion | Clean: `unproved` is populated and `reusable` is false | Preserve truthful result |
| R1-F3.9 | Mixed command/test capture | Independent command build | Clean: `CommandCapture.build` keeps command settings separate | Preserve |
| R1-F3.10 | Hook lint environment | CI's warning flags | Clean: recorded lint build uses `-D warnings` | Preserve |
| R1-F3.11 | Seed unsupported classification | Companion-bearing fixture versus current registry | Clean safety: unsupported, not passed. Current registered companions are Ubuntu-only, so no new Windows/WSL companion requirement is requested here | Do not widen seed to other gates or move companion work to another spec |
| R1-F3.12 | Multiple commands in one capture | Public artifact names | Clean: names are per cell | Preserve |
| R1-F3.13 | Hook after-check | Both registered Node install directories | Clean: hook declares both; real-inspector probe accepts the nested output when declared | Preserve exact directories, not a broad ignore exemption |

**Smallest repair:** provision the selected Node companions' dependencies once
in the private checkout, using the committed lockfile. Run the selected
companions in the remote producer and attach their existing completion/report
records through the shared recorder. Keep unsupported gates, missing tools,
archive-path scans and failures conservative. Add one producer-to-verifier test
for a real registry companion selection and a fresh dependency directory; the
current synthetic companion-record tests prove storage/qualification but miss
execution preparation.

### R2-F1 (high): Hosted captures reject their companion dependency directories

**Authority: spec.** “Generated build outputs are not source changes,” and the
same complete proof must qualify from hosted producers when requirements match.
In test-toolkit's hosted workflow, [capture output declarations](../../.github/workflows/_package-ci.yml:912)
allow `target`, `ci-artifacts`, and root `node_modules`; the registered suites
install under `tools/test-audit/node_modules` and
`homelab/server/frontend/node_modules`. The root allowance covers neither.

**Class:** generated activity output is classified as input contamination
because producer output declarations omit the actual nested directories.

A temporary L1 probe used evidence-client's public `capture::begin` and real
`GitCheckout` inspector with an isolated committed fixture. The clean control
was reusable. Adding only root `node_modules/dependency.js` kept it reusable.
Adding either registered nested dependency path instead made the ignored-path
check fail and the session nonreusable. Adding that exact nested path to the
output list restored the control. No package install, real workflow or remote
credential was necessary for this reproduction.

The test workflow installs workspace dependencies **before** capture; its
initial check can therefore already fail. Homelab lint installs in its own
companion step, so that path can fail the final check instead. Both result in
unproved hosted evidence despite successful planned work. Scheduling, advisory
and test-based release readiness consume the shared qualification refusal;
none repairs a contaminated-checkout proof downstream.

| Instance | Site | Shape tested or invariant checked | Observed result | Expected result |
|---|---|---|---|---|
| R2-F1.1 | Hosted test capture, `_package-ci.yml` | `tools/test-audit/node_modules`, installed by workspace setup | Real inspector refuses it under the workflow's output list | Accept this declared generated dependency output |
| R2-F1.2 | Hosted test capture, same job | `homelab/server/frontend/node_modules` | Same refusal | Accept this declared generated dependency output |
| R2-F1.3 | Hosted lint capture | Homelab companion creates its nested `node_modules` after capture | Same output policy; final checkout check rejects the generated directory | Declare the directory before launch so both checks accept it |
| R2-F1.4 | Hosted check capture | Native compilation, no registered Node companion or Node install step | Clean: no nested Node output is generated on this path | Preserve compile output policy |
| R2-F1.5 | Hook capture | Same two nested directories | Clean after review-1 repair: both explicitly declared; real-inspector control qualifies | Preserve |
| R2-F1.6 | Remote and WSL capture | Rust-only runs, no companion dependency install | Clean for this output class today: only `target` is generated. Remote companion support remains R1-F3 | Declare the selected output directories when implementing companions |
| R2-F1.7 | Capture finish → shared resolver → scheduling/advisory/release | Nonreusable checkout proof | Clean refusal: incomplete checkout proof earns no passing credit | Fix producer declarations, retain reader checks |

**Smallest repair:** give hosted producers the exact generated paths used by
the selected registered companions, as the hook now does. Add a contract or
public-inspector test tied to those hosted declarations. Do not accept arbitrary
ignored files or change checkout qualification.

### R2-F2 (medium): Browser observation misses the supported Playwright cache

**Authority: spec.** Browser tests may reuse with the runtime the recipe used;
qualification must establish the actual environment rather than lose otherwise
complete proof. The existing browser harness explicitly supports a cache-only
Chromium installation on macOS. The new evidence-client
[browser detector](../../evidence-client/lib/src/recording/observe.rs:416)
says it mirrors the harness but omits that supported discovery branch.

**Class:** two runtime detectors disagree about a supported executable location,
so successful browser execution cannot establish its runtime for reuse.

The browser-harness package's
[find_chrome](../../biscuit-browser-harness/src/lib.rs:145) falls back to
`$HOME/Library/Caches/ms-playwright/chromium-*/chrome-mac/Chromium.app/Contents/MacOS/Chromium`
when no `CHROME` override or conventional installation exists. Evidence-client's
public `observe_tools` never searches this cache. A temporary test using the
existing scripted host supplied this executable and its valid `Chromium ...`
version: observation returned no browser. Setting only `CHROME` to the same
executable returned the expected browser tool. The existing public qualification
test confirms that a missing browser tool gives `execution-browser`.

| Instance | Site | Shape tested or invariant checked | Observed result | Expected result |
|---|---|---|---|---|
| R2-F2.1 | Evidence-client browser observation | Cache-only macOS Chromium, absent override | No browser tool recorded | Record the same runtime the harness launches |
| R2-F2.2 | Same observer | `CHROME` explicitly names that same executable | Clean positive control: valid browser version recorded | Preserve |
| R2-F2.3 | Same observer and browser harness | Conventional macOS/Linux executable paths | Clean by code invariant: both use the same ordered conventional path list | Preserve |
| R2-F2.4 | Browser harness cache fallback | Playwright's existing `chromium-*` layout | Harness returns the cached executable; evidence observer has no corresponding branch | Share or faithfully reuse discovery behavior |
| R2-F2.5 | Producer callers and shared qualification | Hook/remote/hosted callers of `observe_tools`; absent runtime reaching scheduling/advisory/release | All callers share this detector; browser qualification conservatively refuses missing runtime | Repair discovery once; keep missing-runtime refusal |

**Smallest repair:** reuse the supported browser discovery logic or add its
existing cache fallback, with the cache-only control. No new browser family,
installation format, or cross-platform browser policy is requested. Also correct
the new detector's inaccurate “Mirrors” comment in the same repair.

### R2-F3 (high): The bootstrap workflow test exceeds the Level 1 time budget

**Authority: defect and repository review rule.** An L1 test above five seconds
is a failing test, including unchanged code encountered by this review. In
package test-toolkit,
[release_path_bootstraps_the_client_once_without_the_evidence_client](../../tools/test-toolkit/tests/ci_workflow_contracts.rs:2834)
took **5.046 s** during the 266-test workflow contract run. That run cannot be
reported as a passing test gate merely because nextest's assertions passed.

**Class:** a grouped subprocess fixture competes for host resources and exceeds
the per-test time budget even though the same test is fast alone.

The isolated measurement was **2.212 s**; it was **2.982 s** in the later full
605-test package run. The first nearby load measurement was **8.95** on the
**10-core** host (`sniff hardware --json`); that does not establish the prompt's
exception of a load average well above core count. Other review suites were
running concurrently, which explains contention but does not by itself waive
the stated rule. This is a speed defect, not a bootstrap behavior failure.

The sweep checked every release-path driver group in the changed workflow test
file against the same run. Values below are test durations, not suite totals.

| Instance | Site / shape tested | Observed result | Expected result |
|---|---|---|---|
| R2-F3.1 | `release_path_bootstraps_the_client_once_without_the_evidence_client`, three bootstrap driver cases | 5.046 s grouped; 2.212 s alone; 2.982 s in later package run | At most 5 s in the suite under the applicable rule |
| R2-F3.2 | `release_path_commands_write_step_outputs_and_locate_errors` | Clean: 4.901 s | At most 5 s |
| R2-F3.3 | `release_path_recovers_a_missing_release_and_keeps_a_failing_status` | Clean: 4.372 s | At most 5 s |
| R2-F3.4 | `release_path_publishes_each_package_once_from_a_fresh_clone` | Clean: 4.198 s | At most 5 s |
| R2-F3.5 | `release_path_refuses_inconsistent_remote_state_before_mutation` | Clean: 4.145 s | At most 5 s |
| R2-F3.6 | `release_path_dry_run_commands_calculate_without_credentials` | Clean: 2.269 s | At most 5 s |
| R2-F3.7 | `release_path_resolves_tags_to_their_peeled_commit_on_origin` | Clean: 1.745 s | At most 5 s |
| R2-F3.8 | `release_path_selects_only_untagged_versions_at_the_head` | Clean: 1.717 s | At most 5 s |
| R2-F3.9 | Selection, reviewed drafts, malformed-field, forge-error, configuration and driver-group inventory tests | Clean: each 0.170–0.378 s | At most 5 s |

**Smallest repair:** reduce repeated bootstrap fixture/process setup, or expose
the three existing independent bootstrap driver cases as individual L1 tests,
retaining the existing case-inventory guard and all assertions. Do not raise a
timeout, rename this into another tier, or reduce its coverage. Recheck both the
isolated case and its containing suite.

## Blocked Findings

None. Every repair above is within scope and reversible without a new author
ruling.

## Recurrence

- **R1-F3 repeats review-1 R1-F3 as an incomplete repair**, especially its remote
  companion instance. The new diagnostics prevent false credit but leave the
  originally enumerated missing producer work. The hook's private-worktree
  dependency preparation was also not checked by the manufactured successful
  companion-record tests. Sweep the actual registered recipes and the producer
  execution paths, not just record construction.
- **R2-F1 is a sibling missed by the review-1 repair of R1-F3.13.** The repair
  correctly added the two Node output directories to hook capture, but did not
  sweep the hosted native test/lint capture declarations that apply the same
  ignored-output rule. This review includes check, hook, remote, WSL and the
  downstream qualification consumers so that the repair has a complete list.
- **R2-F2 is a newly introduced sibling of review-1 R1-F2's runtime-observation
  class**, not a regression of its repaired compiler/browser-family comparisons.
  The repair added browser detection but did not cover the harness's supported
  cache fallback. Conventional paths and explicit override controls are clean.

These requirements have a finite boundary: the current suite registry, current
producer adapters and the browser harness's existing discovery branches. No
new generalized protection layer or wider input language is needed.

## Input robustness and verification levels

Malformed stored proof, session and plan documents must produce a located
refusal and no credit. Existing validators and their public-result matrices
remain covered by the evidence-client suite. Versioned absence under old plans,
explicit empty selections, optional retry/filter values, and tools-only
observations are deliberate exceptions; new-plan proofless passes are now
refused. Failures remain visible without passing proof.

The read-side sweep included `serde(default)`, `Option`, `filter_map`,
`unwrap_or_default` and `.ok()` in the changed observation, capture, retry and
projection code. New native build observation rejects unsupported environment
settings and build-affecting outside-checkout TOML; its tests include normal and
neutral configurations, flags/linker overrides, invalid TOML, profile/target
changes and absent tools. Observation roundtrip tests distinguish native facts
from tools-only facts. The producers generate string-valued environment snapshots;
the hook's permissive snapshot projection was not promoted into a finding based
on a fabricated wrong-type environment value no producer writes. No arbitrary
malformed-wire matrix is requested by the findings above.

| User-facing requirement | Strongest checked verification | Assessment |
|---|---|---|
| Matching input/environment/mode/build qualification; native Windows versus archive WSL2; narrowed selections; required tools/backends/companions | L1 public capture, record, qualification and lifecycle tests, with scripted platforms and a fake store | Appropriate for decisions; actual cross-OS execution remains CI evidence |
| Failed pushes, saved retry, immutable references and scope eligibility | L1 public API tests with temporary Git repositories/remotes and fake forge/store facts | Appropriate; no real credential or production inbox mutation |
| Retry ordering, predecessor preservation and compaction | L1 two-run capture-to-store-to-resolver tests and malformed-chain controls | Appropriate |
| Deferred reporting, freshness, gaps and merge-gate independence | L1 advisory/evaluation tests; Python plan tests; workflow guard contracts | Appropriate; no keyboard or terminal-emulator promise is involved |
| Companion execution and runtime discovery | L1 synthetic proof controls plus direct temporary-worktree/runtime probes | The remaining producer gaps are R1-F3, R2-F1 and R2-F2 |
| Test execution speed | Canonical nextest runs, isolated remeasurement, hardware/load observations | R2-F3 remains; additional loaded-run timings are recorded below |

All new permanent evidence-client tests are declared by `tests/l1/main.rs` in
the `autotests = false` library target, or by the corresponding CLI target.
Their ordinary names select L1. The workflow contracts compile as the
`ci_workflow_contracts` test target; no L2/L3/browser resource or focus change
is required for these decision and transport tests.

## Verification performed

- `evidence-client/just test`: **732 passed, 1 skipped**, 13.318 s test execution;
  no test reached five seconds.
- `just _test repo-deps --lib ci_push`: **385 passed, 30 skipped**, 4.833 s test
  execution; no test reached five seconds.
- `just _test test-toolkit --test ci_workflow_contracts`: **266 assertion passes**,
  6.944 s test execution, **one speed failure** (R2-F3). This is not a clean gate.
- `just test test-toolkit`: **605 assertion passes, 4 skipped**, 25.161 s test
  execution. Bootstrap measured 2.982 s here. Six other tests crossed five
  seconds while load was 13.97 on ten cores; their individual remeasurements
  below clear them under the loaded-host rule. This later run does not erase
  R2-F3's earlier measurement.
- Temporary public-API probes: cached-browser observation **0.013 s** and
  real-Git Node output policy **0.382 s**; both passed assertions demonstrating
  the reported behavior. Probe additions were restored byte for byte afterward.
- Direct test-audit typecheck: installed checkout **exit 0**; same sources in a
  temporary directory without installed dependencies **exit 2**. The earlier
  package-manifest-only experiment found a globally installed Vitest and no
  tests, so it was not used as evidence of a missing dependency failure.

| Loaded-run JUnit-staging test | Package run | Individual remeasurement |
|---|---:|---:|
| `per_package_flags_reach_only_their_own_package` | 5.252 s | 3.752 s |
| `stage_dir_override_is_honored` | 5.237 s | 3.400 s |
| `the_environment_identity_is_stamped_from_ci_env` | 5.058 s | 3.026 s |
| `first_package_failure_still_runs_and_stages_the_rest` | 5.409 s | 3.436 s |
| `hyphenated_package_names_round_trip` | 5.424 s | 3.810 s |
| `absent_ci_identity_is_empty_not_invented` | 5.435 s | 3.333 s |

Python activation, cross-check, local recipe, seed, resolved-plan and
release-path suites: **409 passed** in 456.477 s total (`python3 -m unittest
scripts.ci.test_evidence_client scripts.ci.test_cross_check
scripts.ci.test_ci_local scripts.ci.test_seed scripts.ci.test_resolved_plan
scripts.ci.test_release_path`). An initial probe
recipe was invoked from the root with a filter where a package name was
required; it exited before running tests. The corrected evidence-client-area
invocation ran the two probes successfully. No formatter, commit, push,
production workflow or credential change was performed.

## Implementation record corrections

Corrected false current-behavior claims in `implementation-log.md` about missing
hook command recording, standalone smoke-only execution, hosted write refusal,
plan-preview credit and rejected-push replay, with a dated verification note.
Corrected the repair log's all-fixed claim and R1-F3.5 disposition: conservative
refusal of missing companions does not implement them, and test-audit still
lacks dependency preparation in a fresh hook worktree. Historical phase results
and deployment observations were left historical. These corrections are not
additional findings or requests for human review.

The spec's `review_iterations` is 2. Its completion flag is not set because
findings remain. Review-1 links forward to this review, retaining its original
`implemented` and `implemented_by` claims.
