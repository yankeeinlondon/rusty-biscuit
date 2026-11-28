---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): CDPATH can defeat protection of active build directories'
  - 'R1-F2 (high): Active evidence readers reject the new maintenance contract'
  - 'R1-F3 (medium): Invalid maintenance ownership claims still produce runnable plans'
human_review: true
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.1-sol
recurrence: false
created: 2026-11-26T20:00:57-08:00
spec: 2026-11-17-too-much-work/spec.md
implemented: true
description: A **fix** review of `2026-11-17-too-much-work/spec.md`
fix: 2026-11-17-too-much-work/review-1.md
next: 2026-11-17-too-much-work/review-2.md
log: /Volumes/coding/rusty-biscuit/fixes/2026-11-17-too-much-work/log.md
implemented_by: claude/opus
human_review_items:
  - 'R1-F2: attempt_proof v1 (target, rust, build now optional together for toolchain-free Bash-only proofs) and receipt schema 2 (optional cargo_reports) were amended without version bumps'
  - 'R1-F2: the inbox now admits maintenance case results and listings as public members, and ci-push records receipts in-process through the Rust recorder instead of Python'
  - 'R1-F3: planning now refuses unclaimed, wrong-owner, or doubly claimed companion and maintenance suites; this also attached two previously unclaimed repo-deps suites (test_evidence_cutover.py, test_permission_scope.py)'

---

# Review 1

The fix is not production ready. Three findings need repair. None requires a human decision: each has a recommended repair within the specification. This is the first review, so there are no previous findings to reconcile.

The main selection improvement works: a sweep-only pull request selects three companion-only cells and zero owner archives. The actual 14 Bash cases pass on this Mac. The remaining problems concern protection during cleanup, reuse of hosted results under the active plan generation, and validation before planning.

## Findings

### R1-F1 (high): CDPATH can defeat protection of active build directories

**Authority: defect.** In [scripts/sweep.sh](../../scripts/sweep.sh#L148), a realistic shell configuration, `CDPATH=.:/tmp`, makes a relative requested root or relative `CARGO_TARGET_DIR` lose its explicit protection against orphan cleanup. The script then deletes that directory and its artifacts. This code predates the fix, but the review instructions include existing defects encountered during review. The implementation log expressly identified this risk and isolated it out of the new fixtures.

**Defect class:** capturing a path from `cd` also captures `cd`'s informational output, so an identity used to authorize deletion is no longer the actual filesystem path.

Bash prints the destination when `cd` uses `CDPATH`. These substitutions therefore contain two lines instead of one. An absolute candidate path contains one line; comparing it against the polluted protection value fails. The cleanup treats the protected directory as an orphan.

I ran the actual script using `/bin/bash`, small files, a temporary orphan directory, and stand-ins for `cargo`, `df`, `du`, and `tmutil`. Every candidate had a Cargo cache tag and an old timestamp. No live build directory or host snapshot was touched. The working directory was the temporary orphan directory, and `CDPATH=.:/tmp` was set throughout.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Requested-root protection, line 150 | Relative root `active`, inside the configured orphan scan | Exit 0; `active` and its artifact deleted | Preserve explicitly requested root |
| R1-F1.2 | Cargo-target protection, line 153 | Absolute root elsewhere; `CARGO_TARGET_DIR=active` | Exit 0; active Cargo target and artifact deleted | Preserve explicit Cargo target |
| R1-F1.3 | Candidate resolution, line 163 | Relative orphan scan `.` with an absolute protected Cargo target | Exit 0; active target preserved | Preserve active target; clean control |
| R1-F1.4 | Protection comparison and deletion, lines 166–183 | Absolute requested root and Cargo target, absolute orphan scan | Exit 0; active target preserved | Preserve active target; clean control |

The first two runs logged `[orphan] ... removing <temporary orphan directory>/active`. This follows the incorrect path value through the protection comparison to the real `rm -rf`, rather than checking path formatting alone. These are all three path-capturing `cd` sites in the script and the downstream deletion decision.

**Recommended repair:** make all three path captures independent of `CDPATH`, as the fixture runner already does for its own paths. Add focused cases with relative protected paths and exported `CDPATH`, asserting that the tagged directory and its artifacts survive. This needs no new path abstraction or protection layer.

### R1-F2 (high): Active evidence readers reject the new maintenance contract

**Authority: spec.** “Both local and hosted runners execute the work described by the same plan” and “Reuse qualifying proof within each environment” require the new execution route to be understood by its evidence reader. Actual version-13 plans emitted by the planner are rejected by the shipped evidence-client reader. Even after correcting that parser, the hosted Bash-only producer deliberately omits the attempt proof that reporting-mode qualification requires.

**Defect class:** producers and consumers disagree about the same maintenance plan and execution-proof contract.

The evidence-client package has two distinct plan readers. The shared structural validator was updated, so the planner can emit the new shapes. The [qualification reporting reader](../../evidence-client/lib/src/qualification/plan/reporting.rs#L465) was not updated: it still requires a Cargo profile on every L1 requirement, requires archive-capable execution modes on those rows, allows `companions_only` only for lint, and omits `cargo_gap` from its closed field list. The new planner deliberately emits native, profile-free, companion-only L1 requirements, and a WSL2 Cargo gap beside Bash execution.

I generated real plans with `ci-planner select --repo . --head <current HEAD> --resolved-plan --event <event> --plan-generation 13 --plan-out <temporary file> -- <paths>`, then passed each directly to `evidence-client inputs --plan <file> --head <current HEAD> --repo . --output json`. This is a shipped-CLI reproduction using the current repository registration, not a manufactured malformed plan. Plans and projections remained in temporary directories.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Qualification reporting reader → Ubuntu/macOS maintenance L1 | Sweep-only pull-request version-13 plan | Exit 2: native mode rejected, Cargo profile required, L1 `companions_only` rejected | Read the valid native, profile-free Bash contract |
| R1-F2.2 | Same reader → WSL2 maintenance requirement | Sweep-only push plan; also the deferred WSL2 requirement in the PR reporting view | Exit 2: native mode rejected in favor of archive, profile required, L1 marker rejected | Read native Bash execution without an unrelated archive |
| R1-F2.3 | Mixed reader/maintenance plan | Sweep plus root justfile | Exit 2 on remaining companion-only requirements | Read both mixed and companion-only cells |
| R1-F2.4 | Closed coverage-field reader → governed Cargo gap | Ordinary `scripts/lib.rs` change under version 13 | Exit 2: `/reporting_requirements/4/coverage: ... unknown field "cargo_gap"` | Read the independent Cargo gap while preserving required Bash work |
| R1-F2.5 | Plain-generation reader | Same sweep-only selection, version 12 | No reporting-shape rejection | Clean control: preserve plain-generation behavior |
| R1-F2.6 | Syntax requirement reader | Version-13 projection containing only the selected lint cell and its requirement | Accepted by the plan reader | Clean: companion-only syntax lint is already understood |
| R1-F2.7 | Ordinary/mixed Cargo requirement reader | Version-13 projection containing the Ubuntu mixed Cargo/maintenance L1 cell and its requirement | Accepted by the plan reader | Clean: preserve existing Cargo requirements |
| R1-F2.8 | Shared Rust structural validator and Python mirror | The unprojected plans above | Planner emits the plans; focused Python generation tests accept the new shapes | Clean validator; synchronize the qualification reader with it |
| R1-F2.9 | Hosted Bash producer → reporting-mode evidence qualification | Passing companion-only L1 execution | Producer explicitly returns no attempt proof; reporting-mode verifier explicitly rejects passes without one | Produce a proof the existing verifier can validate |
| R1-F2.10 | Mixed execution producer and syntax release-readiness reader | Cargo plus maintenance; syntax-only release proof | Mixed cells bypass the Bash-only early return; existing syntax release tests accept matching identities and refuse changed inputs | Clean contracts; preserve their requirements |

The last proof mismatch is independently visible in [captured_test_proof](../../evidence-client/lib/src/hosted.rs#L781), which returns `proof: None`, and [execution_refusal](../../evidence-client/lib/src/qualification/resolve.rs#L1226), which returns `execution-companions: ... carries no attempt proof` for a passing observation under a reporting generation. Both `_package-ci.yml` and `_wsl-ci.yml` use this shared producer. This part is a source-established incompatibility; the real reporting reader currently fails earlier, so I do not claim an end-to-end version-13 reuse run reached that later branch.

The new reuse tests build their plans with `schema_version: 10`; the hosted publication test checks publication without subsequently qualifying the stored result under version 13. They therefore miss both integration failures. The public diagnostic attempts to exercise version 13 also exposed the stricter reporting-plan requirements; the final evidence above comes from feeding the actual planner's valid output to the shipped reader.

**Recommended repair:** update every qualification reporting rule for companion-only L1 and `cargo_gap`, then give Bash-only execution a proof that the existing verifier validates for checkout cleanliness, actual platform, exact companions, and retained case/completion artifacts. Extend the shared proof contract as needed without installing Rust or nextest to populate irrelevant fields. Add an actual planner-output-to-reader test for both generations and an emit/publish/qualify test under version 13. Include PR, push/WSL2, ordinary source with a Cargo gap, mixed reader, and syntax controls. Preserve environment binding and rejection of unproved executions; do not bypass the verifier.

### R1-F3 (medium): Invalid maintenance ownership claims still produce runnable plans

**Authority: spec.** “Validate duplicate or contradictory registrations, unknown owners/suites/environments, and missing required inputs before emitting a runnable plan.” Missing, wrong-owner, and multiply claimed maintenance registrations are detected by a separate registry audit, but planning still succeeds. This is an unusual invalid-registration input, so the priority is medium.

**Defect class:** configuration validation exists but is not enforced at the boundary that decides whether work may run.

The ci-planner package's [active_maintenance](../../ci-planner/lib/src/selection/scope.rs#L516) first filters registrations by the correct owner's claim, then checks only those registrations' files. It never calls the ownership audit. [Package policy loading](../../ci-planner/lib/src/policy/package.rs#L309) expressly leaves owner validation to that audit. Consequently, removing a claim silently restores broad package work without the focused Bash checks, while another package can claim a suite it does not own.

I copied the existing in-memory maintenance fixture, changed only its package claims, and called the public scope calculation. The valid control and every invalid claim below returned runnable plans containing three cells.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Active-registration selection | `repo-deps` claims `sweep` once | Runnable focused plan | Runnable focused plan; clean control |
| R1-F3.2 | Active-registration selection → ordinary ownership fallback | No package claims `sweep` | Runnable broad plan; registration inactive | Located refusal before plan emission |
| R1-F3.3 | Package claim loading → suite attachment | Only `test-toolkit` claims `sweep` | Runnable plan | Refuse wrong owner |
| R1-F3.4 | Whole declaration set → selection | Both `repo-deps` and `test-toolkit` claim `sweep` | Runnable plan | Refuse contradictory ownership |
| R1-F3.5 | Separate registry audit | Same three invalid declaration sets | Existing public audit test reports all three defects | Clean validator; connect it to planning |
| R1-F3.6 | Compiled registration validation | Duplicate names/triggers, invalid gates/environments, empty cases/recipes | `suite_registry()` checks `registry_problems` before returning the registry | Clean by the enforced invariant |
| R1-F3.7 | Package policy loading | Unknown claimed suite | Explicit policy error | Clean by the lookup-and-error branch |
| R1-F3.8 | Snapshot validation | Deleted or renamed bound input with surviving active registration | Existing public selection tests refuse with the missing path | Clean; retain this behavior |

This sweeps the claim reader, registration activation, fallback ownership, suite attachment, compiled registration checks, and snapshot checks. It distinguishes the working validator from its missing enforcement.

**Recommended repair:** enforce maintenance ownership consistency before normal scope calculation emits a runnable plan. Preserve historical comparison coverage through explicit fixture setup or a historical replay boundary; do not let that compatibility need weaken current-plan validation. Reuse the existing audit rather than implementing another ownership rule.

## Implementation decisions (informational)

Both parallel readers inspected the spec and implementation record. No listed choice needs a human ruling or later confirmation. The following accounts for every `decisions_for_review` entry, including choices superseded during implementation:

1. The initial delay of the plan-version bump was superseded by versions 12 and 13. No remaining action beyond the proof defect above.
2. Activating registrations only when correctly claimed, while leaving missing claims to an audit, does not meet the spec. Repair through R1-F3; no author decision is needed.
3. The deliberately failing Phase 1 fixture placeholder was replaced. This sequencing choice is closed.
4. Keeping the genuine whole-binary root-justfile reader is justified. Its real recipe consumers explain the remaining repo-deps Ubuntu archive.
5. Making the additional hidden justfile reader visible preserves coverage and should stay.
6. Updating the Python plan-validation mirror earlier than planned kept live consumers working; the phase is immaterial.
7. Keeping the independent Cargo capability gap on a reused checks-only cell correctly describes the uncovered Cargo half.
8. The initial non-reusable merged reader/maintenance cell policy was superseded after evidence binding was implemented. Keep the binding requirements; repair hosted proof production under R1-F2.
9. Determining reader coverage from whether existing L1 cells actually run Cargo tests preserves required document readers.
10. Deferring documentation until Phase 3 was temporary; the pages were updated.
11. Deferring hosted routing until Phase 2 was temporary; companion-only routing is now present.
12. Per-cell report directories and identities derived from the exact plan record avoid collisions and bind the invocation. Keep them.
13. Raising both plain and reporting generations to 12/13 is consistent with the two existing routes and historical readers.
14. Marking maintenance L1 cells reusable is the intended outcome. The active-mode path does not yet fulfill it; R1-F2 supplies the reader and proof repair.
15. Omitting hosted Bash attempt proofs leaves an incompatible verifier contract, in addition to the reporting-reader gap. Repair R1-F2 within the existing evidence system rather than asking the author to choose a weaker trust rule.
16. Running maintenance checks in every plan-driven local run, including dirty previews, provides useful feedback. Dirty previews remain non-publishable.
17. Removing unconditional CI self-test work follows the spec's selection goal. The two intentionally local-only suites retain the explicit `just test-ci-local-only` route.
18. Failed-`df` fallback, decimal floor parsing, overflow bounds, and rejecting unparseable free-space figures are reasonable script corrections authorized by the spec. The log-line assertions are inexpensive to maintain.
19. Recognizing the existing archive-path guard by name for nextest provisioning is a bounded internal choice; a general capability field is unnecessary for this change.
20. Status-before-completion can leave a PASS command result alongside an unproven completion. I reproduced this for companion-only and mixed L1 cells: the audit prominently reports the unproven execution and blocks the verdict. Given that existing distinction and the absence of a merge bypass, do not add a separate repair cycle solely for this display choice.
21. The earlier claim that Rust result validation was weaker than Python was already corrected. It is not an outstanding decision.
22. Version-2 coverage certification and content-based maintenance component identities prevent an older ordinary pass from silently proving new checks. Keep them.
23. Updating version-sensitive documentation before the main documentation phase kept drift checks meaningful.
24. Preserving historical Python capture bytes while updating current pre-push control plans preserves the purpose of both fixture sets.
25. Keeping replay tooling and saved inventories makes the before/after comparison reproducible without depending on the historical PR remaining open.
26. Correcting the adjacent retired-nightly wording to describe post-merge coverage resolves documentation drift and should stay.

Additional choices recorded in the body are also informational: strict case/count records and atomic writes, restricting nested proof members to the designated case files, maintenance-aware promotion identities, and preserving ordinary coverage digests while tracking maintenance separately are appropriate internal contract choices.

Remaining work mentioned by the implementer was assessed as follows:

- Whole-binary reader narrowing is not required: those consumers really execute the complete justfile.
- A separate Bash proof branch was deferred; that is required repair R1-F2, not work to push into another spec.
- General nextest capability metadata and status-step reordering are unnecessary for the bounded behavior here.
- Direct arithmetic on the incremental override and termination on a failed `du` were left as existing behavior. The spec requires failed free-space-query fallback, which is covered; it does not require a new arithmetic grammar or best-effort continuation after unreadable size data.
- `CDPATH` contamination was left as found, but the direct deletion reproduction makes it R1-F1.
- Non-Rust runner retirement has the requested handoff inventory and remains the successor's scope.
- Actionlint was unavailable; the recorded YAML, shell, and workflow-contract checks are useful substitutes, without claiming actionlint ran.
- Missing `semver` prevents the distribution Python suite from importing on this host. That untouched suite is not a finding about this change; its incorrectly green record was corrected.
- Cross-OS publication evidence remains CI's responsibility. No new cross-OS proof is required for this review's readiness decision.
- Temporary deferrals between implementation phases are closed. The accidentally included opt-in `slow_` archive test was not an L1 run and does not establish an L1 timeout finding.

## Verification and requirement coverage

All behavior in this specification concerns planning, shell/filesystem effects, and machine-readable reports. Level 1 in-process and isolated subprocess checks are the appropriate boundary. The spec makes no terminal-rendering or keyboard-input promise requiring Level 2 or Level 3.

| Requirement | Evidence reviewed or run | Result |
| --- | --- | --- |
| Focused sweep selection, conservative Rust/CI counterexamples, mixed union, readers, deletion/rename, full/release modes | `just test maintenance` in ci-planner: 28 passed, none at or above 5 s | Pass for valid registrations; R1-F3 covers invalid claims |
| Sweep policy and isolated execution | Actual planned companion runner on macOS: 14 cases passed; individual cases 0.240–1.990 s, total 7.759 s | Pass; R1-F1 adds the uncovered ambient-shell safety case |
| Case recording, malformed inputs, identity binding, wrong-host rejection, lookup, mixed aggregation, hosted emission | `just test maintenance_evidence` in evidence-client: 23 passed, none at or above 5 s | Passing tests; active-generation handoff gap is R1-F2 |
| Python maintenance generation/result validation, completion, hosted emission | 32 focused tests passed in 2.073 s; companion runner's separate 20 tests passed in 0.731 s | Pass |
| Broader completion/schema/hosted Python checks | 403 tests passed in the initial 404-test invocation; one module failed to import because I initially invoked it from the wrong directory | Corrected invocation of the companion suite passed all 20 tests; the invocation error is not a product defect |
| Missing reports reach the audit verdict | Public rollup fixture exercised companion-only and mixed cells with and without case report/completion | Missing proof blocks verdict; complete controls clear |
| Before/after example and justified test expansion | Saved inventory, baseline/replay plans, and implementation log's expected-versus-observed identities | Recorded: 5 cells/4 builds becomes 5 cells/3 builds; sweep alone builds none; 137 repo-deps reader tests and 116 test-toolkit tests are explained |
| Timing and documentation | One-host sample and current ownership, result, schema, and registration pages | Present; no extra benchmark or hosted full-scope run needed |

Diagnostic review tests temporarily extended the existing declared L1 modules to use their real fixtures and public APIs. They intentionally emitted observations through a failing diagnostic assertion; these were not passing product tests. The temporary additions were restored afterward. Initial diagnostic setup mistakes were corrected before drawing conclusions. No implementation repair, formatting pass, commit, or push was performed.

### Input robustness matrix

The applicable configuration inputs are the maintenance plan attachment, ownership claims, staged case listing/results, and coverage-component documents. The default is a located refusal for invalid required values, with no proof publication; missing result artifacts leave the cell unproved. Exceptions are limited to contracts already defined by the code: an absent optional maintenance attachment means ordinary work, lint has an explicitly empty case list and no test counts, omitted historical component data uses historical whole-cell coverage, and absent ownership claims currently expose R1-F3.

The field checks were traced through the Rust public plan/result/certification readers and Python completion/runner entry points, using their existing positive fixtures and malformed-field tests. R1-F2 identifies a valid-shape rejection in the second reporting reader: its mode, profile, companion-only marker, and Cargo-gap fields were not updated together. They cover absent/null/wrong-container values, invalid collection elements, empty required collections, missing/extra cases, invalid outcomes, negative or wrong-type durations, and inconsistent counts. Coverage-component tests also exercise invalid component maps and historical/current certification shapes. Strict JSON loaders reject duplicate keys and trailing content; JSON is the format these new result files use. There is no newly introduced YAML/JSON5/JSONL loader needing a separate format matrix.

The smell search covered `serde(default)`, `Option`, `filter_map`, `unwrap_or_default`, and `.ok()` in the changed maintenance and component readers. The collection fallbacks inspected either implement an explicit absence contract or follow shape validation. No realistic permissive-coercion defect was established. R1-F3 instead identifies the complete ownership-validation row: valid, unclaimed, wrong-owner, and multiple-owner cases, including the separate validator's correct results.

## Implementation record corrections

The implementation log's frontmatter marked the broad Python discovery run `passed` even though its evidence reported a distribution import error. I changed that outcome to `failed` and added a dated note after directly reproducing `ModuleNotFoundError: No module named 'semver'` with `python3 -m unittest test_distribution` from `scripts/ci`. This correction is not a finding or a human-review item.

I also corrected the implementation decision claiming that active-mode reuse could rely on the Bash-only observation alone. Actual version-13 plans fail in the reporting reader, and the later verifier requires the omitted attempt proof. The log now records those facts and the shipped-CLI verification. The code defect remains R1-F2; correcting its historical description is not an additional finding.
