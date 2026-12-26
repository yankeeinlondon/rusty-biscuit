---
$schema: feature-review.yaml
ready: false
findings:
  - 'R18-F1 (low): The published index identity formula omits the intent-to-add marker'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T19:17:29-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-18.md
previous: 2026-10-26-change-detection/review-17.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
next: 2026-10-26-change-detection/review-19.md
---

# Review 18 of Change Detection

The review 17 repair is verified. Supplied test-input facts bind by the
inventory ID in the report, including when a branch and tag resolve to
the same commit. One new documentation finding keeps the feature from
readiness. The published formula for the index's inventory ID omits the
marker Git's intent-to-add workflow contributes to that calculation.

## Previous Finding Verification

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R17-F1 — Test-input guidance conflates identical file content with matching inventory IDs | R17-F1.1–R17-F1.6 | **verified fixed** | Compared every repair-ledger row with the source or installed guide and ran both public API controls through the declared Level 1 target. The six checks are listed below. [Repair ledger](log.md#implementation-of-review-findings-17) | None for the fact-matching guidance. R18-F1 concerns a separate formula in the report reference. |

| Required instance | Verification |
| --- | --- |
| R17-F1.1 — Library overview | It describes matching reported IDs, gives the branch and tag as the shared-ID example, and distinguishes the empty child commit and clean local comparisons. [Library overview](../../change-detection/docs/overview.md#using-the-library) |
| R17-F1.2 — Caller skill | I read the canonical source and the installed `use-change-detection/SKILL.md`. Both give the same rule and examples. The published report reference linked from the skill has the separate omission in R18-F1. [Caller skill](../../change-detection/docs/use-skills/use-change-detection/SKILL.md) |
| R17-F1.3 — Matching loop and comment | The comment describes matching all sides with that ID. The implementation checks both side IDs before reporting a supplied set as stale. [Library fact matching](../../change-detection/lib/src/impact.rs#L185) |
| R17-F1.4 — Public Rust API docs | The public types in `change-detection` describe the same rule. `SideTestInputFacts` names the matching identity explicitly and distinguishes separate commits with one tree. `TestInputFacts` and `AnalysisRequest::test_input_facts` agree. [Public API types](../../change-detection/lib/src/lib.rs#L42) |
| R17-F1.5 — Other explanations of facts shared by both sides | I checked the README, report reference, CLI guide, repo skill, and source for claims about when one set applies to both sides. The report's relationship entry binds facts to the exact side, and its commit-side formula includes both the commit and tree. The CLI's both-sides limit describes what happens when no facts are provided. [Report identities](../../change-detection/docs/report.md#identity-generation-1), [report relationships](../../change-detection/docs/report.md#relationships) |
| R17-F1.6 — Public regression tests | The empty child commit shared the base tree and had a different ID. The empty commit comparison, clean staged comparison, and clean worktree comparison each had zero changed files, a new-side missing limit with only the old ID, and no test-input limit with both IDs. The branch-and-tag control still accepted one set for both sides. [Public API fixtures](../../change-detection/lib/tests/l1/analyze.rs#L230) |

Reviews 1–16 have no findings left to carry and none of reviews 1–17 has
a `Human rulings` section. The spec's rulings use captured manifests for
advisory analysis and close automatic test selection after the recorded
`insufficient-data` study. [Spec](spec.md), [study record](implementation-log.md#potential-savings-study-task-measure-potential-savings), [review 17](review-17.md#previous-finding-verification)

## Verification and spec coverage

On macOS, `just test` in `change-detection/` ran 846 Level 1 tests in
23.275 seconds of nextest time. All passed, with zero skipped. The longest
took 3.410 seconds. `just lint` passed in both crates and `just
check-tier-coverage change-detection` found zero stranded tests. The CLI
behavior in scope uses arguments, files, and output streams, which the
Level 1 fixtures exercise directly. [Library test target](../../change-detection/lib/Cargo.toml), [CLI test target](../../change-detection/cli/Cargo.toml)

| User-facing requirement | Verification level and evidence |
| --- | --- |
| Compare the requested Git sides and report capture failures | Level 1 fixtures verify staged bytes differing from disk, an undone staged edit, unborn and conflicted repositories, missing or corrupt objects, and clean and dirty checkouts producing identical committed reports. They also cover unique and ambiguous renames, executable modes, symlinks, submodule pointers, and lossless Git paths. [Capture fixtures](../../change-detection/lib/tests/l1/capture.rs) |
| Report configuration and Cargo changes, with side-local ownership | Level 1 public fixtures verify literal keys, scalar types and array order, workspace membership changing across revisions and outside the index, inherited dependency declarations, lockfile resolutions, and reverse Cargo effects through cycles. [Analysis fixtures](../../change-detection/lib/tests/l1/analysis.rs), [manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs), [structured input fixtures](../../change-detection/lib/tests/l1/robustness.rs) |
| Describe Rust declarations, test candidates, and the limits of static analysis | Level 1 public fixtures cover duplicate names, edits outside extracted declarations, mixed source and test roles, side-local test placements, and uncertainty from macros, traits, and generated code. [Analysis fixtures](../../change-detection/lib/tests/l1/analysis.rs), [declaration spans](../../change-detection/lib/tests/l1/declaration_spans.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs) |
| Explain documentation candidates and keep the existing Sniff result | Level 1 verifies an unchanged guide, removed declarations, malformed entries beside valid ones, a deleted input, a changed manifest, and the existing Sniff result on the same fixture. Header tests also cover oversized and malformed metadata and worktree, staged, and committed inputs. [Documentation fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [header fixtures](../../change-detection/lib/tests/l1/document_headers.rs) |
| Apply supplied test-input facts while preserving ordinary CI decisions | Level 1 exercises matching, absent, stale, unsupported, and incomplete facts, deleted inputs, helper scope, transclusions, and the internal prompt exclusions. Planner selection and evidence verification retain the recorded Phase 3 checks. [Fact fixtures](../../change-detection/lib/tests/l1/analyze.rs#L162), [structured input fixtures](../../change-detection/lib/tests/l1/robustness.rs), [Phase 3 checks](implementation-log.md#final-verification) |
| Produce a stable, redacted report with distinct outcomes and exit codes | Level 1 fixture and CLI runs cover repeatable JSON, schema validation, redacted values and URL credentials, separated output streams, and distinct failed, partial, and completed results. The direct index identity probe found the documentation discrepancy in R18-F1. [Library fixtures](../../change-detection/lib/tests/l1/analyze.rs), [CLI fixtures](../../change-detection/cli/tests/l1/cli.rs), [loader output fixtures](../../change-detection/cli/tests/l1/loaders.rs) |

### Measurements

The review 17 repair changed guidance, comments, and one test. The
two public fact-matching controls took 0.204 and 0.264 seconds in the
area run, and the header-sharing fixtures still verified how many bytes
were examined. I also repeated the recorded historical comparison with
`change repo --base '75c6281ee^' --head 75c6281ee --json`. It took 25.94
seconds and peaked at 375.8 MiB, versus 25.28 seconds and 377.2 MiB in
review 17. The 1,077,345-byte report matched byte for byte. [Prior measurements](review-17.md#measurements), [header-sharing fixtures](../../change-detection/lib/tests/l1/document_headers.rs)

## Input Robustness Matrix

This repair introduced no file loader or field validator. I checked the
existing public cases against the feature's input rules. Invalid input
leaves a scoped diagnostic and retains findings established elsewhere.
A Markdown header that remains undecided at the documented boundary gets
the size limit. [Plan matrix](plan.md#input-robustness-matrix), [public robustness tests](../../change-detection/lib/tests/l1/robustness.rs)

| Loader or field decision | Verified controls and exceptions |
| --- | --- |
| Native TOML, JSON, and YAML | Each loader has a valid control and rejection cases for duplicate keys and trailing or malformed content. YAML also has public cases for a second document, tags, unsupported keys, and valid aliases. Valid scalar nulls and empty collections in JSON and YAML retain their distinct shapes. [Public robustness tests](../../change-detection/lib/tests/l1/robustness.rs), [CLI controls](../../change-detection/cli/tests/l1/loaders.rs#L233) |
| Fenced YAML and documentation fields | The fenced loader has valid and invalid document controls. Missing `blast_radius` and an explicit empty list yield no targets. Null, an invalid field shape, and invalid list elements are diagnosed. A valid element beside an invalid one can still match. A bad `kind` leaves independently valid effects intact. The header tests distinguish an incomplete final character at end of file from a cut at the window boundary. [Public robustness tests](../../change-detection/lib/tests/l1/robustness.rs#L278), [header fixtures](../../change-detection/lib/tests/l1/document_headers.rs) |
| Cargo manifests and lockfiles | They share the TOML loader. Public fixtures exercise omitted defaults, explicit empty collections, invalid scalars and containers, mixed and fully invalid lists, and independent results when a manifest region or lock record cannot establish a fact. [Cargo field cases](../../change-detection/lib/tests/l1/robustness.rs), [manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs) |

## Unblocked Findings

### R18-F1 (low): The published index identity formula omits the intent-to-add marker

**Authority — defect.** The report reference lists the exact input to the
generation-1 index digest as three values per row. In a scratch checkout
I ran `git add -N draft.md` on a new empty file, then ran `change repo
--staged --json`. Hashing the documented three-value rows returned a
different `inventory_id` from the report. Appending the fourth value
`"intent_to_add"` to that file's row reproduced the reported ID. After an
ordinary `git add draft.md`, `git ls-files --stage` printed the same path,
mode, and object ID. This time the documented hash matched the report,
which listed one new staged file. The intent-to-add report had zero file
rows. A caller reconstructing the first ID from the reference would
submit an ID the library treats as stale. [Report formula](../../change-detection/docs/report.md#identity-generation-1), [index identity calculation in `change-detection`](../../change-detection/lib/src/capture/identity.rs#L44), [fact matching in `change-detection`](../../change-detection/lib/src/impact.rs#L185)

Document the fourth array element and when it appears. The worktree
identity incorporates the same index digest, so the correction covers
both local comparisons. I also verified that the two local worktree IDs
differ and that the commit-side formula reproduces the ID for the same
commit named as `HEAD` and `main`. The installed caller skill bundles the
report reference through a whole-file include. Update the canonical
reference, then run `just publish-skills` in `change-detection/` so callers
receive the corrected formula. [Worktree identity calculation in `change-detection`](../../change-detection/lib/src/capture/identity.rs#L74), [caller skill include](../../change-detection/docs/use-skills/use-change-detection/report.md)

## Blocked Findings

None.

## Recurrence

R18-F1 is a newly found guidance sibling of review 17's R17-F1 and
review 16's R16-F2. Those findings corrected descriptions of when supplied
facts match or when a missing-facts limit appears. Review 17 also checked
the report's commit-side identity description. The index formula and its
installed copy are a separate site that the earlier checks missed. The new
fixture exercises an index entry whose path, mode, and object ID are
identical before and after it is fully staged. The runtime already
distinguishes those states. [Review 17](review-17.md#unblocked-findings), [review 16](review-16.md#unblocked-findings)
