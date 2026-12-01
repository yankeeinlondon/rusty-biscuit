---
$schema: feature-review.yaml
ready: false
findings:
  - 'R20-F1 (high): The sparse worktree scan loses tracked paths, ignore rules, and submodule boundaries'
  - 'R20-F2 (high): Windows Level 1 tests exceed the five-second package-run budget'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T22:02:45-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: false
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-20.md
previous: 2026-10-26-change-detection/review-19.md
---

# Review 20 of Change Detection

The feature **needs further repair before production release**. The sparse worktree scan can
include ignored files and submodule contents or reject a valid tracked
edit because its disk spelling differs in case. The Windows package
runs also recorded Level 1 tests over the five-second budget.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R19-F1 — Worktree capture ignores files recreated in sparse checkouts | R19-F1.1–.14 and R19-F1.S1–.S4 | **verified fixed** | Both sparse layouts pass the public comparison against the full-checkout control. The by-hand flag, ambiguity, unreadable file, and Sniff untracked tests also passed. The details below cover every ledger row. [Repair ledger](log.md#implementation-of-review-findings-19) | None for the recorded shapes. R20-F1 covers regressions and a newly found sibling in the untracked scan used by the repair. |
| R18-F1 — The worktree identity formula omits the sparse checkout fallback | R18-F1.2 remained open. R18-F1.1 and .3–.6 were verified in review 19 | **verified fixed** | The public fixture now rebuilds the staged ID from the expanded leaves and the worktree ID using the indexed blob for an absent excluded path. The incorrect null row yields a different ID. The reference and installed caller skill both describe the fallback and leaf expansion. The intent-to-add reconstruction also passed. [Identity reference](../../change-detection/docs/report.md#identity-generation-1), [public fixture](../../change-detection/lib/tests/l1/capture.rs#L1247), [caller skill source](../../change-detection/docs/use-skills/use-change-detection/report.md) | None. |

| Required instance | Verification |
| --- | --- |
| R19-F1.1–.2 — Both sparse index layouts, a manually skipped file, and the worktree row | The two sparse fixtures distinguish expanded skipped leaves from a collapsed directory entry. Each reproduces the full report apart from the repository ID. The control asserts a modified row with the current blob and only `unstaged` set. The manually flagged file has the same row. [Public capture fixtures](../../change-detection/lib/tests/l1/capture.rs#L1400) |
| R19-F1.3 — Modes, targets of symlinks, and submodule pointers | On macOS the manually skipped executable and retargeted symlink both produce their expected entries. An absent submodule keeps its pointer, and an initialized submodule at a different commit produces a pointer change. [Public mode and link fixture](../../change-detection/lib/tests/l1/capture.rs#L1577) |
| R19-F1.4–.7 — Configuration, Cargo, Rust, and impact consumers | The full report asserts the TOML, JSON, and YAML `timeout` changes, separate manifest and lock dependency records, the `probe` declaration and test, a Cargo relationship, and a declared test-input candidate for the edited source file. The two sparse reports match it. [Full-checkout assertions](../../change-detection/lib/tests/l1/capture.rs#L1415) |
| R19-F1.8–.9 — Documentation consumers | The unchanged guide matches the changed TOML file on both sides. The edited guide matches the changed root file only on the old side. Both sparse reports reproduce the three asserted relationships. [Documentation assertions](../../change-detection/lib/tests/l1/capture.rs#L1490) |
| R19-F1.10–.11 — Identities and supplied test facts | Each sparse layout starts with the clean worktree ID and reports the same edited worktree and comparison IDs as the full checkout. Pre-edit facts are stale. Facts supplied for the current ID produce a test-input relationship. [Identity and fact assertions](../../change-detection/lib/tests/l1/capture.rs#L1504) |
| R19-F1.12–.13 — Absent paths and pinned modes | Absent sparse paths keep their indexed entries and the clean worktree and comparison IDs. After disk edits, staged and same-commit comparisons still return completed empty reports. [Public mode controls](../../change-detection/lib/tests/l1/capture.rs#L1527) |
| R19-F1.14 — Unreadable present skipped path | The Unix fixture verifies that a mode-`000` file gives `partial` with a `capture_failed` diagnostic on the new side when the process cannot open it. The macOS run exercised the unprivileged read case. [Public read-failure assertion](../../change-detection/lib/tests/l1/capture.rs#L1620) |
| R19-F1.S1 — Two tracked names that fold together | The two-name public fixture gives the expected ambiguity when one file exists and a completed empty report when both skipped paths are absent. Both actual tracked names are present in the index. The new single-name case in R20-F1 has a different cause. [Public ambiguity fixture](../../change-detection/lib/tests/l1/capture.rs#L1659) |
| R19-F1.S2 — Skipped path the host cannot materialize | The platform path validator rejects names that cannot be represented locally. The skip-worktree branch returns the indexed entry for these names, so it does not manufacture a deletion. [Worktree path validation and capture](../../change-detection/lib/src/capture/worktree.rs#L176) |
| R19-F1.S3 — A genuinely untracked file outside the selected directories | The Sniff test passes on a case-sensitive index lookup, and both Change Detection fixtures report the expected untracked leaf alongside the recreated tracked leaf. A CLI replay also found the ordinary new file in both sparse layouts. R20-F1 covers other information lost by the same walk. [Sniff fixture](../../sniff/lib/tests/l1/comparison.rs#L180) |
| R19-F1.S4 — Uninitialized submodule pointer and reuse of captured bytes | An uninitialized directory keeps the indexed pointer. A submodule with an initialized checkout reports its current commit. The worktree read still checks the captured hash before reusing Git-backed bytes, and the missing-object regressions pass. The untracked walk can separately enter an uninitialized submodule directory, as shown in R20-F1. [Pointer decision](../../change-detection/lib/src/capture.rs#L589), [worktree reader](../../change-detection/lib/src/capture/worktree.rs), [rename and object controls](../../change-detection/lib/tests/l1/rename_routing.rs) |

Reviews 1–17 have no outstanding findings. Reviews 1–19 contain no
`Human rulings` section. The spec records the author's decisions to keep
this feature advisory, read package manifests from each captured side,
and close automatic test selection after the `insufficient-data` study.
[Specification](spec.md), [study record](implementation-log.md#potential-savings-study-task-measure-potential-savings)

## Verification and spec coverage

On macOS, `just test` passed all 857 Change Detection Level 1 tests in
22.813 seconds of nextest time. Sniff passed 3,665 in 28.440 seconds with
35 skipped. The longest tests ran in 2.086 and 3.637 seconds respectively.
Lint passed and tier checks found zero stranded tests in both areas.
The Windows timing evidence is in R20-F2.

| User-facing requirement | Appropriate verification and result |
| --- | --- |
| Capture the intended Git or disk inputs and report unreadable ones | Level 1 public fixtures exercise staged edits undone on disk, unborn and conflicted repositories, absent or corrupt objects, clean and dirty checkouts, exact renames, executable modes, symlinks, submodule pointers, and lossless paths. The sparse walk regression uses the shipped CLI and a pinned Git index. [Capture fixtures](../../change-detection/lib/tests/l1/capture.rs), [mode and CLI fixtures](../../change-detection/cli/tests/l1/cli.rs) |
| Describe configuration and dependency changes with side-local ownership | Level 1 checks strict loaders, literal and nested keys, ordered arrays, changed membership, inherited and locked dependencies, and affected dependents including cycles. [Analysis fixtures](../../change-detection/lib/tests/l1/analysis.rs), [input fixtures](../../change-detection/lib/tests/l1/robustness.rs), [manifest-region tests](../../change-detection/lib/tests/l1/manifest_regions.rs) |
| Describe Rust declarations and identify test candidates with uncertainty | Level 1 checks duplicate names, mixed source and test code, edits outside declarations, placement and renames, and limits for macros, traits, and generated code. [Declaration spans](../../change-detection/lib/tests/l1/declaration_spans.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs), [analysis fixtures](../../change-detection/lib/tests/l1/analysis.rs) |
| Match documentation declarations on the appropriate side | Level 1 checks unchanged documents, removed declarations, malformed entries alongside valid ones, deleted inputs, changed manifests, bounded header reads, and compatibility with the older Sniff command. [Documentation fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [header fixtures](../../change-detection/lib/tests/l1/document_headers.rs) |
| Bind supplied test-input facts and preserve CI selection and reuse | Level 1 covers matching, missing, stale, unsupported, and incomplete facts, old and new paths, shared readers, transclusions, and prompt exclusions. The isolation checks in the implementation record establish the planner and evidence boundary. [Public fact fixtures](../../change-detection/lib/tests/l1/analyze.rs), [Phase 3 checks](implementation-log.md#final-verification) |
| Produce stable, redacted output with the right exit code | Level 1 invokes the shipped arguments and output streams. It checks schema validity, repeatability, redaction, exit status, and diagnostic location. The spec requires no interaction with a terminal emulator or the OS keyboard. [CLI tests](../../change-detection/cli/tests/l1/cli.rs), [loader CLI wiring](../../change-detection/cli/tests/l1/loaders.rs) |

### Measurements

I replayed the saved worktree benchmarks with the current development
binary and macOS `/usr/bin/time -l`. The nine header shapes ran both
with disk-only bytes and with blobs known to Git. The size series ran
with 24 and 48 tracked documents. Reports retained the same facts and
output byte counts as review 17. The unclosed LF fixture took 1.80 s of
user CPU and 53.0 MiB peak footprint versus 1.79 s and 52.9 MiB. The
short closed LF fixture took 1.55 s and 8.5 MiB versus 1.49 s and
7.1 MiB. The 48-guide 3.8 MiB series took 6.35 s and 10.2 MiB versus
6.09 s and 10.0 MiB. The closed-envelope module control took 0.06 s
user CPU in both runs. In interleaved repeats with the saved earlier
binary, the short closed fixture used 7.2–7.3 MiB before and
7.4–7.5 MiB now. The large tracked-guide series used 6.13–6.16 s
and 10.2 MiB before, and 6.12–6.24 s and 10.3 MiB now. [Prior worktree measurements](review-17.md#measurements),
[header work-count assertions](../../change-detection/lib/tests/l1/document_headers.rs#L746)

The historical commit comparison
`change repo --base '75c6281ee^' --head 75c6281ee --json` produced
the same 1,077,345 bytes. It took 25.78 s wall time and 414.3 MiB
peak footprint versus review 19's 26.47 s and 398.9–418.2 MiB.
Retired instructions and maximum resident memory each stayed within
1%. The split capture and rename fixtures stayed under budget in the
latest Windows package run, with maxima of 3.491 s and 4.761 s. The
remaining over-budget cases are measured in R20-F2.
[Historical baseline](review-19.md#measurements), [repair measurements](log.md#implementation-of-review-findings-19)

## Input Robustness Matrix

Review 19 changed which indexed paths are available to the worktree
scan. The Git index decoder, structured-input loaders, field
validators, and ignore grammar are unchanged. R20-F1 checks the
routing of ignore rules, including a missing worktree file with an
indexed copy and a present file that supersedes that copy. The
existing in-process matrix covers valid and invalid TOML, JSON, and
YAML documents, including duplicate keys, malformed trailing content,
and the documented YAML-specific shapes. It also checks the manifest
and lockfile validators and the frontmatter list's absent, empty,
null, and invalid-element cases. The CLI loader controls verify
location and redaction in rendered diagnostics.
[Plan matrix](plan.md#input-robustness-matrix), [public input fixtures](../../change-detection/lib/tests/l1/robustness.rs), [CLI fixture](../../change-detection/cli/tests/l1/loaders.rs)

## Unblocked Findings

### R20-F1 (high) — The sparse worktree scan loses tracked paths, ignore rules, and submodule boundaries

**Authority — spec.** The default comparison includes “nonignored
untracked paths.” The comparison rules say to “read neither the
symlink's destination nor the submodule's contents” and to “exclude
ignored untracked files and independent nested repositories from the
worktree scan.” In an ordinary sparse checkout with
`out/.gitignore` tracked and absent on disk, I created
`out/hidden.toml` and `out/visible.toml`. The indexed ignore file
names `hidden.toml`. The report added both files. Git listed only
`out/visible.toml`. [Comparison inputs](spec.md#comparison-inputs)

The defect class is removing entries from the directory walk that
also supply tracking, exclusion, and submodule decisions. The
`sniff` library's untracked reader removes the skipped entries
and collapsed sparse directories from its walk index. The final
exact-byte lookup can drop a known path from the result. By then
the walk has already chosen which rules to read and which directories
to enter, and the lookup misses another disk spelling of an indexed
path. The `change-detection` library then uses those untracked
results to build the worktree side. [Sniff's untracked walk](../../sniff/lib/src/filesystem/git/comparison.rs#L411),
[worktree inventory](../../change-detection/lib/src/capture.rs#L506)

I kept the tracked bytes fixed and changed one condition at a time.
I ran `change repo --json` before the Git comparison command so a
Git refresh could not change the index used by `change`. The
fixture with an uninitialized submodule leaves its Git pointer in
the parent index and has an ordinary file under the directory, with
no inner `.git`. The sparse case has the pointer in an excluded
directory. Git leaves it as an individual index entry in both
layouts. The case-spelling fixture has exactly one indexed name and
runs on a case-insensitive volume.

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R20-F1.1 | Sniff exclude stack | Keep the tracked `out/.gitignore` absent after excluding `out` and create one ignored and one visible TOML file. Run with each sparse index layout and with `core.ignorecase` true and false. Also set the flag by hand on an absent root `.gitignore` in a full checkout. | All five reports add both files. Git lists only the visible file. The older analyzer applied the rule with a full sparse index and case folding, and in the by-hand control. | Load the skipped ignore file from the pinned Git index and list only the visible file. |
| R20-F1.2 | Sniff ignore precedence and ordinary untracked traversal | Materialize that same ignore file with the opposite rule. Also put a new nested repository and an ordinary new leaf outside the selected paths. | Clean. The present rules hide the file they name. The visible ordinary leaf reaches the report. No child of the independent nested repository is present. | Preserve the present-file precedence, the ordinary untracked addition, and the independent repository boundary. |
| R20-F1.3 | Sniff submodule boundary and Change Detection pointer capture | Keep a file below an uninitialized `sub` directory and toggle `git update-index --skip-worktree sub`. Repeat with `out/sub` in both sparse checkout layouts. Initialize the submodule as a control. | The flagged uninitialized directory yields child file rows and no pointer change. The unflagged and older-analyzer controls omit the children. An initialized skipped submodule yields only its new pointer. | Omit submodule contents even with no inner checkout. Preserve the pinned pointer for an uninitialized directory and report the current pointer of an initialized checkout. |
| R20-F1.4 | Sniff tracked spelling and Change Detection ambiguity | Commit `Notes.toml`, put edited bytes under `notes.toml`, and toggle the skip-worktree flag. Repeat as index `out/Notes.toml` and disk `OUT/notes.toml` with each sparse index layout and a genuinely new sibling. | The skipped cases report two `path_ambiguous` diagnostics and exit 1. The ordinary file, executable, and symlink controls each report one modification under the Git spelling. All three give two diagnostics when marked skipped. A direct Sniff API replay puts the differently spelled files and link in its untracked leaves. The genuinely new sibling still appears in the sparse cases. | Keep the existing Git spelling for the one tracked path, capture the edited bytes, and report the genuine new sibling. |
| R20-F1.5 | Existing ambiguity and no-follow controls | Keep two independently tracked names that fold together, or recreate a skipped symlink with a retargeted destination. | Clean. Real two-name ambiguity is reported. The symlink is captured as an entry with its target text. [Public fixtures](../../change-detection/lib/tests/l1/capture.rs#L1577) | Continue reporting ambiguity for distinct tracked entries and never traverse a symlink. |
| R20-F1.6 | File rows, staging flags, and comparison identities | Compare the same submodule fixture with the flag off and on. Add only a Git-ignored TOML file for the ignore case. | An excluded child acquires an `added` row with `untracked: true` and changes the worktree inventory and comparison IDs. The case-spelling regression instead causes a partial result. | External and ignored content leaves those rows and IDs alone. The one tracked case-spelling edit yields the same complete result as its ordinary control. |
| R20-F1.7 | Configuration, Cargo ownership, and dependency effects | Put a configuration file, package manifest, lockfile, and a library inside the uninitialized skipped submodule. A parent workspace member refers to the inner package by path. | The leaked files yield key diffs, manifest and lock records, and a reverse Cargo relationship to the parent workspace member. | None of the submodule files enters the parent workspace's report. |
| R20-F1.8 | Rust declaration and test changes | The same inner library contains a public function and a test named `probe`. | Two declaration additions and one test addition. They vanish with the flag off. | No Rust analysis for submodule children. |
| R20-F1.9 | Markdown header reader and changed-path matching | Put a guide inside the submodule and an unchanged guide outside it. Both declare the leaked configuration path in `blast_radius`. | Both guides yield a relationship. The unflagged control produces none. | The inner guide and the leaked input are outside the parent comparison. |
| R20-F1.10 | Test-input binding and declared input candidates | Let the parent package declare the leaked Rust source as a test input. Separately, supply facts for the clean worktree and add only the ignored TOML file. | The declared source input produces a candidate for the submodule file. In both sparse layouts, the public API rejects the existing fact set as stale and accepts a new set that produces a test-input effect for the ignored TOML file. | The walk admits only eligible leaves, so the test-input consumers get the correct identity and changed paths without a separate filter. [Fact binding](../../change-detection/lib/src/lib.rs#L380) |
| R20-F1.11 | Staged and commit modes | Run the same-commit and staged comparisons with disk-only additions under the submodule or alternate spellings. | Clean. The pinned comparisons report no disk rows. [Public mode controls](../../change-detection/lib/tests/l1/capture.rs#L1553) | Keep both modes independent of the worktree walk. |
| R20-F1.12 | Sniff nested-repository projection of alternate-case tracked submodules | Initialize the checkout at disk spelling `notes.toml` for the sole index entry `Notes.toml`. Toggle its skip-worktree flag. | The Sniff API lists the skipped checkout as an independent nested repository. The unflagged scan omits it. Change Detection reports the submodule pointer change correctly in both cases because it does not consume that list. | Recognize both spellings as the tracked submodule in Sniff and keep the correct Change Detection pointer result. |

Change the traversal decision for physically present excluded
directories while keeping the index available for path lookup, ignore
rules, and submodule checks. For the collapsed form, reuse the pinned
leaf expansion when those decisions need leaf entries. Sniff can
use a directory-walk delegate for the sparse pruning case, keeping the normal rules for ignored directories, symlinks,
and submodules. Filtering emitted paths alone cannot restore a
missing ignore rule or stop the walk from entering a submodule.
Keep the repair at the shared walk and exercise the failing shapes
through its public result, with a Change Detection check for the
report row and identity. [Pinned index expansion](../../sniff/lib/src/filesystem/git/comparison.rs#L314),
[Sniff untracked tests](../../sniff/lib/tests/l1/comparison.rs#L142)

### R20-F2 (high) — Windows Level 1 tests exceed the five-second package-run budget

**Authority — defect.** In the recorded Windows Change Detection
package runs, 15 surviving Level 1 cases exceeded the five-second
test budget at least once. The latest package run recorded ten
between 5.269 and 8.171 s in 104.912 s of suite time. The assertions passed but the test gate
is red under the review's “A Slow Test Is a Failing Test” rule.
[Review 19 repair measurements](log.md#implementation-of-review-findings-19),
[repository test-speed guidance](../../.claude/skills/rust-testing/test-speed.md)

The defect class is Level 1 fixtures that repeat enough filesystem,
Git, and analysis work to exceed their budget when the package
runs in parallel. I checked all four recorded Windows package
runs and ran the affected cases serially from a scratch copy of the
same final Windows Level 1 test executable. The host has 12 logical
processors and its CPU samples were 8% before and 4% after that
isolated replay. The saved package logs contain no load reading
that establishes eligibility for the loaded-host allowance. The
serial readings identify the difference between individual and
package execution.

| Child ID | Site | Shape tested | Observed result (latest package / highest package / isolated) | Expected result |
| --- | --- | --- | --- | --- |
| R20-F2.1 | [`document_header_selected_prefix_is_reused_by_full_readers_and_the_matcher`](../../change-detection/lib/tests/l1/document_headers.rs#L845) | Five closed, open, alias, and rename cases across four capture modes. | 8.171 / 9.536 / 4.641 s | At most 5 s in the package run. |
| R20-F2.2 | [`document_header_copied_guides_are_parsed_once_and_scanned_to_the_fence`](../../change-detection/lib/tests/l1/document_headers.rs#L746) | Three fence shapes with one and six copies, across three comparisons. | 7.924 / 8.166 / 4.698 s | At most 5 s in the package run. |
| R20-F2.3 | [`cargo_identity_inherited_bad_definition_agrees_across_definition_consumer_and_membership`](../../change-detection/lib/tests/l1/cargo_identity.rs#L165) | Five invalid workspace dependency definitions with separate commit pairs. | 7.154 / 7.154 / 3.532 s | At most 5 s in the package run. |
| R20-F2.4 | [`document_header_fenced_markdown_module_declines_its_rust_placement_in_every_mode`](../../change-detection/lib/tests/l1/document_headers.rs#L982) | Four fence and body combinations and a Rust control across four capture modes. | 6.853 / 7.084 / 4.143 s | At most 5 s in the package run. |
| R20-F2.5 | [`root_interpretation_native_backslash_after_large_body_binds_platform_outcome`](../../change-detection/lib/tests/l1/root_interpretation.rs#L491) | Committed and worktree controls with a guide over the file limit. | 5.846 / 6.564 / 3.123 s | At most 5 s in the package run. |
| R20-F2.6 | [`reexport_direct_and_enclosing_gates_affect_only_their_leaves`](../../change-detection/lib/tests/l1/reexports.rs#L96) | Five conditional re-export forms, each with its own comparison. | 5.712 / 7.054 / 3.128 s | At most 5 s in the package run. |
| R20-F2.7 | [`document_header_large_rename_to_yaml`](../../change-detection/lib/tests/l1/document_headers.rs#L282) | Large guide renamed to YAML, in both directions across three modes. | 5.507 / 5.772 / 3.035 s | At most 5 s in the package run. |
| R20-F2.8 | [`document_header_pinned_module_size_controls_in_every_mode`](../../change-detection/lib/tests/l1/document_headers.rs#L700) | Two different content bounds across worktree, staged, and committed comparisons. | 5.420 / 5.559 / 2.740 s | At most 5 s in the package run. |
| R20-F2.9 | [`document_header_large_rename_to_text`](../../change-detection/lib/tests/l1/document_headers.rs#L282) | Large guide renamed to text, in both directions across three modes. | 5.411 / 5.411 / 2.989 s | At most 5 s in the package run. |
| R20-F2.10 | [`document_header_large_rename_to_toml`](../../change-detection/lib/tests/l1/document_headers.rs#L282) | Large guide renamed to TOML, in both directions across three modes. | 5.269 / 5.269 / 3.450 s | At most 5 s in the package run. |
| R20-F2.11 | [`cargo_multiline_inherited_default_features_uses_authored_key_and_value_span`](../../change-detection/lib/tests/l1/robustness.rs#L996) | Invalid inherited dependency flags and authored locations. | 4.796 / 6.298 / 2.775 s | At most 5 s in the package run. |
| R20-F2.12 | [`cargo_multiline_member_legacy_default_features_keeps_value_location_for_each_definition_shape`](../../change-detection/lib/tests/l1/robustness.rs#L1151) | Multiple definition shapes for the inherited member diagnostic. | 3.659 / 5.409 / 2.074 s | At most 5 s in the package run. |
| R20-F2.13 | [`rename_same_format_reuses_parse_and_diagnoses_malformed_duplicates`](../../change-detection/lib/tests/l1/rename_routing.rs#L237) | Several malformed rename and duplicate controls through the public report. | 4.434 / 5.137 / 2.654 s | At most 5 s in the package run. |
| R20-F2.14 | [`document_header_large_rename_to_rust`](../../change-detection/lib/tests/l1/document_headers.rs#L282) | Large guide renamed to Rust, in both directions across three modes. | 4.663 / 5.468 / 3.560 s | At most 5 s in the package run. |
| R20-F2.15 | [`document_header_large_rename_to_python`](../../change-detection/lib/tests/l1/document_headers.rs#L282) | Large guide renamed to Python, in both directions across three modes. | 4.747 / 5.437 / 3.521 s | At most 5 s in the package run. |
| R20-F2.16 | [Sparse capture fixture split](../../change-detection/lib/tests/l1/capture.rs#L1518) | The two sparse layouts and the ordinary control now run separately. | Clean. The longest takes 3.491 s in the latest Windows package run, down from 5.858 s for the combined test. | Preserve all three witnesses and the timing improvement. |
| R20-F2.17 | [Rename fixture split](../../change-detection/lib/tests/l1/rename_routing.rs) | Five rename cases and a case-table guard replace one combined test. | Clean. The longest takes 4.761 s in the latest Windows package run. The combined test reached 27.529 s in the previous runs. | Preserve every rename shape, mode, and guard without restoring the combined runtime. |
| R20-F2.18 | [Other large Markdown rename controls](../../change-detection/lib/tests/l1/document_headers.rs#L282) | Renames to a disabled suffix, JSON, a Cargo manifest, and a Cargo lockfile. | Clean in the recorded package runs. The latest timings were 4.500–4.831 s. | Preserve the existing outcomes and keep the cases within budget. |

Start with the large multi-case fixtures. Use the same named-case
pattern as the preceding rename repair and keep the case-table
guards. In tests that already have one case per name, reduce Git
process setup or reuse an immutable starting fixture where the
assertions allow it. The size-sensitive tests still need content
on both sides of the bounds they assert. Check the affected cases
alone and in the full Windows package run so the repair addresses
shared resource contention as well as the cost of a single case.

## Blocked Findings

None. Both repairs fit the existing comparison and test contracts.

## Recurrence

- **R20-F1** is a sibling of review 19's R19-F1 and review 12's
  R12-F1, which both concern how captured Git state and disk state
  are combined. The untracked-walk repair for R19-F1.S3 regressed
  the uninitialized submodule boundary, alternate-case recognition,
  and ignore fallback with a full sparse index. The collapsed
  index's missing ignore fallback is a previously missed sibling
  that also reproduces with the older binary. The earlier sweep
  checked that an ordinary untracked leaf became visible and that
  the indexed pointer still worked. It needed the path classifier,
  exclusion inputs, and recursion boundaries affected by removing
  index entries. Preserve the working sparse traversal and narrow
  the adjustment to the pruning decision. [Review 19 finding](review-19.md#r19-f1-high--worktree-capture-ignores-files-recreated-in-sparse-checkouts),
  [review 12 finding](review-12.md#r12-f1-high-a-referenced-git-blob-can-replace-readable-worktree-module-bytes)
- **R20-F2** carries the timing failures already recorded by the
  review 19 implementer. Earlier reviews did not list a finding
  in this class. The sparse and rename splits from that repair are
  verified controls. [Review 19 repair log](log.md#implementation-of-review-findings-19)
