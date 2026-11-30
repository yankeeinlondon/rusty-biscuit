---
$schema: feature-review.yaml
ready: false
findings:
  - 'R10-F1 (medium): Markdown body size can hide valid documentation effects'
  - 'R11-F1 (medium): A size limit on one rename path hides successful analysis on the other'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T12:13:01-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-11.md
previous: 2026-10-26-change-detection/review-10.md
next: 2026-10-26-change-detection/review-12.md
log: '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md'
implemented_by: claude/opus
---

# Review 11 of Change Detection

Change Detection needs two repairs before production. Large Markdown bodies
now preserve documentation effects in all three comparison modes. The same
capture paths still retain entire documents just below the header cutoff.
Separately, moving a large guide to or from a path such as `guide.md.disabled`
leaves the documentation effect intact but mislabels the rename as
`file_level`. Both repairs fit the existing contract.

## Previous Finding Verification

The table uses the 13 required instances in the implementer's finding ledger.
Review 7 closed the last carried finding about Cargo diagnostic locations.
There are no open findings from reviews 1–9 and no earlier in-review human
rulings. The spec's rulings on captured manifests and advisory-only delivery
still apply. [Review 10](review-10.md), [repair ledger](log.md#finding-ledger-9),
[review 7 verification](review-7.md#previous-finding-verification),
[spec rulings](spec.md)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R10-F1 — Markdown body size can hide valid documentation effects | R10-F1.1–.13 | **partially fixed** | The instance table below checks each row against current tests, implementation, direct CLI runs, or measurements. Effects are restored, and the original large-body memory improvement holds. | Finish bounded retention in .5 and .6 for documents below the header cutoff. Bring the retention guidance in .13 into line with the implementation. R11-F1 is the newly found file-row defect. |

| Required instance | Verification evidence |
|---|---|
| R10-F1.1 — Worktree matches and full-byte identity | The fresh public test and CLI replay found both effects for the unchanged large guide. The worktree computes the Git object ID and content digest before trimming. The body-only worktree edit still registers a content change. [All-mode public fixture](../../change-detection/lib/tests/l1/document_headers.rs#L66), [worktree capture](../../change-detection/lib/src/capture/worktree.rs#L413) |
| R10-F1.2 — Staged and committed matches and sharing | The public test checks both effects per guide in each mode. The recorder sees two 41-byte inputs from distinct documents and one full window for the overflow case. Each unchanged document's content reaches the documentation reader once across sides. [Public parse-count assertions](../../change-detection/lib/tests/l1/document_headers.rs#L98) |
| R10-F1.3 — Body edits in both directions | The public tests check shortening in worktree and staged modes and check both orders in commits mode. The guides stay `content_changed` and `markdown_frontmatter`, with an effect on each side. The direct CLI replay gives the same label and side pair. [Body-edit tests](../../change-detection/lib/tests/l1/document_headers.rs#L110) |
| R10-F1.4 — Old-side-only targets | All three modes reported the old-side match from the large guide and its short control. The public test requires no new-side match or documentation limit. [Manifest deletion fixture](../../change-detection/lib/tests/l1/document_headers.rs#L176) |
| R10-F1.5 — Worktree retention | The earlier memory improvement held for 24 and 48 roughly 3.8 MiB guides. A smaller guide under the header cutoff still retains its whole body. With 48 roughly 947 KiB guides, footprint reached 99.3 MiB. [Measurements](#measurements), [retained bytes](../../change-detection/lib/src/side.rs#L64) |
| R10-F1.6 — Staged and committed retention | The same large-body improvement held on both object-backed paths. With 48 roughly 947 KiB guides, footprint reached 50.7 MiB staged and 50.6 MiB in commits mode. [Measurements](#measurements), [object cache](../../change-detection/lib/src/capture/snapshot.rs#L120) |
| R10-F1.7 — Loader controls and CLI projections | The fresh CLI test and replay kept the short and invalid-body controls. Both projections showed the new large-guide effects and the overflow at line 1, column 1. The independently edited manifest still produced one configuration key change in plain output. [CLI fixture](../../change-detection/cli/tests/l1/loaders.rs) |
| R10-F1.8 — Independent full-file readers | The public configuration, Cargo, lockfile, and Rust parse-sharing tests passed. Placement still uses syntax-only facts where detailed comparison is unnecessary. The measured committed sample preserved these records after the analyzer version bump. [Parse-sharing tests](../../change-detection/lib/tests/l1/parse_sharing.rs), [measurements](#measurements) |
| R10-F1.9 — Rename pairing and Markdown effects | The public tests and independent CLI runs kept the exact rename and the effect on the Markdown side, in both directions and all modes. The test checks the rename paths and effects. The separate `analysis` field is incorrect on this route. [Rename tests](../../change-detection/lib/tests/l1/document_headers.rs#L199), [R11-F1](#r11-f1-medium-a-size-limit-on-one-rename-path-hides-successful-analysis-on-the-other) |
| R10-F1.10 — Full Rust input at a Markdown path | The short `#[path = "notes.md"]` fixture passed. A direct run added staged mode and found `notes::deep::probe` in all three modes. Padding the module past the worktree bound with a Rust comment produced the documented new-side limit in worktree mode, while the two object-backed modes still found the placement. [Rust placement fixture](../../change-detection/lib/tests/l1/document_headers.rs#L238), [documented bound](../../change-detection/docs/report.md#limits-and-diagnostics) |
| R10-F1.11 — Fence and prefix equivalence | The test passed for all 11 shapes, including LF, CRLF, lone CR, BOM, invalid bytes, near-miss fences, and a fence with no closer. It asserts both the retained length and equality with the bounded reader result. [Fence controls](../../change-detection/lib/src/documentation/tests.rs#L751) |
| R10-F1.12 — Root-sensitive comparison identity | The public large-body native-backslash test passed for worktree and committed comparisons. It calculates the expected path interpretation and comparison identity and checks copies in different locations. The separate short-body controls for rooted and portable declarations passed. [Identity assertions](../../change-detection/lib/tests/l1/root_interpretation.rs#L391) |
| R10-F1.13 — Size-limit guidance | The Markdown cutoff, located overflow, and worktree Rust-module exception are documented. The overview's statement that the body “is never read” omits identity capture. The repository skill also says full reads are forbidden immediately after describing the Rust-module exception. The report's unconditional file-row claim reaches the case reproduced in R11-F1. [Overview](../../change-detection/docs/overview.md#limits), [report](../../change-detection/docs/report.md#limits-and-diagnostics), [repository skill](../../.claude/skills/change-detection/SKILL.md#invariants) |

## Verification and spec coverage

On macOS, `just test` in `change-detection/` passed all 785 Level 1 cases in
18.003 seconds of nextest time. There were zero skips and none at or above
five seconds. The longest case took 1.993 seconds. `just lint` passed both
crates and `just check-tier-coverage change-detection` found zero stranded
tests. Both crates declare the integration target that contains the cases
added by the repair. [Library target](../../change-detection/lib/Cargo.toml),
[CLI target](../../change-detection/cli/Cargo.toml)

| User-facing requirement | Appropriate level and observed coverage |
|---|---|
| Comparison modes, capture, and identities | Level 1 public Git fixtures and CLI checks cover staged bytes independent of disk, restored edits, unborn and conflicted states, direct commit comparisons, unreadable objects, byte-native paths, ambiguous renames, modes, symlinks, and submodule entries. [Capture](../../change-detection/lib/tests/l1/capture.rs), [CLI](../../change-detection/cli/tests/l1/cli.rs) |
| Configuration and Cargo | Level 1 public cases check scalar types, key and array ordering, malformed inputs, declared and inherited dependencies, lockfile pairing, workspace membership, old and new ownership, consumers, and cycles. The CLI tests assert safe output on both streams. [Robustness](../../change-detection/lib/tests/l1/robustness.rs), [analysis](../../change-detection/lib/tests/l1/analysis.rs), [CLI loaders](../../change-detection/cli/tests/l1/loaders.rs) |
| Rust declarations and test candidates | Level 1 fixtures cover mixed roles, duplicate names, unassigned edits, re-exports, placement, and macro, trait, build script, and generated-code limits. The parse-sharing fixtures check the distinct content processed by placement and declaration analysis. [Declarations](../../change-detection/lib/tests/l1/declaration_spans.rs), [test identities](../../change-detection/lib/tests/l1/test_identities.rs), [parse sharing](../../change-detection/lib/tests/l1/parse_sharing.rs) |
| Documentation | Level 1 fixtures verify unchanged documents, removed declarations, malformed entries beside valid ones, deleted targets, changed manifests, and legacy Sniff matching. The repair covers bounded headers and intact effects in three modes. The direct size and rename probes found the two open issues. [Documentation acceptance fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [bounded headers](../../change-detection/lib/tests/l1/document_headers.rs) |
| Test-input facts and advisory boundary | Level 1 fixtures check matching facts for embedded files, transclusions, helpers, and declared cross-package paths, plus deletion and prompt exclusions. The advisory entry point has no scheduler or evidence verifier call. The recorded study found insufficient data, which closes planner integration under the author's ruling. [Test-input fixtures](../../change-detection/lib/tests/l1/analysis.rs), [entry point](../../change-detection/lib/src/lib.rs), [savings record](implementation-log.md#potential-savings-study-task-measure-potential-savings) |
| Output contract and failure signaling | Level 1 library tests validate JSON against the versioned schema and CLI tests check report streams, deterministic results, limits, diagnostics, and exit codes. The acceptance criteria concern command output and exit status and contain no terminal emulator or physical input requirements. [Schema](../../change-detection/docs/change-report-v1.schema.json), [CLI tests](../../change-detection/cli/tests/l1/cli.rs) |

### Measurements

I rebuilt the dev-profile CLI and repeated
`change repo --base '75c6281ee^' --head 75c6281ee --json` with macOS
`/usr/bin/time -l`. It took 60.03 seconds and peaked at 504.1 MiB,
compared with 59.34–60.19 seconds and 520–533 MiB after the review 9 repair.
Both JSON files contain 1,077,345 bytes. Parsing them shows equality in
every field except `analyzer_version` and the comparison identity that
binds it. The current macOS measurements show no material regression on
this command. [Earlier measurement](log.md#completion-report-8),
[comparison identity](../../change-detection/lib/src/capture/identity.rs)

The five staged controls from the earlier Rust performance review retained
their changed paths, declaration counts, and test placements. The small
Rust edit and cross-package import each took 24 ms. The independent
ordinary and build-script module trees each took 72 ms. The JSON-only edit
took 16 ms and returned zero Rust declarations. [Earlier Rust fixture measurements](review-9.md#r9-f1-high-finding-cargo-placements-runs-full-rust-analysis-on-unchanged-source)

I repeated review 10's 24-document fixture with the current CI guide as
the sample body and extended it to the repair's 48-document case. The
long-body runs decoded slightly more source than the ledger's runs
(95.8 and 191.6 MB versus 92.0 and about 184 MB). Each unchanged document
has a short header naming the edited package manifest and a unique body.
Peak footprints below are in MiB. Every 24- or 48-document run completed
and reported 48 or 96 documentation effects respectively.

| Documents and body size | Worktree | Staged | Commits |
|---|---:|---:|---:|
| 24 short controls | 4.2 | 3.9 | 3.9 |
| 24 guides, about 3.8 MiB each | 12.4 | 8.7 | 8.7 |
| 48 short controls | 4.5 | 4.1 | 3.9 |
| 48 guides, about 3.8 MiB each | 12.9 | 8.8 | 8.7 |
| 24 guides, about 947 KiB each | 50.7 | 28.0 | 28.0 |
| 48 guides, about 947 KiB each | 99.3 | 50.7 | 50.6 |
| 48 guides with the 947 KiB body doubled | 10.4 | 8.5 | 6.4 |

Before the review 10 repair, that review recorded about 100 MiB in each
mode for its 24 long guides. The repeat confirms the improvement on that
input. The 947 KiB probes isolate the remaining retention decision, since
doubling the body with the same header drops footprint.
[Review 10 measurements](review-10.md#r10-f1-medium-markdown-body-size-can-hide-valid-documentation-effects),
[repair measurements](log.md#finding-ledger-9)

## Input Robustness Matrix

Invalid structured input produces a diagnostic at the affected path and
location where available. Unsupported detail has a limit. Independent
sound results remain available, and the analysis executes no repository
code or evidence publication. The review 10 repair changes the bytes
supplied to the documentation loader. The configuration and Cargo
validators use their existing loaders.

- **Markdown envelope and YAML payload.** The public loader cases cover
  absent or empty frontmatter, duplicate keys, malformed content, a second
  YAML document, and locations through BOM and CRLF. The prefix controls
  exercise lone CR, an unfinished fence, near-miss fences, and invalid
  bytes before or after a fence. An actual overflow remains a limit at
  1:1. The file-row defect occurs before format-specific analysis, and
  all three modes still report the readable declaration. [Public loader cases](../../change-detection/lib/tests/l1/robustness.rs#L255),
  [prefix controls](../../change-detection/lib/src/documentation/tests.rs#L751),
  [CLI loader wiring](../../change-detection/cli/tests/l1/loaders.rs)
- **Load-bearing Markdown fields.** Absent `blast_radius` means no
  declaration and an empty list contributes zero paths. Explicit and bare
  null, a wrong field type, empty strings, and mixed or all-invalid
  elements have located outcome checks. Valid sibling entries still match.
  `kind` is classification only, and an invalid type leaves matches
  available with a diagnostic. [Public field assertions](../../change-detection/lib/tests/l1/robustness.rs#L2404)
- **Config and Cargo controls.** The unchanged public cases exercise
  TOML, JSON, and YAML duplicate keys and trailing data, with YAML-specific
  syntax and shape checks. Manifest and lockfile readers share TOML parsing.
  The Cargo validators distinguish missing fields, explicit empty
  collections, and invalid types, including mixed and all-invalid lists.
  I checked defaults, optional values, filtered elements, and discarded
  errors at these loader boundaries. The changed retention branch acts on
  byte length after capture and before any of these validators. [Public matrix](../../change-detection/lib/tests/l1/robustness.rs),
  [Cargo validators](../../change-detection/lib/src/cargo/shape.rs)

## Unblocked Findings

### R10-F1 (medium): Markdown body size can hide valid documentation effects

**Authority — spec and plan.** The documentation section says “Read
frontmatter only.” Plan rule 15 says “Read Markdown bodies only for raw
worktree equality, with no body parsing or storage.” The original missing
effects are fixed. The same retention
sites in R10-F1.5 and .6 still keep the complete body if the document fits
inside the 1 MiB plus 4 KiB window. A set of 48 generated guides of
roughly 947 KiB consumes 99.3 MiB peak in worktree mode and about 51 MiB
in either object-backed mode, even though the reports have the same 96
documentation effects as the short controls. The body size is realistic
for generated documentation, and the growth is proportional to the number
of guides. [Spec](spec.md#impact-reporting-and-documentation-metadata),
[plan rule 15](plan.md#necessary-rules), [measurements](#measurements)

The defect class is retaining document bodies for a header-only decision
because capture also supports a separate consumer that can need full bytes.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R10-F1.5 | Worktree byte retention and old-side object snapshot | Unchanged guides at both body sizes, with one edited manifest | Both sides retain whole ordinary guides under the cutoff. The footprint nearly doubles from 24 to 48 guides. The large-body control keeps only its header after hashing. | Retain the decisive header for ordinary Markdown. Keep raw-byte identity and the input for an actual Rust module read. |
| R10-F1.6 | Shared staged and committed object cache | Same fixture from the index and two commits | The cache shares a full copy of each below-cutoff guide across sides. The footprint grows with guide count in both modes. The large-body control shares the short view. | Both sides reuse the bounded documentation input without retaining an ordinary guide's body. |
| R10-F1.8 | Other readers and shared object IDs | Existing config, manifest, lockfile, and Rust fixtures, plus the same bytes moved out of the Markdown domain | Clean for full reads. The object cache chooses the strongest actual retention need, preserving supported full reads for paths that need them. | Preserve the full reader when its own path and bound call for it. |
| R10-F1.10 | Literal Rust module route and the snapshot's full-read path | Short Rust source at a `.md` path, then valid Rust padded past the existing worktree bound | Clean for the short module in all modes. The longer input produces the documented worktree limit. The object-backed routes still find the placement. | Preserve these outcomes when shrinking ordinary documentation inputs. |
| R10-F1.11 | Envelope reader, changed-row header view, and candidate matcher | Valid large header/body split, malformed envelope controls, and actual header overflow | Clean for effects and located limits. The documentation matcher parses identical content once and both projections keep the expected candidate. | Keep these results and prefix semantics. |
| R10-F1.13 | User documentation and repository skill | Retention and full-read guidance compared with the measured cases and the Rust fixture | The overview omits full bytes read for identity. The skill says no analyzer can read a full Markdown path despite the verified Rust exception. | Describe the bounded documentation view, transient identity input, and full-read exception accurately. |

Keep the current comparison and prefix contracts. Prefer storing the
decisive documentation view for each ordinary guide while preserving the
existing full-read path for Rust module traversal. For worktree bytes
that match a pinned blob, the existing object-backed path can serve the
rare full read. For disk-only inputs, preserve the bounded captured bytes
when the file can serve as Rust source. A completed leading Markdown
envelope can take the short path without changing valid Rust modules.
Avoid replacing the Git decoder or introducing live worktree rereads.
A public byte-count control on each side of the cutoff can verify the
boundary alongside the existing short Rust-module test. [Worktree snapshot assembly](../../change-detection/lib/src/capture.rs#L545),
[header construction](../../change-detection/lib/src/side.rs#L54),
[full-read contract](../../change-detection/lib/src/capture/snapshot.rs#L249)

### R11-F1 (medium): A size limit on one rename path hides successful analysis on the other

**Authority — regression relative to review 5's verified rename behavior
and the spec's comparison contract.** The spec says “Compare the available
sides of additions, modifications, deletions, renames, file-mode changes,
and file-type replacements.” Review 6 verified that the Markdown side of
a move gets the Markdown label and its effects when the other path lacks
a supported analyzer. Give the guide a body over 8 MiB, and an exact move
to or from `guide.md.disabled` gets `file_level` even while the same report
lists an effect derived from the header. That label tells a JSON consumer
that no detailed analyzer ran on either side. The size limit correctly
names the oversized non-Markdown path. It is the independent successful
side's label that is lost. [Spec](spec.md#comparison-inputs),
[review 5 rename finding](review-5.md#r5-f2-high-renames-can-hide-analysis-required-by-one-of-the-two-paths),
[review 6 verification](review-6.md#previous-finding-verification),
[file-row contract](../../change-detection/docs/report.md#files)

The defect class is treating one endpoint's optional analysis limit as a
reason to skip routing a readable endpoint in a different analysis domain.
In the `change-detection` library, the function
[`assemble`](../../change-detection/lib/src/lib.rs#L234) builds the public
report. It handles the size limit before routing the endpoints by domain.
The documentation matcher runs separately and still contributes the
effect. Preserve both pieces of evidence so the file row and the effect
agree about what the report could analyze.

I used the review 10 fixture with the edited package manifest, a 39-byte
guide header naming it, and a body generated from the CI guide. The large
file was 9,582,279 bytes. For every row I compared the worktree, staged
index, and two commits, then reversed the commits to put the input on the
other side. The short controls and `.disabled` reproduction also ran both
local rename directions.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R11-F1.1 | Changed-row input dispatch, unsupported config paths | `guide.md` ↔ `guide.md.disabled` and `guide.md` ↔ `guide.txt` | Exact renames and one effect on the Markdown side, with a located size limit on the other path. Every large case has `analysis: file_level`. | Keep the rename and side-specific limit, and label the row `markdown_frontmatter`. |
| R11-F1.2 | Unsupported language and Rust branches | Same move through `.py` and `.rs` | Both labels are `file_level` while the Markdown effect is present, with the limit on the large non-Markdown path. | Preserve the Markdown classification and the limit. Do not parse or invent source observations for the oversized endpoint. |
| R11-F1.3 | Config, manifest, and lockfile branches | Same move through `.json`, `.toml`, `.yml`, `Cargo.toml`, and `Cargo.lock` | All rename rows say `file_level`. The documentation effect stays on its own side. Cargo manifest discovery also keeps its independent uncertainty. | Preserve the Markdown label and existing scoped limits. Leave unavailable config, dependency, and lockfile observations unknown. |
| R11-F1.4 | Same-domain and short-body controls | Large `guide.md` ↔ `moved.md`, short `guide.md` ↔ `guide.md.disabled`, and large `.rs` ↔ `.json` | Clean. Two readable Markdown sides give `markdown_frontmatter` and both effects, one readable side with a short unsupported peer keeps the Markdown label, and two size-limited full readers give `file_level` with both limits. | Preserve each outcome. A same-domain comparison with an unavailable side must keep its uncertainty. |
| R11-F1.5 | Documentation matcher and output projections | Exact large `.disabled` rename in JSON and staged plain output | The matcher and plain output keep the effect and the limit for the correct side. Plain has no per-file analysis label. JSON's rename row carries the wrong label. | Keep the plain output and independent match. Assert the successful side's label through the public report. |

Classify each endpoint from its captured entry and path before deciding
whether one reader can continue. Keep the existing suppression of
one-sided diffs when two sides of the same domain were meant to be
compared. When the domains differ, the readable Markdown endpoint can
supply the label while the other endpoint retains its size limit. The
existing exact-rename fixture can assert that label with a short control.
No new report field or change to the full-reader limit is needed.
[Rename dispatch](../../change-detection/lib/src/lib.rs#L243),
[documentation matching](../../change-detection/lib/src/documentation.rs#L44),
[existing rename fixture](../../change-detection/lib/tests/l1/document_headers.rs#L199)

## Blocked Findings

None.

## Recurrence

- **R10-F1.5 and .6 are unchanged retention instances.** Review 10's
  R10-F1 named worktree capture and the shared Git object cache. Its repair
  measured short controls and bodies well over the header cutoff. It
  confirmed the new trimming branch but missed ordinary documents just
  below that cutoff, which still take the full-body path in both capture
  implementations. Review 9's R9-F1 likewise concerned work done for a
  broader analysis than the result required. Preserve the recorded gains
  and the actual Rust full-read exception. [Review 10 retention finding](review-10.md#r10-f1-medium-markdown-body-size-can-hide-valid-documentation-effects),
  [review 9 performance finding](review-9.md#r9-f1-high-finding-cargo-placements-runs-full-rust-analysis-on-unchanged-source)
- **R11-F1 is a missed sibling of R5-F2.7.** Review 5's rename sweep and
  review 6's verification covered bodies below the full-file cap.
  R10-F1.9 subsequently checked large exact renames, but its repair
  assertions covered the path pairing and documentation effects only.
  The projection that chooses the file-row analyzer still exits before
  the available endpoint can contribute its result. The documented side
  limit is a sufficient boundary for the oversized endpoint. Preserve it
  and report the result already available on the other side. [Review 5 rename sweep](review-5.md#r5-f2-high-renames-can-hide-analysis-required-by-one-of-the-two-paths),
  [review 6 verification](review-6.md#previous-finding-verification),
  [review 10 rename test](../../change-detection/lib/tests/l1/document_headers.rs#L199)

## Implementation-record correction

I narrowed two retention and comparison claims in the implementation
log. The measurements for bodies above the header cutoff stand. The
below-cutoff measurements and the direct large-rename run establish the
exceptions in the dated correction. [Implementation log correction](log.md#record-correction-2026-11-29-review-11)
