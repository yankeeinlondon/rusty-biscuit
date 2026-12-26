---
$schema: feature-review.yaml
ready: false
findings:
  - 'R10-F1 (medium): Markdown body size can hide valid documentation effects'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T02:30:55-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-10.md
previous: 2026-10-26-change-detection/review-9.md
next: 2026-10-26-change-detection/review-11.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
---

# Review 10 of Change Detection

Change Detection needs one repair before production. The review 9 repair
keeps detailed Rust extraction on changed source and preserves the report.
Separately, a large Markdown body can prevent the command from reading a
small, valid `blast_radius` declaration. This can hide a document that a
developer needs to review. The existing spec gives enough direction to
repair it.

## Previous Finding Verification

I checked each required instance in the review 9 repair ledger against the
current implementation, public test assertions, saved run outputs, and a
fresh CLI run. Review 7 verified the last carried finding, about Cargo
diagnostic locations, and reviews 8 and 9 verified the later repairs.
None of the earlier reviews has a Human rulings section. The spec's
captured-manifest and advisory-delivery rulings still apply.
[Review 9](review-9.md), [review 9 repair ledger](log.md#finding-ledger-8),
[review 7 verification](review-7.md#previous-finding-verification),
[review 9 verification of review 8](review-9.md#previous-finding-verification),
[spec rulings](spec.md)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R9-F1 — Finding Cargo placements runs full Rust analysis on unchanged source | R9-F1.1–.12 | **verified fixed** | The instance table below records the evidence for each ordinary and build route, shared parse, detailed comparison, independent loader, and performance control. | All 12 instances are verified. R10-F1 concerns a newly found Markdown reader. |

| Required instance | Verification evidence |
|---|---|
| R9-F1.1 — Ordinary targets and descendants | The independent-tree public test records the unchanged library root and its child in the syntax list. It records only the two focused versions as detailed analysis. Assertions check the modified function, added test and absence of unrelated declarations. [Independent tree fixture](../../change-detection/lib/tests/l1/parse_sharing.rs#L153) |
| R9-F1.2 — Build roots and descendants | The same fixture records the build root and its descendant as syntax only and emits no build-script limit for the unrelated edit. The shared-root fixture positively requires a build-script limit on the changed source reached by that route. [Build fixtures](../../change-detection/lib/tests/l1/parse_sharing.rs#L108) |
| R9-F1.3 — Shared cache across sides, roots and files | The shared-root fixture requires four exact syntax texts and two exact detailed texts. The independent Tree Hugger counters match those counts. The test checks the two consuming targets, module path, production and test roles, and both conditional and build-script limits. [Counter and report assertions](../../change-detection/lib/tests/l1/parse_sharing.rs#L21) |
| R9-F1.4 — Changed declarations and cross-package placement | The body edit asserts a changed body and stable signature. The cross-package case checks both target kinds and names, the shared placement and the full candidate count. [Public comparison cases](../../change-detection/lib/tests/l1/parse_sharing.rs#L63) |
| R9-F1.5 — Lazy Rust work and independent loaders | A JSON-only edit with ordinary and build roots records zero Rust operations and the one changed key. The manifest and document test records each distinct input once, with one declaration match on each side and no Rust work. [Loader controls](../../change-detection/lib/tests/l1/parse_sharing.rs#L233) |
| R9-F1.6 — Tree Hugger projection | The extracted modules have the expected paths, ancestry and gates. The recovery case returns the written module and span, ignores the macro's token text, and records zero parses and queries for projection from an existing syntax tree. The detailed call records one pass for each query with no second parse. A non-Rust tree is rejected. [Captured Rust public tests](../../tree-hugger/lib/tests/l1/captured_rust.rs#L159) |
| R9-F1.7 — Same bytes at another path and exact renames | An unchanged alias can seed the cache without gaining declaration observations. The exact rename records one syntax parse and one detailed extraction, an unchanged declaration, and the old and new test candidates at their respective paths. [Alias fixture](../../change-detection/lib/tests/l1/parse_sharing.rs#L190), [exact rename fixture](../../change-detection/lib/tests/l1/test_identities.rs#L802) |
| R9-F1.8 — Unplaced source | The alias fixture checks the detached function's modification at its own old and new path, an unknown target on both sides, and no test candidates. [Unplaced source assertions](../../change-detection/lib/tests/l1/parse_sharing.rs#L205) |
| R9-F1.9 — Cross-domain renames | Both directions of the move between `tests/probe.rs` and `tests/probe.rs.disabled` record two syntax texts. The detailed list contains only the moved Rust text, and the candidate appears on the Rust side. The config and Markdown rename controls pass in the same suite. [Rename fixtures](../../change-detection/lib/tests/l1/rename_routing.rs#L38) |
| R9-F1.10 — Committed report and performance | Both saved before/after dev-profile pairs match byte for byte. The saved elapsed times fell from 115.95 and 114.07 s to 60.19 and 59.34 s. The recorded peak footprint fell from 1,783 MiB to 520–533 MiB. A fresh test-built CLI ran `change repo --base '75c6281ee^' --head 75c6281ee --json` and again produced identical bytes. Its 29.78 s timing came from a different build profile. The saved work counters identify the broader syntax search as the largest remaining cost. That search preserves real cross-package placements. [Dev-profile run record](log.md#completion-report-8), [comparison and cache code](../../change-detection/lib/src/source.rs#L67) |
| R9-F1.11 — Private declarations with possible child callers | The private root edit gets a cross-file limit on both sides because the root declares an out-of-line module. The private detached function gets no such limit. [Paired positive and negative assertions](../../change-detection/lib/tests/l1/parse_sharing.rs#L220) |
| R9-F1.12 — Unreadable and invalid module inputs | The invalid UTF-8 case retains a path- and side-specific limit. The public unreadable library-root and alternate-module tests preserve the established target and locate uncertainty at the failed branch. [Invalid UTF-8 control](../../change-detection/lib/src/source/tests.rs#L374), [alternate-module control](../../change-detection/lib/tests/l1/test_identities.rs#L534), [library-root control](../../change-detection/lib/tests/l1/test_identities.rs#L1065) |

## Verification and spec coverage

On macOS, a fresh `just test` in `change-detection/` passed all 775 Level 1
tests in 16.293 seconds of nextest time with zero skips. The longest took
1.062 seconds. A focused Tree Hugger nextest run passed 46 public captured
Rust and re-export cases in 0.342 seconds. I also checked the repair's saved
full Tree Hugger results for 5,839 passing tests, zero skips, and a longest
case of 2.214 seconds. Neither the fresh runs nor the saved full-area runs
had an L1 test at or above five seconds. The repair's lint and tier listings
record both areas passing with zero stranded tests. Hosted cross-OS proof
follows the spec's CI process. [Repair gates](log.md#completion-report-8),
[Change Detection test target](../../change-detection/lib/Cargo.toml#L56),
[CLI test target](../../change-detection/cli/Cargo.toml#L34),
[Tree Hugger test targets](../../tree-hugger/lib/Cargo.toml#L57)

| User-facing requirement | Appropriate level and observed coverage |
|---|---|
| Worktree, staged and direct commit comparisons, capture failures and read-only behavior | Level 1 public Git fixtures and CLI tests cover staged/disk divergence, restored edits, unborn and conflicted states, invalid revisions, unreadable objects, partial results and clean/dirty equivalence. [Capture](../../change-detection/lib/tests/l1/capture.rs), [CLI](../../change-detection/cli/tests/l1/cli.rs) |
| Byte-native identity, unique renames, entries and staging | Level 1 fixtures assert non-UTF-8 paths, ambiguous renames, mode and type changes, symlinks, submodule pointers and independent domains on either side of a rename. [Capture](../../change-detection/lib/tests/l1/capture.rs), [rename routing](../../change-detection/lib/tests/l1/rename_routing.rs) |
| Config values, Cargo locators and safe diagnostics | Level 1 public fixtures and JSON/plain CLI cases check value shape, order, located diagnostics and redaction in both outputs. [Input controls](../../change-detection/lib/tests/l1/robustness.rs), [CLI controls](../../change-detection/cli/tests/l1/loaders.rs) |
| Cargo ownership, declared and effective dependencies, resolutions and downstream paths | Level 1 staged and commit fixtures check side-local membership, declared vs. inherited fields, lockfile pairing, removed edges, transitive paths and cycles. [Cargo analysis](../../change-detection/lib/tests/l1/analysis.rs), [path identity](../../change-detection/lib/tests/l1/cargo_identity.rs), [manifest limitations](../../change-detection/lib/tests/l1/manifest_regions.rs) |
| Rust declaration changes, ranges, test candidates, references and uncertainty | Level 1 public results cover mixed roles, duplicate names, unassigned edits, forwarding, unchanged aliases, macros, traits, generated code and Cargo target identities. The counters verify the work needed to produce those results. [Rust analysis](../../change-detection/lib/tests/l1/analysis.rs), [declaration spans](../../change-detection/lib/tests/l1/declaration_spans.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs), [parse sharing](../../change-detection/lib/tests/l1/parse_sharing.rs) |
| Documentation declarations on each side and legacy Sniff behavior | Level 1 public and CLI coverage establishes unchanged documents, removed metadata, deleted targets, malformed sibling entries, manifest matching, and the legacy projection. The fresh CLI probe finds the body-size failure in R10-F1. [Public documentation fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [native path outcomes](../../change-detection/lib/tests/l1/root_interpretation.rs) |
| Known test inputs, advisory-only delivery and existing scheduler authority | Level 1 tests check supplied embedded, helper and transclusion facts, old-side deletion, incomplete coverage and prompt exclusions. The analysis has no integration with planner selection or the evidence verifier. The documented savings study found insufficient data, closing planner integration for this feature under the author's ruling. [Test input fixtures](../../change-detection/lib/tests/l1/analysis.rs), [savings record](implementation-log.md#potential-savings-study-task-measure-potential-savings) |
| Versioned deterministic reports, streams and exits | Level 1 fixtures validate JSON against the schema and check text summaries, diagnostics, output streams and exit codes. The spec defines no keyboard interaction or terminal-emulator display behavior that requires Level 2 or Level 3. [Report schema](../../change-detection/docs/change-report-v1.schema.json), [CLI tests](../../change-detection/cli/tests/l1/cli.rs) |

## Input Robustness Matrix

Invalid structured inputs produce a diagnostic on the affected file and at
the written location when the loader can establish one. An unreadable region
preserves uncertainty and independent results. The analyzer executes no
repository code and publishes no test evidence.

- **TOML, JSON and YAML.** Public controls cover literal dotted keys,
  mapping order, array order and scalar types. JSON and YAML distinguish
  explicit null, empty values and missing keys. TOML has no null literal.
  Distinct loaders have malformed, duplicate-key and trailing-content
  controls. YAML also covers aliases, tags, non-string keys and additional
  documents. Cargo manifests and lockfiles share the TOML parser and cache.
  [Public matrix](../../change-detection/lib/tests/l1/robustness.rs),
  [CLI loader wiring](../../change-detection/cli/tests/l1/loaders.rs)
- **Cargo field validators.** Defaults follow the documented omitted-field
  rules. Empty lists contribute zero explicit entries. Whole wrong types,
  mixed invalid elements and all-invalid collections have public-result
  assertions. Rejected fields retain their uncertainty and independent
  valid siblings. Examples include wrong-type discovery flags, workspace
  inheritance, lockfile source identity and declared cross-package inputs.
  [Validators](../../change-detection/lib/src/cargo/shape.rs),
  [manifest cases](../../change-detection/lib/tests/l1/manifest_regions.rs),
  [target cases](../../change-detection/lib/tests/l1/target_discovery.rs),
  [lockfile and input cases](../../change-detection/lib/tests/l1/robustness.rs)
- **Markdown frontmatter.** The separately tested fence and YAML payload
  loader covers absent and empty frontmatter, duplicate keys, trailing and
  additional documents, and offsets through BOM and CRLF. An absent
  `blast_radius` has no declaration, and an empty list contributes zero
  targets. Explicit or bare null, a wrong whole type, empty strings, mixed
  and all-invalid lists are diagnosed. Valid entries still match and
  `kind` classifies the document. The size case occurs before the loader
  sees the field, so the placement of the read boundary is the finding.
  [Frontmatter loader and location cases](../../change-detection/lib/tests/l1/robustness.rs#L255),
  [list cases](../../change-detection/lib/tests/l1/robustness.rs#L2404)

I checked Serde defaults and optional values, filtered collection elements,
and discarded parse errors at the loading boundaries. The accepted use of
separate strict YAML loaders remains covered by separately exercised
public results. [Review 1 decisions](review-1.md#implementation-decisions-informational)

## Unblocked Findings

### R10-F1 (medium): Markdown body size can hide valid documentation effects

**Authority — spec, Impact reporting and documentation metadata.** “Read
frontmatter only and reuse it across the two sides when the document content
is identical.” The same section requires reading unchanged Markdown files
visible on each side. Plan rule 15 retains the frontmatter prefix and reads
the body for raw worktree equality. The current result instead depends on
the size of the whole document. I took the existing unchanged-document
fixture, kept its `blast_radius` match on a changed package manifest, and
appended a generated Markdown body drawn from the repository's CI guide.
A 71-byte header in a 10,341,376-byte document yielded zero effects and an
unlocated documentation size limit in all three comparison modes. The
short-body control yielded one effect on each side. The larger input
represents a long generated guide or report, so the priority is medium.
[Spec](spec.md#impact-reporting-and-documentation-metadata),
[bounded analysis rule](plan.md#necessary-rules),
[existing documentation fixture](../../change-detection/lib/tests/l1/analysis.rs#L859)

The defect class is allowing uninterpreted document bodies to determine
the work and results of a frontmatter-only analysis. Git object capture
retains whole eligible Markdown blobs. Worktree capture also keeps the
body after computing its identity. The join then reads every changed blob
before choosing its analyzer, and the documentation reader applies the
general 8 MiB full-blob bound before its own 1 MiB frontmatter check.
[Git capture](../../change-detection/lib/src/capture.rs#L804),
[worktree retention](../../change-detection/lib/src/capture/worktree.rs#L404),
[analyzer dispatch](../../change-detection/lib/src/lib.rs#L234),
[documentation reader](../../change-detection/lib/src/documentation.rs#L185)

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R10-F1.1 | Worktree capture and documentation matcher, old and new | Unchanged large `guide.md` names the edited manifest | Zero guide effects, with a documentation size limit on both sides. | Two guide effects, one per side. Keep the full-byte identity used to detect worktree edits. |
| R10-F1.2 | Staged and committed snapshots, shared object reader and matcher | Same guide and manifest edit from the index and from two commits | Zero guide effects in either mode with the same size limit. | Two effects in each mode, using the captured document header. Share the same header bytes across identical sides. |
| R10-F1.3 | Changed-row dispatch and side-local matching | Edits shorten the same guide without changing its header. The commit comparison also runs in reverse. | The guide's file row stays `file_level` and the match exists only on the short side. The result reverses when the shorter document is the old side. | Keep the observed file edit and its full identity. Analyze the matching header on each side whose document bytes were captured. |
| R10-F1.4 | Match against an old-side-only target | Delete the manifest while the unchanged guide still names it. Keep the short-body control. | The short document matches on the old side. The large guide produces no candidate. | Include the old-side candidate from both documents. |
| R10-F1.5 | Worktree Markdown retention below 8 MiB | Compare 24 distinct documents with unchanged headers, first with short bodies, then with about 91 MiB of body text in aggregate. Each document stays below 8 MiB. | Both inputs report the same 48 effects. The macOS CLI's peak footprint goes from 4.3 MiB to 100.4 MiB. The worktree reader hands the whole retained body to the snapshot. | Keep the bytes that establish frontmatter after hashing the body for worktree comparison. |
| R10-F1.6 | Staged and committed Markdown object retention below 8 MiB | Run the same 24-document comparison against the index and two commits. | Both produce the same 48 effects. Peak footprint goes from 4.0 MiB to 100.3 MiB and 100.2 MiB respectively. The object cache retains full Markdown bodies. | Retain and share bounded header data for the documentation lookup. |
| R10-F1.7 | Frontmatter loader, file comparison and CLI projections | Short valid header, invalid UTF-8 after a complete fence, a header over 1 MiB, and the original manifest edit in the same fixture. Inspect JSON and plain output. | Clean loader controls. The short and invalid-body cases match. The oversized header receives a limit at line 1, column 1. The manifest version change is still reported. Plain and JSON agree on the missing large-body candidate. | Keep those controls and show the repaired candidate in both modes of output. Actual header overflow still gives its located limit. |
| R10-F1.8 | Independent data and Rust readers | Same manifest edit and ordinary small-source controls in the fresh public suite. | Clean. Config, Cargo manifest and lockfile comparisons need their full supported text. Detailed Rust receives the bounded source for the changed declarations. | Keep those existing full-content readers and limits, including the Rust placement repair. |
| R10-F1.9 | Cross-domain rename of a Markdown file | Move the large `guide.md` to `guide.md.disabled` without editing its bytes, alongside the manifest change. Run all three modes. | The exact rename is detected. The row is `file_level` and the old Markdown effect is lost in every mode. The short rename fixture already preserves the Markdown side. | Keep the exact rename and read the old header by its own path, producing the old-side effect. |

Give the documentation lookup a bounded view of the captured prefix in
all three modes, with enough information for the parser to distinguish
end of file from a cut inside a fence. Read only that view in the
documentation analyzer and avoid asking the changed-file join for the
whole Markdown body. Keep full Git and content identity for file rows.
If the existing Git decoder has already materialized a blob to compute its
digest, keep just the needed prefix for Markdown analysis. A new streaming
Git decoder would add maintenance for little benefit here. Test a short
header with a body over 8 MiB, a true header overflow, and the two sides
of a body-only edit through the public API. A byte-count assertion at the
documentation input boundary can cover retention without a timing threshold.
Keep rename routing and comparison identity binding for any newly readable
root-sensitive declarations. Update the size-limit guidance to describe
the Markdown input boundary. [Capture contracts](../../change-detection/lib/src/side.rs),
[prefix and fence handling](../../change-detection/lib/src/documentation/frontmatter.rs#L91),
[native interpretation binding](../../change-detection/lib/src/capture/identity.rs#L154)

## Blocked Findings

None.

## Recurrence

R10-F1 is a newly found sibling of review 9's R9-F1 in the class of doing and
retaining full-content analysis work to answer a narrower metadata question.
Review 1's R1-F3 first checked reuse at the Rust discovery boundary. Review 9
separated placement from full declaration extraction and checked that
independent loaders stayed functional and lazy with respect to Rust. That
check missed how Markdown capture, changed-row dispatch and the documentation
reader use the entire body for a header-only result. Review 5's rename-routing
repair checked domain selection with files under the whole-blob bound. The
large Markdown rename reaches the same dispatch through a separate size gate.
The instance table
includes those sites, all three captured comparison modes, both output
projections, and independent loader controls. [Review 1 shared parse finding](review-1.md#r1-f3-high-rust-module-discovery-bypasses-the-shared-parse-cache),
[review 5 rename finding](review-5.md#r5-f2-high-renames-can-hide-analysis-required-by-one-of-the-two-paths),
[review 9 performance finding](review-9.md#r9-f1-high-finding-cargo-placements-runs-full-rust-analysis-on-unchanged-source)

## Implementation-record correction

Updated the implementation record's boolean validator table. A malformed
Cargo auto-discovery flag now leaves the conventional target unknown and
keeps independently valid explicit targets. The old text said conventional
discovery still proceeded. The dated correction records the five passing
public wrong-type flag tests and the explicit-target control.
[Corrected implementation record](implementation-log.md#record-correction-2026-11-29-review-10)
