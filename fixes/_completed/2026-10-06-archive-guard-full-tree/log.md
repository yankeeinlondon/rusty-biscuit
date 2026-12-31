---
spec: /Volumes/coding/rusty-biscuit/fixes/2026-10-06-archive-guard-full-tree/spec.md
review: /Volumes/coding/rusty-biscuit/fixes/2026-10-06-archive-guard-full-tree/review-1.md
implementation_1: "2026-11-22T02:28:25-08:00"
---

# Review-to-Implement Log: Archive Guard Full Tree

## Implementation of Review Findings #1

> **started at:** 2026-11-22T02:28:25-08:00

- this implementation is attempting to implement _all_ of the review findings found in '/Volumes/coding/rusty-biscuit/fixes/2026-10-06-archive-guard-full-tree/review-1.md'
- this is iteration 1 of the review-to-implement cycle
- the earlier phase-by-phase implementation record is in `implementation-log.md` beside this file
- review `implemented` was already `false`; it stays `false` until the cycle closes

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1   | Windows JUnit staging test exceeds the L1 speed limit | fixed | Windows alone 4.017 → 3.091 s; Windows package runs 4.33–4.55 s (4 subagent runs) and 4.278 s in the final orchestrator run, 0 tests ≥ 5 s; macOS package run 0 ≥ 5 s |
| R1-F1.1 | Two-package success contract: within 5 s in the Windows package run | fixed | Real success chain kept; Windows final package run 4.278 s (`just cross-check test-toolkit --os windows`), alone 3.091 s; macOS alone 1.47–1.60 s, package run 1.83 s |
| R1-F1.2 | First-package failure contract: fast; later package still runs; both reports | clean | Windows package runs 3.36–3.64 s; macOS 0.73–1.36 s; later package and both reports still asserted |
| R1-F1.3 | Stage-directory/environment contract: fast; correct destination and environment | clean | Windows 0.72–0.90 s; macOS 0.20–0.34 s |
| R1-F1.4 | Cargo-metadata path contract: fast; correct derived paths | clean | Windows 1.25–1.52 s; macOS 0.27–0.45 s |
| R1-F1.5 | CI-profile report-path contract: fast; correct report path | clean | Windows 0.019–0.037 s; macOS 0.011–0.020 s |
| R1-F1.6 | Discovered: kache ran inside the fixture under Cygwin bash despite `RUSTC_WRAPPER=""`; fixture must disable the wrapper | fixed | Fixture writes `.cargo/config.toml` with empty wrappers; kache absent from the Windows process trace (11 starts before) |
| R1-F1.7 | Sweep: other process-spawning tests in test-toolkit (`test_run_duration_contracts`, `ci_workflow_contracts` `release_path_*`) | clean | Windows 0.47–1.32 s and 3.99–4.08 s; under 5 s; different class (Python drivers) |
| R1-F2   | Git prefilter omits tracked Rust file symlinks | fixed | Index mode filter (`ls-files -v -s`, `H` + `100644`/`100755` + stage 0) plus working-tree symlink check in `scan`/`raw_live_form_files`; mutation of either half fails a test; `just test` (tools) 571/571 |
| R1-F2.1 | `scan`: tracked `.rs` symlink to forbidden source reports the violation | fixed | `a_rust_file_symlink_is_read_whether_or_not_git_tracks_it` (unix): tracked symlink reported as a violation |
| R1-F2.2 | `raw_live_form_files`: tracked symlink's path is live | fixed | Same test: `raw_live_form_files` includes both tracked symlink paths |
| R1-F2.3 | `allowlist_problems`: tracked symlink to an accepted fallback keeps its exemption | fixed | Same test: `allowlist_problems` returns no problem for the tracked fallback symlink's exemption |
| R1-F2.4 | `scan`: tracked symlink to an accepted fallback stays clean | clean | Same test asserts the fallback symlink yields no violation |
| R1-F2.5 | Same symlinks untracked: detected / live / exemption accepted | clean | Same test asserts untracked symlinks: violation, live, exemption accepted |
| R1-F2.6 | Regular tracked forbidden source and safe-source control | clean | `the_git_prefilter_skips_only_clean_tracked_files_without_a_form`: tracked forbidden flagged; clean cleared and counted (`files_checked == 7`) |
| R1-F2.7 | Edited, untracked, assume-unchanged, skip-worktree regular files detected | fixed | Same test extended with assume-unchanged and an index-`120000` regular file (cross-platform via `--cacheinfo`); all detected; Windows run passes |
| R1-F2.8 | Helper and scanner comments no longer claim every cleared path is known clean | fixed | Doc comments on `files_git_clears`, `scan`, `raw_live_form_files`, new `eligible_files`, and sibling helpers corrected |
| R1-F2.S1 | Sibling: `files_without_tier_markers`/`tier_counts` prefilter in `ci_workflow_contracts.rs` | fixed | `the_tier_marker_prefilter_reads_what_git_did_not_grep`; `ci_workflow_contracts` 273/273; mutation fails |
| R1-F2.S2 | Sibling: darkmatter `clean_tracked_files_without_a_needle` cleared a regular file indexed as `120000` | fixed | Extended `the_git_prefilter_skips_only_clean_tracked_files_without_a_needle` (`link_mode.rs`); darkmatter `just test` 17269/17269 |
| R1-F2.S3 | Sibling candidate: `scripts/ci/evidence_retirement.py` `git grep` | clean | Absence audit over a commit object; it never clears a file from a read it skipped, so not this defect class |
| R1-F2.S4 | Sibling candidates: other `ls-files` users (`release_path.py`, `distribution.py`, worktree, sniff, `ci-local.just`, `ci-build-archive-tests.rs`) | clean | They list paths or read modes; none treats a negative search as content coverage |

### Progress

- starting the work on 'R1-F1: Windows JUnit staging test exceeds the L1 speed limit' at 02:29:09
        - defect class: an L1 contract test repeats expensive, cacheable process work (nested toolchain builds and recipe processes) per run, leaving too little margin under package-run contention
        - prior trim already landed in `ff18eecc1` (recipe reset as a dependency, deferred commit lookup, one fixture process removed); this cycle must find further redundant work
        - delegated to a foreground `rust-developer` subagent; it reports log items back to the orchestrator
        - subagent (`rust-developer`) report:
                - measured on `build-win` by timing each nested `just`/`cargo` process and tracing process starts (163 per fixture run: 42 bash, 13 cygpath, 14 env, 12 just, 11 kache); Cargo/nextest was about 1.25 s, the rest was recipe process starts
                - a shared prebuilt fixture was ruled out: only this test compiles the fixture and each CI run gets a new test binary, so it helps only repeat local runs; `rust-lld` gave no gain (0.47 vs 0.46 s)
                - discovered (R1-F1.6): Cygwin bash drops an empty `RUSTC_WRAPPER` when starting native programs, so kache ran for every fixture `rustc` on the rig; the fixture now writes `.cargo/config.toml` with empty `rustc-wrapper`/`rustc-workspace-wrapper` (about -0.16 s)
                - `just/devops.just` `_test`: prints the elapsed line itself instead of a nested `just _report_elapsed` (about -0.23 s); probes nextest once instead of twice in archive mode
                - `just/shell.just` `_test_run_scope` and the slow-test group exports: `${EPOCHSECONDS:-$(date +%s)}` and no plural-suffix subshells (about -0.1 s per run)
                - the test keeps the inherited `BISCUIT_RECIPE_BASH_BIN` (about -0.08 s)
                - Windows alone 4.017 s → 3.091 s; Windows package runs 4.334 / 4.554 / 4.396 / 4.413 s (was 5.277 s); 0 tests ≥ 5 s in each; rig CPU 6–11 % at start (not a loaded host)
                - macOS alone 1.47–1.60 s warm, 2.16 s cold; package run 1.83 s
                - passing after the change: Windows test-toolkit 457/457, macOS 571/571, `scripts.ci.test_ci_local` 127 OK, `just lint` OK
                - `os` skill: Cygwin empty-variable fact and recipe process-start cost added to `windows.md`, symptom row in `SKILL.md`
        - orchestrator check: inspected the `just/` diff; recipe output text, staging, and failure handling are unchanged; the success chain, its name, timeouts, and assertions are unchanged
- work completed for 'R1-F1: Windows JUnit staging test exceeds the L1 speed limit' at 03:18:16
- starting the work on 'R1-F2: Git prefilter omits tracked Rust file symlinks' at 03:18:16
        - defect class: a negative content-search result is treated as coverage for a filesystem entry whose bytes the search tool did not read
        - subagent (`rust-developer`) report:
                - confirmed on Git 2.54: `git grep` never searches an index `120000` entry, and does not match through a working-tree symlink the index lists as `100644` (unstaged typechange); both an index-mode filter and a working-tree type check are needed
                - `collect_rust_files` admits file symlinks, so the finding stands as reviewed
                - `files_git_clears` now makes one `git ls-files -z -v -s` call and clears only entries tagged `H`, mode `100644`/`100755`, stage 0
                - new private `eligible_files` pairs each path with the walk's own symlink flag (no extra stat); `scan` and `raw_live_form_files` read every symlink through `read_source`; public `collect_rust_files` signature unchanged
                - doc comments on `files_git_clears`, `scan`, `raw_live_form_files`, and `eligible_files` state the real contract
                - sibling sweep: `files_without_tier_markers`/`tier_counts` in `ci_workflow_contracts.rs` had the same defect (fixed, both checks, new test); darkmatter `clean_tracked_files_without_a_needle` cleared a regular working file the index lists as `120000` (fixed with the mode filter; its walk already skips symlinks; allowlist self-count 24 → 25); `evidence_retirement.py` is an absence audit over a commit, not a skip-reading prefilter (clean for this class); other `ls-files` users only list paths or read modes (clean)
                - symlink-specific tests are `#[cfg(unix)]` (Windows needs Developer Mode for file symlinks); the mode filter is covered on every OS by an index entry rewritten to `120000` with `--cacheinfo`
                - mutation checks: dropping either the mode filter or the symlink check fails a test, in the scanner and in both siblings
                - focused runs: `--lib -E 'test(archive_guard)'` 50/50; `archive_path_guard` 2/2; `ci_workflow_contracts` 273/273; darkmatter `current_root_migration_guard` 3/3; `just lint` (tools) OK; Windows-target clippy for test-toolkit clean
                - docs: `.github/ci/README.md` says symlinked `.rs` files are always read; `os` skill `windows.md` records the prefilter rule
        - orchestrator check: inspected the scanner diff; the filter, symlink handling, and corrected comments match the review's recommended repair
- work completed for 'R1-F2: Git prefilter omits tracked Rust file symlinks' at 03:30:22
- starting phase verification at 03:30:22
- phase verification (orchestrator, after both subagents finished, no subagent running):
        - `just test` in `tools/` (test-toolkit): 571 passed, 4 skipped; `🐢 L1 run recorded: 571 test(s), none at or above 5.0s`
        - `just lint` in `tools/`: exit 0
        - `just test` in `darkmatter/` (sibling R1-F2.S2 touched its L1 binary): 17269 passed, 10 skipped; none at or above 5.0 s (host load average 7–12 during the run)
        - `just lint` in `darkmatter/`: exit 0
        - `just archive-path-guard` in `tools/test-toolkit`: 2 passed; `mode=full-tree files-checked=6040 violations=9`; 0.479 s and 0.437 s
        - `just test-githooks` (root): exit 0, all passing
        - `just cross-check test-toolkit --os windows` on the final tree: 458 passed, 2 skipped, none at or above 5.0 s; `two_package_success_stages_one_report_per_package` 4.278 s; the new prefilter tests 0.654 s and 0.640 s; publication paused (the remote tree is the patched working tree, not this head), so this is local evidence only
        - `python3 -m unittest scripts.ci.test_ci_local` (run by the R1-F1 subagent after the recipe change): 127 OK

### Completion Report

- **outcome: complete**; elapsed 02:28:25 → 03:47 (about 1 h 19 min)
- parent findings: total 2 = fixed 2 + already fixed 0 + blocked 0 + unresolved 0 + disputed 0
- instance rows: 5 R1-F1 children (1 fixed, 4 clean) plus 2 discovered (1 fixed, 1 clean); 8 R1-F2 children (5 fixed, 3 clean) plus 4 sibling rows (2 fixed, 2 clean)
- verified repairs:
        - R1-F1: the real two-package success test went from 5.277 s to 4.278 s in the Windows package run (3.091 s alone) by removing recipe process work (nested `just _report_elapsed`, a duplicate nextest probe, `date`/plural-suffix subshells), disabling a host compile wrapper that Cygwin bash silently re-enabled in the fixture, and keeping the inherited recipe bash; the chain, its name, its timeouts, and its assertions are unchanged
                - margin under 5 s on Windows is about 0.5–0.7 s; no prebuilt fixture was added because only this test compiles the fixture and each CI run gets a fresh test binary
        - R1-F2: the Git prefilter clears only regular index entries (`H`, mode `100644`/`100755`, stage 0), and both scanner readers read every working-tree symlink; the same defect was fixed in the tier-marker prefilter (`ci_workflow_contracts.rs`) and in darkmatter's current-root migration guard
- open findings: none
- no human-review items added; no performance measurement was deferred
- changed files in this cycle:
        - R1-F1: `just/devops.just`, `just/shell.just`, `tools/test-toolkit/tests/junit_staging_contracts.rs`, `.claude/skills/os/windows.md`, `.claude/skills/os/SKILL.md`
        - R1-F2: `tools/test-toolkit/src/archive_guard.rs`, `tools/test-toolkit/tests/ci_workflow_contracts.rs`, `darkmatter/lib/tests/l1/current_root_migration_guard.rs`, `.github/ci/README.md`, `.claude/skills/os/windows.md`
        - records: this log and `review-1.md` frontmatter
