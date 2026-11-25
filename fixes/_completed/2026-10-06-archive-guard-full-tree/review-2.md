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
created: 2026-11-22T03:47:30-08:00
spec: 2026-10-06-archive-guard-full-tree/spec.md
implemented: false
description: A **fix** review of `2026-10-06-archive-guard-full-tree/spec.md`
fix: 2026-10-06-archive-guard-full-tree/review-2.md
previous: 2026-10-06-archive-guard-full-tree/review-1.md
---

# Review 2: Archive Guard Full Tree

The fix is production ready. Both previous findings are verified fixed, including
all instances listed in the repair ledger. No new findings or human decisions
remain. The accepted decisions in review 1, including using plan generations
10 and 11 rather than reusing generation 9, remain accepted.

## Previous Finding Verification

The required instances below come from review 1 and the repair log's Finding
Ledger. A clean control is included because it verifies that the repair preserves
the behavior it must protect. Evidence is from inspected code and the review's
own test runs, rather than the ledger's completion flags.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1: Windows JUnit staging speed | R1-F1.1–R1-F1.7 below | verified fixed | Windows package run: 458 passed, none at or above 5 s; the real success chain remains intact | Nothing |
| R1-F1.1: Two-package success | Real recipe, Cargo, nextest, two distinct staged reports | verified fixed | Windows package run 4.401 s; macOS package run 1.959 s. Assertions still check package identity, feature isolation, report contents, and manifest records | Nothing |
| R1-F1.2: First-package failure | Later package executes; both reports remain | verified fixed | Windows 3.267 s; macOS 1.223 s; failure and staging assertions retained | Nothing |
| R1-F1.3: Stage directory and environment | Destination and identity fields | verified fixed | Windows 0.734 s; macOS 0.261 s; contract assertions passed | Nothing |
| R1-F1.4: Metadata-derived paths | Staging without explicit paths | verified fixed | Windows 1.334 s; macOS 0.366 s; contract assertions passed | Nothing |
| R1-F1.5: CI-profile report path | Actual nextest configuration | verified fixed | Windows 0.024 s; macOS 0.011 s | Nothing |
| R1-F1.6: Fixture compile wrappers | Host cache cannot add fixture build work | verified fixed | Fixture writes empty Cargo build wrappers and clears inherited wrapper variables; Windows real-chain result above verifies the resulting runtime | Nothing |
| R1-F1.7: Other process-spawning contracts | Duration contracts and release-path workflow contracts | verified fixed | Included in both full test-toolkit runs; no test reached 5 s | Nothing |
| R1-F2: Git prefilter skips file symlinks | R1-F2.1–R1-F2.8 and R1-F2.S1–R1-F2.S4 below | verified fixed | Both index-mode filtering and working-tree symlink handling are present; public scan and exemption results are asserted | Nothing |
| R1-F2.1: Violation scan | Tracked Rust symlink to forbidden source | verified fixed | `a_rust_file_symlink_is_read_whether_or_not_git_tracks_it` reports the eligible symlink path; macOS 0.153 s | Nothing |
| R1-F2.2: Raw live-site scan | Same tracked symlink | verified fixed | Same fixture asserts the symlink path is in `raw_live_form_files` | Nothing |
| R1-F2.3: Exemption maintenance | Tracked symlink to accepted runtime-first fallback | verified fixed | Same fixture passes its raw live set to `allowlist_problems` and asserts no stale exemption | Nothing |
| R1-F2.4: Fallback acceptance | Tracked fallback symlink produces no violation | verified fixed | Same fixture's exact violation set excludes the accepted fallback | Nothing |
| R1-F2.5: Untracked controls | Forbidden and accepted-fallback symlinks | verified fixed | Same fixture asserts violation, raw live-site membership, and exemption retention | Nothing |
| R1-F2.6: Regular-file controls | Tracked forbidden source and safe source | verified fixed | `the_git_prefilter_skips_only_clean_tracked_files_without_a_form` asserts the clearance set, violations, raw live set, and checked count | Nothing |
| R1-F2.7: Other index states | Edited, untracked, assume-unchanged, skip-worktree, and regular file indexed as symlink | verified fixed | Same fixture detects all six unsafe paths; macOS 0.202 s, Windows 0.674 s | Nothing |
| R1-F2.8: Comments | Scanner, raw reader, traversal helper, and prefilter contracts | verified fixed | Comments now distinguish regular index entries from working-tree symlinks and require reading the latter | Nothing |
| R1-F2.S1: Tier-marker sibling | Index symlink, tracked symlink, regular-to-symlink type change, and untracked symlink | verified fixed | `the_tier_marker_prefilter_reads_what_git_did_not_grep` asserts the exact clearance set and resulting tier count; macOS 0.133 s; also selected on Windows | Nothing |
| R1-F2.S2: Darkmatter sibling | Regular working file indexed as symlink | verified fixed | `current_root_migration_guard::the_git_prefilter_skips_only_clean_tracked_files_without_a_needle` asserts clearance and final scan results; 0.171 s | Nothing |
| R1-F2.S3: Retirement audit control | Git search over a committed tree | verified fixed | `evidence_retirement.py` searches a named commit for forbidden references; no negative result exempts a working file from reading | Nothing |
| R1-F2.S4: Other Git-listing controls | Release/distribution, worktree, Sniff, local runner, archive contracts | verified fixed | Reviewed call sites list inventory or inspect index modes; they do not infer content coverage from a negative search | Nothing |

The repair also tests the opposite type change: a regular index entry replaced
by a working-tree symlink. The walk's symlink flag forces both scanner readers
to read it. Darkmatter's walk admits only regular directory entries, so that
shape cannot enter its prefilter consumer. Symlink creation tests run on Unix;
the index-mode fixture runs on Windows without requiring symlink privileges.
All new tests are compiled by existing test targets and selected at Level 1.

## Unblocked Findings

None.

## Blocked Findings

None.

## Spec coverage

| Requirement | Verification | Level and result |
| --- | --- | --- |
| Full eligible on-disk tree, exclusions, matcher, multiple violations, and filesystem errors | Reviewed mode-free scanner and traversal; scanner fixtures in full test-toolkit run | L1; passed |
| Positive checked count and rejection of an empty real-checkout scan | Driver still asserts `files_checked > 0`; review 1's empty-tree reproduction remains applicable; this review's real-checkout run checks 6,040 files | L1; passed |
| Raw exemption maintenance and runtime-first fallbacks | Public-result fixtures above and real-checkout maintenance driver | L1; passed |
| Unchanged selection, deletion triggers, no forced Linux, ordinary and guard-only cells | 36 Python selection, configuration-input, and cell tests; inspected selection and cell construction | L1; passed |
| Scope handoff removal and schema agreement | Targeted retired-name audit, generated contract comparison, current/historical generation tests and reader suites | L1; passed; remaining retired-name references are historical contracts or negative removal assertions |
| Both plan summaries reflect companions rather than scope | Renderer tests include presence, absence, prohibited execution, wrong environment/gate, and historical scope ignored | L1; passed |
| Required execution plan, guard-only work, companion failure propagation | Surviving workflow contracts in full test-toolkit runs; staged cleanup patch apply check | L1; passed |
| No timeout, retry, eligibility, or exemption relaxation | Inspected recipe and fixture diffs | Preserved |
| Real-terminal display or keyboard behavior | No requirement in this fix depends on terminal rendering or keyboard encoding | L2/L3 not required |

The Windows speed repair removes repeated availability probes and nested recipe
starts and uses Bash's built-in timestamp when available, retaining the older
Bash fallback. It preserves the real success test rather than substituting a
scripted result. The remaining margin below 5 seconds is modest, but the review's
full Windows package run independently meets the gate without a load exception.

The hosted Ubuntu companion's completion artifact remains normal CI evidence;
this review does not claim to have observed a hosted run. Local workflow contracts
verify required companion reporting and failure propagation. Cross-OS publication
is not a readiness condition of this review.

## Input robustness

Rust source scanning and the new index-output filtering do not add a configuration
loader. The changed plan readers and advisory renderer retain the invalid-input
policy checked in review 1: invalid current plans are refused; historical plans
are retained only where historical reads are supported. No repair reintroduces
scope parsing.

The renderer's companion-list validator is exercised through its public render
result: absent and empty lists mean no attachment; explicit null, wrong whole
field types, mixed or wholly invalid elements, and missing/null/wrong-type names
are refused. Empty or unrelated names select no guard. JSON duplicate recognized
fields and trailing content are refused. These tests share the same loader and
validator; no per-field or per-format process matrix is needed. The audit of
`serde(default)`, optional fields, `filter_map`, `.ok()`, and defaulting sites
found no newly permissive decision in the repair. The advisory renderer's absent
companion default remains the explicitly accepted compatibility behavior.

## Record accuracy

The earlier implementation record retains its dated corrections about the failed
Python discovery and the original Windows speed failure. The repair log correctly
describes the subsequent fixes; this review found no further false behavior claim
requiring an in-place correction. Earlier failures remain historical results,
not passing evidence.

## Verification runs

- `just test test-toolkit`: 571 passed, four skipped; no test at or above 5 s.
- `just cross-check test-toolkit --os windows`: archive verified; 458 passed,
  two skipped; no test at or above 5 s; command exited 0. Publication was paused
  and the patched tree was not published as evidence for HEAD.
- `just archive-path-guard`: two passed; violation scan 0.539 s, raw exemption
  maintenance 0.555 s; `mode=full-tree files-checked=6040 violations=9`.
- `just test current_root_migration_guard` in Darkmatter: three passed;
  no test at or above 5 s.
- The three focused Python archive-guard classes: 36 passed in 12.199 s.
- `python3 -m unittest test_schema test_release_path`: 222 passed in 0.057 s.
- `just check-tier-coverage tools`: zero stranded tests.
- Generated schema contract comparison and staged cleanup patch apply check:
  both passed.

`just test repo-deps evidence-client` ran 1,875 tests: 1,874 passed and one
failed, with two skipped and none at or above 5 s. The failure was the unrelated
feature-attribution test
`a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared`:
its nested `cargo metadata` received a compiler-version response but the host's
`kache` daemon then failed with “cannot read compiler process identity.” This
is not recorded as a passing package run. The follow-up control,
`RUSTC_WRAPPER='' RUSTC_WORKSPACE_WRAPPER='' just _test repo-deps a_forwarded_feature_what_if_matches_a_build_with_the_alignment_declared`,
passed the selected test in 2.035 s, below the speed limit. Disabling only the
host wrappers avoids the external daemon failure; no repository code was changed
for this control.

Broader Python discovery, hook checks, and lint results from review 1 and the
repair record were inspected, not represented as fresh runs here. No review
change alters executable code or adds tests.
