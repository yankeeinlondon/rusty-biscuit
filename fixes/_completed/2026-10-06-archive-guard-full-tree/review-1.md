---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): Windows JUnit staging test exceeds the L1 speed limit'
  - 'R1-F2 (medium): Git prefilter omits tracked Rust file symlinks'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: 2026-11-22T02:20:57-08:00
spec: 2026-10-06-archive-guard-full-tree/spec.md
implemented: true
description: A **fix** review of `2026-10-06-archive-guard-full-tree/spec.md`
fix: 2026-10-06-archive-guard-full-tree/review-1.md
log: /Volumes/coding/rusty-biscuit/fixes/2026-10-06-archive-guard-full-tree/log.md
implemented_by: claude/opus
next: 2026-10-06-archive-guard-full-tree/review-2.md
---

# Review 1: Archive Guard Full Tree

The fix is not production ready. The main simplification works, but a recorded
Windows test exceeds the required speed limit, and the scanner can miss a
forbidden path in a tracked Rust file symlink. Neither repair needs an author
decision. This is the first review; there are no earlier findings to reconcile.

## Implementation decisions (informational)

Two parallel readers inspected the spec and implementation log. The following
items need no human interruption:

- **Plan versions 10 and 11:** keep them. The starting code already used 8
  for ordinary plans and 9 for reporting plans. Advancing both preserves
  immutable version meanings while removing the scope field from both current
  writers. Reusing 9 for a different shape would be worse than the departure
  from the spec's assumed single 8-to-9 transition.
- **Historical shapes:** keep the retired member required in stored versions
  7–9, without interpreting its contents. This retains historical reads without
  resurrecting the scope emitter or scanner reader.
- **Coverage counting:** counting files cleared by a reliable content prefilter
  is consistent with measuring coverage. The symlink omission in R1-F2 must
  be fixed; it does not require abandoning the optimization.
- **Shared evidence reader:** retaining historical generations for stored
  evidence is reasonable. A malformed historical receipt can produce
  `scope-malformed` before the current-path check would produce `scope-schema`.
  This differs from the spec's version-first wording, but both outcomes refuse
  replay and require fresh planning. Public-API probes confirmed this for
  versions 7–9, with matching current-version behavior for 10–11. I am not
  requiring a second reader solely to change a corrupt old receipt's diagnosis.
- **Fresh-output guards:** reading historical version 9's stated guards and
  conservatively selecting producers for versions without reporting facts
  preserves the existing safety rule.
- **Rollup summary admission:** keep strict current-version loading shared
  with the audit. The implementation plan explicitly requested this, so it
  was not an unresolved implementer decision.
- **Display wording:** plain matching sentences on the Rust and jq surfaces
  are appropriate. If an executing attachment exists alongside a prohibited
  attachment, describing the scan as planned is accurate; individual cells
  still show their execution states.
- **Fixtures:** keep the historical version-9 plan control and current
  version-11 plan. Replacing the unused advisory fixture and recomputing its
  binding to the new plan is routine maintenance.
- **Staged retirement patch:** keep its compatibility repairs for intervening
  workflow, hook, build-facts, and local-runner changes. The spec explicitly
  requires refreshing that patch. Retirement and evidence activation were
  not applied to the session checkout. The disposable-clone rehearsal is
  verification, not a product change.
- **Existing local-runner fixture repair:** adding the missing
  `_stage_junit_reset` stand-in keeps the extracted recipe tests meaningful.
- **Recipe substitutions and phase order:** root package tests and scoped
  Clippy are appropriate where the area's recipes do not exist. Moving
  schema-related fixture and documentation updates earlier is harmless.
- **Deferred Windows test repair:** its pre-existing history does not exempt
  it from this review's speed requirement. R1-F1 recommends the repair;
  neither a scope ruling nor an author-only Windows flag is necessary.
- **Deferred Python import:** the default interpreter lacks dependencies.
  The reviewer ran the previously unimportable module successfully with
  temporary dependencies and corrected the inaccurate recorded outcome.
- **Deferred hosted observations:** Ubuntu's hosted file count, timings,
  companion status, and completion record remain unobserved because there
  was no push. Linux and WSL2 execution remains with normal CI. Cross-OS
  evidence is not a readiness finding under this review's closure rules.
- **Incomplete retirement rehearsal:** its planner suite was stopped after a
  ten-minute command limit. This is not passing evidence. The staged patch
  does not change the planner implementation; its actual activation remains
  outside this fix.

No decision passes the worth-the-author's-time test. The implementation log's
ten author-flagged entries are accounted for above.

## Findings

### R1-F1 (high): Windows JUnit staging test exceeds the L1 speed limit

**Authority — spec:** acceptance 4 requires the Windows test-toolkit cross-check
to pass. The review's “A Slow Test Is a Failing Test” rule explicitly includes
slow tests in recorded implementation runs, even in unchanged code. The log
records `two_package_success_stages_one_report_per_package` at **5.277 s** in
the Windows package run and **4.261 s** alone. No Windows load measurement
establishes the loaded-host exception; the Mac's load is irrelevant to it.

**Defect class:** an L1 contract test repeatedly builds and executes an entire
nested toolchain with insufficient margin for normal package-run contention.

In test-toolkit, the test at
[junit_staging_contracts.rs:386](../../tools/test-toolkit/tests/junit_staging_contracts.rs:386)
uses a realistic two-package workspace and the actual shared recipe, Cargo,
nextest, and report writer. Passing alone does not clear a slow package run
on a host not shown to be loaded. Its earlier 5.15–7.19 s history reinforces
that this is recurring cost, rather than evidence introduced by the guard.

The sweep covers every test in this contract binary. The implementation's
Windows full run reports this as its only test over 5 s; the reviewer's full
macOS run also executes all these tests with none over 5 s.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Two-package success contract | Real nested toolchain, package run | Windows 5.277 s; isolated 4.261 s | Within the speed limit in the package run |
| R1-F1.2 | First-package failure contract | Same recipe, scripted nextest failure | No slow Windows result recorded; paired subset 2.999 s | Fast; preserves later-package execution and both reports |
| R1-F1.3 | Stage-directory/environment contract | Direct staging helper | Clean in full recorded Windows run and reviewer macOS run | Fast; correct destination and environment |
| R1-F1.4 | Cargo-metadata path contract | Staging helper with derived paths | Clean in those full runs | Fast; correct derived paths |
| R1-F1.5 | CI-profile report-path contract | Real profile configuration | Clean in those full runs | Fast; correct report path |

**Recommended repair:** retain one real end-to-end success test, but move its
repeatable fixture compilation to a shared prebuilt fixture or remove redundant
process work in the shared recipe. Re-measure it alone and in the Windows
package run. Do not replace the real success chain with a fake, rename its
tier, relax its timeout, or clear it solely with the isolated measurement.
Use the narrowest optimization the measurement identifies; this does not
justify a broader CI redesign.

### R1-F2 (medium): Git prefilter omits tracked Rust file symlinks

**Authority — defect:** in test-toolkit's
[files_git_clears](../../tools/test-toolkit/src/archive_guard.rs:1160),
`git ls-files -v` admits tracked symlinks with the same `H` tag as regular
files, while `git grep` does not search through those symlinks. A plausible
shared-source layout, `source.rs -> source.txt`, is therefore counted as
checked but its Rust contents are never examined. This also conflicts with
the spec's requirement to retain full-tree traversal and exemption maintenance.
The helper predates this fix; the reviewed scanner and its callers retain it.

**Defect class:** a negative content-search result is treated as coverage for
a filesystem entry whose contents the search tool did not read.

**Reproduction:** create a temporary Git repository; write
`const ROOT: &str = env!("CARGO_MANIFEST_DIR");` into `source.txt`; create
`source.rs` as a relative symlink to it; stage the symlink. Call the public
`scan` and `raw_live_form_files` APIs. The result is
`files_checked: 1, violations: []` and an empty live-site set. Removing only
the index entry makes the same bytes produce one violation and the live site
`source.rs`. No commit, malformed source, or concurrent edit is needed.

The sweep followed the clearance set through both readers and into the
exemption decision. Probes linked the built test-toolkit library and called
its public APIs against temporary trees, without changing repository source.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | `scan` | Tracked `.rs` file symlink to forbidden source | One file checked, zero violations | Report the forbidden occurrence |
| R1-F2.2 | `raw_live_form_files` | Same tracked symlink | Empty live set | Include the symlink's eligible path |
| R1-F2.3 | `allowlist_problems` after the raw scan | Tracked symlink to a recognized runtime-first fallback, with a matching fixture exemption | Incorrect “no longer spells … must be deleted” problem | Keep the live exemption |
| R1-F2.4 | `scan` | Same recognized fallback | Zero violations | Clean: retain fallback acceptance |
| R1-F2.5 | Both readers and exemption decision | Same symlinks untracked | Unsafe occurrence detected; fallback retained as live; matching exemption accepted | Clean |
| R1-F2.6 | Both readers | Regular tracked forbidden source and safe-source control | Forbidden site found; safe file counted without a violation | Clean |
| R1-F2.7 | Both readers | Edited tracked, untracked, assume-unchanged, and skip-worktree regular files containing the forbidden form | All four sites detected | Clean |

The real-checkout violation driver filters only the violations returned by
`scan`, so it cannot recover the omitted occurrence. The exemption driver
passes the raw set to the same `allowlist_problems` API reproduced above,
so it inherits the false stale-exemption result.

**Recommended repair:** restrict the Git clearance set to regular tracked
files, using index mode information or the existing traversal's file type.
Read symlink files through the existing source-reading path. Add fixture
coverage for both the forbidden-source and accepted-fallback cases through
the public results. A new general escaping or path-protection layer is not
needed. Correct the helper and scanner comments that currently claim every
cleared path is known to contain no guarded form.

## Verification and coverage

| Requirement | Strongest evidence reviewed | Level and result |
| --- | --- | --- |
| Full eligible tree, multiple files, exclusions, failures, matcher | Scanner fixture tests plus the real-checkout guard recipe | L1; passes existing cases, with R1-F2 uncovered |
| Positive coverage and empty-tree rejection | Driver assertion, implementation's empty-tree binary run, reviewer full-tree run | L1; positive run checked 6,040 files and reported nine allowed occurrences |
| Raw exemption maintenance | Fixture tests and public-API probes | L1; R1-F2 exposes the tracked-symlink gap |
| Unchanged selection and guard-only/ordinary cells | 36 focused Python selection tests | L1; passed in 12.367 s |
| Plan schema, receipts, renderer, companion failure propagation | Python suites and Rust package suites, including workflow contracts | L1; see results below |
| Real terminal or keyboard behavior | No such requirement in this fix | No L2/L3 requirement |
| Hosted Ubuntu companion and completion | Workflow contracts and implementation record | Local structural proof; hosted observation pending normal CI |

- `just archive-path-guard`: two passed; maintenance 2.771 s, violation scan
  0.626 s. The summary was `mode=full-tree files-checked=6040 violations=9`.
- `just test test-toolkit`: 569 passed, four skipped; no test at or above 5 s.
- `just test repo-deps evidence-client`: 1,875 passed, two skipped with the
  default local-tools feature; no test at or above 5 s.
- `python3 -m unittest test_schema test_resolved_plan test_ci_local`:
  472 passed in 325.588 s.
- `test_distribution`: default interpreter reproduced the missing-`semver`
  import failure. With `semver` and `PyYAML` confined to a temporary directory,
  all 236 tests passed in 8.190 s. The default environment was not modified.
- The implementation records the broader Python, hook, lint, and Windows
  runs. Its failed Python discovery and Windows speed-gate classifications
  were corrected in place with a dated explanation. Cross-OS results were
  not rerun or represented as new review evidence.

### Input robustness

The scanner consumes Rust source rather than configuration, so the configuration
matrix does not apply to it. The changed plan readers do consume configuration.
Their default invalid-input outcome is an error rather than a runnable plan.
The advisory renderer intentionally accepts absent `companions` as empty for
older documents; explicit empty lists also mean no attachment.

The renderer's tests cover absent, null, wrong whole-field types, mixed and
wholly invalid elements, empty lists, invalid companion names, duplicate
companion fields/names, and trailing content through its public render result.
Schema and generation tests cover current and historical admission. Additional
public scope-validator probes used generations 7–11 with a valid control and
one edit to `plan.base`: absent, null, number, or empty string. Current 10/11
refuse all four invalid forms in both languages. Python rejects 7–9 as
`scope-schema` before their fields; Rust's historical validator reads valid
stored plans and rejects invalid fields as `scope-malformed`. The current
Rust admission step refuses replay of historical plans. The diagnostic-only
difference is recorded above and does not permit execution or publication.

## Record corrections

The implementation log now identifies the failed Python discovery and the
unresolved Windows speed gate accurately, with a dated verification note.
These corrections are not additional findings or human-review items.
