---
$schema: feature-review.yaml
ready: false
findings:
  - 'R19-F1 (high): Worktree capture ignores files recreated in sparse checkouts'
  - 'R18-F1 (low): The worktree identity formula omits the sparse checkout fallback'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T19:50:21-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-19.md
previous: 2026-10-26-change-detection/review-18.md
next: 2026-10-26-change-detection/review-20.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
---

# Review 19 of Change Detection

The feature is **not production ready**. A tracked file recreated outside
the sparse checkout's selected directories can change on disk while
`change` reports an unchanged worktree. The previous repair correctly
documents Git's intent-to-add marker. Its worktree formula still needs
to explain the indexed entry used when a sparse path is absent.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R18-F1 — The published index identity formula omits the intent-to-add marker | R18-F1.1–R18-F1.6 | **partially fixed** | I checked all six repair-ledger rows. Independent hashes reproduce the index IDs and the materialized worktree ID. In a clean sparse checkout, the indexed blob is needed to reproduce the worktree ID for an absent path. [Repair ledger](log.md#implementation-of-review-findings-18) | Finish R18-F1.2 by documenting the sparse fallback and publish the corrected reference again. R19-F1 is the newly found runtime defect for present paths. |

| Required instance | Verification |
| --- | --- |
| R18-F1.1 — Index formula | In a scratch repository, `git ls-files --stage` gave the same path, mode, and object ID after `git add -N draft.md` and `git add draft.md`. I rebuilt the reported staged inventory IDs with biscuit-hash. The fourth element was needed only for the first ID. The reports showed zero rows and one new staged file, respectively. [Published formula](../../change-detection/docs/report.md#identity-generation-1) |
| R18-F1.2 — Worktree formula | I reproduced the ID in a full checkout using the shared index hash and rows for unchanged and changed paths. Excluding `out/keep.txt` with `git sparse-checkout set --cone --sparse-index src` removed it from disk and preserved the worktree ID. A row with the indexed blob reproduced the ID. A row with a null entry produced a different hash. [Worktree rows](../../change-detection/lib/src/capture.rs#L669), [report reference](../../change-detection/docs/report.md#identity-generation-1) |
| R18-F1.3 — Other identity formulas | I rebuilt the options hash, the supplied test-input facts hash, the empty and unborn index IDs, and the commit side ID for a branch and tag on the same commit. I also rebuilt the comparison ID with an absolute documentation declaration on both sides and the local repository ID from the normalized common Git directory. [Identity calculation in `change-detection`](../../change-detection/lib/src/capture/identity.rs) |
| R18-F1.4 — Installed caller skill | The installed `use-change-detection/report.md` contains the four-value index row, the full worktree row set, and the exact options JSON. It includes the same sparse omission as the canonical document. [Caller skill include](../../change-detection/docs/use-skills/use-change-detection/report.md) |
| R18-F1.5 — Identity comments | The index comment describes the marker. The worktree comment describes the per-path tuple and its byte order. Both match what the hash functions receive. [Index and worktree digest inputs](../../change-detection/lib/src/capture/identity.rs#L44) |
| R18-F1.6 — Public test | The declared Level 1 fixture ran in 0.208 seconds. It distinguishes intent-to-add from ordinary staging, includes an unchanged worktree path in its reconstruction, and checks the options and comparison hashes. The existing sparse fixture checks equality before and after configuring a sparse checkout. It does not reconstruct the absent row or edit an excluded path. [New identity test](../../change-detection/lib/tests/l1/capture.rs#L1147), [sparse control](../../change-detection/lib/tests/l1/capture.rs#L1247) |

Reviews 1–17 have no outstanding findings, and reviews 1–18 contain no
`Human rulings` sections. The spec's recorded rulings keep the report
advisory, use each captured side's manifests, and close automatic test
selection after the `insufficient-data` study. [Spec](spec.md),
[savings study](implementation-log.md#potential-savings-study-task-measure-potential-savings)

## Verification and spec coverage

On macOS, `just test` ran 847 Level 1 tests in 23.109 seconds of nextest
time. All passed, zero were skipped, and the longest took 3.422 seconds.
`just lint` passed for both crates. `just check-tier-coverage change-detection`
found zero stranded tests. The acceptance cases exercise Git state, the
public API, arguments, and output streams at Level 1. No acceptance
case depends on terminal input encoding or an interactive terminal display.

| User-facing requirement | Verification level and evidence |
| --- | --- |
| Compare staged, disk, or committed inputs and disclose failed capture | Level 1 creates actual Git indexes and trees, covers staged edits undone on disk, unborn and conflicted repositories, missing objects, and clean and dirty checkouts. It checks rename ambiguity, executable bits, symlinks, submodule pointers, and lossless paths. A materialized path marked to be skipped is the gap in R19-F1. [Capture fixtures](../../change-detection/lib/tests/l1/capture.rs) |
| Describe configuration and dependency changes with the owner on each side | Level 1 compares reordered keys, scalar types, arrays, literal dotted keys, changed membership, workspace inheritance, and lock resolutions. It checks direct and transitive Cargo effects and a cycle. [Analysis fixtures](../../change-detection/lib/tests/l1/analysis.rs), [unreadable manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs), [structured input fixtures](../../change-detection/lib/tests/l1/robustness.rs) |
| Identify Rust declarations and test candidates with explicit uncertainty | Level 1 covers duplicate names, mixed test and production code, changes outside declarations, placement and renames, and limits for macros, traits, and generated code. [Analysis fixtures](../../change-detection/lib/tests/l1/analysis.rs), [declaration spans](../../change-detection/lib/tests/l1/declaration_spans.rs), [test identity fixtures](../../change-detection/lib/tests/l1/test_identities.rs) |
| Match documentation declarations and preserve the existing Sniff result | Level 1 checks an unchanged guide, removed declarations, malformed entries beside valid ones, deletion of an input, and a changed manifest. The same fixture compares the existing Sniff projection. Header tests check the size boundary and all comparison modes. [Documentation fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [header fixtures](../../change-detection/lib/tests/l1/document_headers.rs) |
| Match supplied test-input facts and preserve existing CI decisions | Level 1 covers matching, missing, stale, unsupported, and incomplete facts, deleted inputs, shared readers, transclusions, and prompt exclusions. The Phase 3 planner and evidence checks apply to the advisory-only boundary. The public fact-binding probe below exposes the consequence of reusing a stale worktree ID. [Public API tests](../../change-detection/lib/tests/l1/analyze.rs#L162), [Phase 3 checks](implementation-log.md#final-verification) |
| Provide stable, redacted output, diagnostics, and exit codes | Level 1 validates schema and repeatable output, checks suppression of raw values, parser text and URL credentials, and distinguishes completed, partial, failed, and invalid arguments. [CLI fixtures](../../change-detection/cli/tests/l1/cli.rs), [loader output fixtures](../../change-detection/cli/tests/l1/loaders.rs) |

### Measurements

The review 18 repair changed documentation and added one test. The
capture, hashing, and parser paths used in earlier measurements are
unchanged by that repair. The new public reconstruction test took 0.208
seconds versus the repair's 0.223 seconds. The public tests that measure
the amount of Markdown header work also passed. [Repair measurements](log.md#implementation-of-review-findings-18),
[header work checks](../../change-detection/lib/tests/l1/document_headers.rs#L803)

I repeated the historical comparison with
`change repo --base '75c6281ee^' --head 75c6281ee --json`.
Both runs took 26.47 seconds and produced the same 1,077,345 bytes as
review 18, which took 25.94 seconds. The macOS peak footprint readings
were 418.2 and 398.9 MiB, compared with 375.8 MiB in review 18. Maximum
resident memory stayed within 1% of the baseline and retired
instructions within 0.1%. The measured analyzer code did not change in
the repair.
[Review 18 baseline](review-18.md#measurements)

## Input Robustness Matrix

Review 18 added no loader or field validator. The existing Level 1
matrix continues to check that invalid structured input retains the file
row and independently established facts, with a diagnostic located to
the affected input. TOML, JSON, and YAML have valid controls and
rejection cases for duplicate keys and trailing or malformed content.
The YAML cases distinguish empty collections and explicit null data,
exercise aliases and a second document, and cover fenced frontmatter
locations. The documentation list treats omission and an empty list as
zero entries, diagnoses explicit null and invalid elements, and keeps
valid siblings. The Cargo manifest and lockfile share the TOML loader
and exercise field defaults, invalid shapes, and unreadable regions
through the public report. The CLI fixtures verify wiring and redaction
with positive and malformed controls. [Plan matrix](plan.md#input-robustness-matrix),
[public tests](../../change-detection/lib/tests/l1/robustness.rs),
[CLI fixtures](../../change-detection/cli/tests/l1/loaders.rs)

## Unblocked Findings

### R19-F1 (high) — Worktree capture ignores files recreated in sparse checkouts

**Authority — spec.** The default comparison uses “current working-tree
bytes” and must “compare final on-disk bytes with `HEAD`.” In a two-directory
fixture with `out/settings.toml` tracked, I selected only `in` with
`git sparse-checkout set --cone --sparse-index in`, then recreated
`out/settings.toml` with `timeout = 20` instead of `timeout = 10`.
`change repo --json` completed with no file row, no diagnostic, and the
same worktree inventory ID. I also used `--no-sparse-index`, which keeps
individual entries in the index, and observed the same result. Git's own
`git diff --name-only`, run after the report, identified the path in both
checkouts. [Comparison inputs](spec.md#comparison-inputs),
[capture rules](plan.md#necessary-rules)

The defect class is substituting indexed content before observing whether
a tracked path has materialized on disk. The `change-detection` library's
worktree reader routes every index entry marked `skip-worktree` directly
to the indexed entry. Sniff sets that flag on each leaf expanded from a
sparse directory and also exposes the flag on individual index entries.
The skipped entries never reach the anchored disk observer, so the
substituted content affects both the file inventory and the analysis that
uses it. [Worktree reader](../../change-detection/lib/src/capture/worktree.rs#L162),
[Sniff index reader](../../sniff/lib/src/filesystem/git/comparison.rs#L314)

I replayed one edit at a time against unchanged full and sparse
checkouts. The report command ran before any Git status or diff check
that could refresh the index. The binary left the index bytes intact.
The configuration, source, Cargo, and documentation readers all use the
same captured snapshot. Their results below show the effect at each
decision that consumes it. [Analysis pipeline](../../change-detection/lib/src/lib.rs#L214)

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R19-F1.1 | Sniff index projection and worktree capture | Recreated the excluded TOML file with changed bytes. Used both individual skipped entries in a full index and leaves from a collapsed sparse directory. Also set the same flag with `git update-index --skip-worktree` in a full checkout. | All three produced a completed empty report. Git itself reported the two sparse-checkout edits and kept honoring the manually set flag in the full checkout. | The advisory worktree report reflects the present raw bytes. Git status is independent of the advisory contract. |
| R19-F1.2 | Worktree file rows and staging | Changed only one tracked path while the index still matched `HEAD`. | The full checkout produced `modified` with `unstaged: true`. The sparse report omitted the row. | Report the same path, entry, and staging flags in both layouts. |
| R19-F1.3 | Worktree modes, symlinks, and submodule pointers | Recreated one skipped file as executable, changed a skipped symlink's target, and initialized a skipped submodule directory at a different local commit. | The full checkout reported each edit. The sparse worktree used the index for all three and reported zero file rows. | Observe each present entry through the usual mode, no-follow symlink, or submodule pointer route. |
| R19-F1.4 | Generic configuration comparison | Changed `timeout` in TOML, JSON, and YAML in separate replays. | Each full checkout reported one key change. Every sparse checkout reported zero. | Report the structural change in each format. |
| R19-F1.5 | Cargo manifest and lockfile readers | Added a dependency to the recreated manifest, then separately changed a resolved version in the recreated lockfile. | The full checkout reported a dependency change for each edit. The sparse worktree reported neither. | Keep the manifest and resolution changes separate and report each from the captured disk input. |
| R19-F1.6 | Rust declarations and test placement | Changed the body of the existing Cargo library test `probe` in the recreated `out/src/lib.rs`. | The full checkout reported one declaration change and one test change. The sparse worktree reported neither. | Report the modified declaration and test in their established package and target. |
| R19-F1.7 | Cargo effects and declared test inputs | A materialized `in` package depended on `out` and declared `out/src/lib.rs` as a source input. Recreated the latter with the test edit. | The full checkout reported the reverse Cargo relationship and the declared input candidate. Both effects were absent in the sparse report. | Preserve both effects for the changed path and its captured owner. |
| R19-F1.8 | Documentation changed-path filter | An unchanged guide named `out/settings.toml` in its `blast_radius`. Recreated that settings file with one changed key. | The full checkout emitted an old-side and a new-side candidate. The sparse worktree emitted neither. | Match the unchanged guide to the captured changed path on both sides. |
| R19-F1.9 | Documentation header reader | Recreated a skipped guide and changed its declaration from `root.txt` to `another.txt`. Kept the same real edit to `root.txt` in both layouts. | The full checkout matched the old declaration only. The sparse worktree also matched it on the new side, using the old indexed header. | Keep the old-side match and use the recreated guide's new declaration for the new side. |
| R19-F1.10 | Worktree inventory and comparison identity | Compared the absent and recreated `out/settings.toml` with identical `HEAD` and index. | The full checkout changed the IDs after the edit. The sparse comparison kept the same IDs and appeared complete. | The newly captured bytes change the worktree inventory ID and the comparison ID. |
| R19-F1.11 | Supplied test-input fact binding | Passed a fact set keyed to the before-edit worktree ID for an `include_str!` reader of `out/settings.toml`. Then retried with the reported ID after the edit. | The full checkout rejected the old set as stale and produced the test-input effect with the fresh ID. The sparse report accepted the old ID and produced no effect with either request. | Reject the earlier ID as stale and bind the fresh facts to the recreated input. |
| R19-F1.12 | Sparse absent control | Kept the excluded path absent, without making any other edits. | Clean. No apparent deletion. The public sparse fixture also preserves the full checkout's identity when configuring a sparse checkout leaves the effective entries unchanged. | Keep the indexed entry as the fallback for absence. |
| R19-F1.13 | Staged and committed readers | Left the edited bytes on disk and ran `--staged` and an explicit comparison of the same commit. | Clean. Both remained empty with the same pinned inputs. | Both modes continue to read their requested Git sides. |
| R19-F1.14 | Capture failures | Set mode `000` on the recreated TOML file in the full checkout and each skipped layout. | The full checkout returned exit 1, `partial`, and a `capture_failed` diagnostic on `out/settings.toml`. The skipped layouts returned exit 0, `completed`, and no diagnostic. | A failed observation or read of a materialized skipped path uses the same scoped diagnostic and partial outcome. Index fallback is for verified absence. |

Send tracked paths through the existing anchored observation. Preserve
the indexed entry when a skipped path is absent. When a skipped path is
present, use its observed entry and the ordinary capture and staging rules.
This requires one capture correction. The analysis consumers already
behave correctly with the same bytes in the full-checkout control.
Extend the public sparse fixture with one recreated-file case for each
index layout and retain the clean absent control. Check that the edited
key, worktree ID, and rejection of pre-edit facts reach the public
report. Keep the present no-follow handling, missing-input diagnostics,
and pinned Git modes. [Anchored observation](../../change-detection/lib/src/capture/worktree.rs#L349),
[staging calculation](../../change-detection/lib/src/capture.rs#L786),
[public sparse fixture](../../change-detection/lib/tests/l1/capture.rs#L1247)

### R18-F1 (low) — The worktree identity formula omits the sparse checkout fallback

**Authority — defect.** The remaining part of this finding is the
worktree formula in R18-F1.2. The report reference describes the entry
as captured on disk or null for a deleted path. In the sparse-checkout
control, the absent `out/keep.txt` still contributed its indexed blob
with all staging flags false. Supplying null for the absent disk entry
gave a different hash. The intent-to-add marker and the reconstruction
for materialized paths are verified. [Report formula](../../change-detection/docs/report.md#identity-generation-1),
[indexed fallback](../../change-detection/lib/src/capture.rs#L582)

Document the fallback to the staged entry for an absent skipped path
and the expansion of sparse directory entries into leaf rows. An absent
path outside that fallback uses null when its compared entry is absent.
Use the existing clean sparse fixture to keep the description tied to a
supported checkout shape. Publish the caller skill after updating the
canonical reference. [Sniff index expansion](../../sniff/lib/src/filesystem/git/comparison.rs#L329),
[caller skill include](../../change-detection/docs/use-skills/use-change-detection/report.md)

## Blocked Findings

None.

## Recurrence

R19-F1 is a newly found sibling of review 12's R12-F1, where Git-backed
content could replace readable worktree bytes. The earlier sweep
examined what happens after a disk read when an index or commit blob is
missing or corrupt. The branch for skipped index entries should have
been included in that sweep because it bypasses the disk read entirely.
The remedy belongs at that branch and preserves the captured-byte
reuse verified in review 12. [Review 12 worktree finding](review-12.md#r12-f1-high-a-referenced-git-blob-can-replace-readable-worktree-module-bytes)

R18-F1.2 remains open from the review 18 ledger. It continues the
identity guidance class recorded in review 17's R17-F1 and review 16's
R16-F2. The worktree reconstruction sweep needed the sparse absent
control alongside its materialized example. The original intent-to-add
example passes. [Review 18 finding](review-18.md#r18-f1-low-the-published-index-identity-formula-omits-the-intent-to-add-marker),
[review 17 guidance finding](review-17.md#unblocked-findings),
[review 16 guidance finding](review-16.md#unblocked-findings)
