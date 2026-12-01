---
$schema: feature-review.yaml
ready: false
findings:
  - 'R12-F1 (high): A referenced Git blob can replace readable worktree module bytes'
  - 'R12-F2 (medium): Markdown capture scans bodies and repeats frontmatter parsing'
  - 'R10-F1 (medium): Markdown body size can hide valid documentation effects'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T13:20:08-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-12.md
previous: 2026-10-26-change-detection/review-11.md
next: 2026-10-26-change-detection/review-13.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
---

# Review 12 of Change Detection

Change Detection needs another repair before production. The oversized
cross-extension renames now report the readable Markdown side correctly.
The guide fixture uses substantially less memory and keeps every
documentation effect. The repair can lose a readable worktree Rust module
when the matching Git blob is unavailable, and the header selection step
scans document bodies and can parse the same malformed header several
times. The full-read documentation also overstates the supported size.

## Previous Finding Verification

I checked all 11 child rows from the review 11 repair ledger. The last
earlier open finding was carried into review 11 as R10-F1. Earlier reviews
contain no human rulings, and the spec's captured-manifest and advisory-only
rulings still apply. [Review 11](review-11.md),
[repair ledger](log.md#finding-ledger-10), [spec rulings](spec.md)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R10-F1 — Markdown body size can hide valid documentation effects | .5, .6, .8, .10, .11, .13 | **partially fixed** | The checks below confirm the scoped retention reduction, the healthy-object full reads, and the envelope results. The user-facing full-read guidance still claims a pinned module always loads. | Correct .13. The missing-object dependency and repeated parsing are newly found sibling cases with their own findings. |
| R11-F1 — A size limit on one rename path hides successful analysis on the other | .1–.5 | **verified fixed** | All five checks below passed, including CLI replays and the same-domain controls. | None. |

| Required instance | Verification evidence |
|---|---|
| R10-F1.5 — Worktree retention | The Level 1 fixture asserts a 41-byte parser input for the tracked, edited, and untracked guides with closed frontmatter. The direct 48-guide replay reduced peak footprint from 99.3 to 7.1 MiB and kept 96 effects. Worktree identity still hashes the whole file before trimming. [Public fixture](../../change-detection/lib/tests/l1/document_headers.rs#L478), [worktree capture](../../change-detection/lib/src/capture/worktree.rs#L413) |
| R10-F1.6 — Staged and committed retention | The same fixture checked both Git-backed modes. The shared cache reused the header and the 48-guide runs peaked at 6.5 MiB staged and 6.4 MiB in commits, with 96 effects each. [Object cache](../../change-detection/lib/src/capture/snapshot.rs#L84), [measurements](#measurements) |
| R10-F1.8 — Other full readers and shared object IDs | All seven parse-sharing tests passed. The cache preserves `Full` when a Markdown alias is also available, and its full reader can load an object from a header-only entry. The committed sample and five staged Rust controls kept their substantive output. [Cache](../../change-detection/lib/src/capture/snapshot.rs#L60), [public tests](../../change-detection/lib/tests/l1/parse_sharing.rs) |
| R10-F1.10 — Rust module at a Markdown path | The short pinned and disk-only fixtures passed, including the disk-only closed-envelope limit. The CLI replay found `notes::deep::probe` in all three modes for the intact pinned module padded to about 1.01 MiB. At 9 MiB, all modes correctly reported the existing Cargo limit on both sides. The unavailable-object route is a newly found sibling. [Module fixtures](../../change-detection/lib/tests/l1/document_headers.rs#L400), [R12-F1](#r12-f1-high-a-referenced-git-blob-can-replace-readable-worktree-module-bytes) |
| R10-F1.11 — Envelope semantics | The 11 below- and above-window controls preserved the parser result. The Level 1 loader and direct fixtures preserved effects and locations. They check semantic equivalence. They do not count the envelope work now performed before the documentation cache, which is covered in R12-F2. [Prefix tests](../../change-detection/lib/src/documentation/tests.rs#L751), [R12-F2](#r12-f2-medium-markdown-capture-scans-bodies-and-repeats-frontmatter-parsing) |
| R10-F1.13 — Retention and full-read guidance | The overview and skill now acknowledge the identity read and module exception. The report still says full reads from Git happen “Always.” The 9 MiB probe and the explicit Cargo read cap contradict that. [Report](../../change-detection/docs/report.md#limits-and-diagnostics), [Cargo module reader](../../change-detection/lib/src/cargo/targets.rs#L287) |
| R11-F1.1 — Unsupported config rename paths | The Level 1 fixtures and CLI replay kept the exact rename, `markdown_frontmatter`, and a size limit on only the oversized `.md.disabled` or `.txt` endpoint. [Public tests](../../change-detection/lib/tests/l1/document_headers.rs#L199) |
| R11-F1.2 — Unsupported language and Rust rename paths | The `.py` and `.rs` replays kept the Markdown effect on its own side. The public tests verify no source records from the oversized peer. [Public tests](../../change-detection/lib/tests/l1/document_headers.rs#L270) |
| R11-F1.3 — Config, manifest, and lockfile rename paths | The `.json`, `.toml`, `.yml`, `Cargo.toml`, and `Cargo.lock` cases kept the Markdown label and the scoped size limit. The tests check for spurious detail from each oversized endpoint. [Public tests](../../change-detection/lib/tests/l1/document_headers.rs#L270) |
| R11-F1.4 — Same-domain and short-body controls | A large Markdown-to-Markdown rename kept both effects, a short cross-extension rename kept the label, and two oversized full readers gave `file_level` with two limits. The large-to-small same-domain JSON change suppressed the one-sided diff. [Controls](../../change-detection/lib/tests/l1/document_headers.rs#L316) |
| R11-F1.5 — Documentation matcher and output projections | JSON exposes the label, the Markdown effect, and a side-specific limit. The staged plain projection keeps the effect and limit. The CLI wiring fixture passed. [CLI test](../../change-detection/cli/tests/l1/loaders.rs) |

## Verification and spec coverage

On macOS, `just test` in `change-detection/` passed all 799 Level 1
cases in 20.057 seconds of nextest time. There were zero skips and zero
cases at or above five seconds. The longest took 2.144 seconds.
`just lint` passed both crates. `just check-tier-coverage change-detection`
reported zero stranded tests. The library and CLI both declare the
integration binary that selects the repair's tests. [Library targets](../../change-detection/lib/Cargo.toml),
[CLI targets](../../change-detection/cli/Cargo.toml)

| User-facing requirement | Verification level and result |
|---|---|
| Worktree, staged, and direct commit comparisons | Level 1 Git and CLI fixtures check staged bytes independent of disk, restored edits, unborn and conflicted repositories, ambiguous renames, entry modes, symlinks, submodules, and deterministic clean/dirty comparisons. Missing/corrupt Git-backed controls pass. The additional worktree probe exposed the source-selection gap in R12-F1. [Capture tests](../../change-detection/lib/tests/l1/capture.rs), [CLI tests](../../change-detection/cli/tests/l1/cli.rs) |
| Configuration, Cargo membership and dependencies | Level 1 public results cover scalar types, order, literal keys, malformed inputs, old/new manifests and owners, dependency inheritance, lockfile identity, and reverse dependency cycles. CLI cases check locations and keep raw values, parser text, and source URL credentials out of the two projections. [Analysis](../../change-detection/lib/tests/l1/analysis.rs), [robustness](../../change-detection/lib/tests/l1/robustness.rs), [CLI tests](../../change-detection/cli/tests/l1/loaders.rs) |
| Rust declarations and test candidates | Level 1 fixtures check mixed roles, duplicate declarations, unassigned ranges, macro and generated-code limits, file-local effects, side-local identities, and shared placement reads. Direct tests preserve healthy object and disk-only placements and expose the failed reload case. [Declarations](../../change-detection/lib/tests/l1/declaration_spans.rs), [placements](../../change-detection/lib/tests/l1/test_identities.rs), [parse sharing](../../change-detection/lib/tests/l1/parse_sharing.rs) |
| Documentation | Level 1 coverage includes unchanged guides, removed declarations, mixed-validity fields, deleted targets, edited manifests, and legacy Sniff matching. Header and rename cases cover all three modes. The effects and diagnostics are correct for the tested envelopes. The extra capture work falls outside the existing parse counter. [Acceptance fixture](../../change-detection/lib/tests/l1/analysis.rs#L859), [header tests](../../change-detection/lib/tests/l1/document_headers.rs) |
| Test-input facts and advisory delivery | Level 1 fixtures check embedded files, Markdown transclusions, shared helpers, declared cross-package paths, and prompt exclusions. The advisory entry point schedules no work and publishes no passing evidence. The recorded savings study ended with `insufficient-data`, the author's accepted endpoint. [Analysis](../../change-detection/lib/tests/l1/analysis.rs), [entry point](../../change-detection/lib/src/lib.rs), [study](implementation-log.md#potential-savings-study-task-measure-potential-savings) |
| JSON, plain output, and failure signaling | Level 1 tests validate report shape, stream separation, safe diagnostics, exit status, and distinction between completed and incomplete reports. These requirements concern output data and exit codes. They require neither terminal-emulator interaction nor OS keyboard events. [Schema](../../change-detection/docs/change-report-v1.schema.json), [CLI tests](../../change-detection/cli/tests/l1/cli.rs) |

### Measurements

I rebuilt the dev-profile CLI and repeated review 11's fixture scripts
using `/usr/bin/time -l`. Columns show peak footprint in MiB, in the order
worktree, staged, and commits. Every case produced two effects per guide
and completed.

| Guides | Review 11 | Review 12 |
|---|---:|---:|
| 24 short | 4.2 / 3.9 / 3.9 | 4.2 / 4.0 / 4.0 |
| 48 short | 4.5 / 4.1 / 3.9 | 4.4 / 4.2 / 4.0 |
| 24 at about 947 KiB | 50.7 / 28.0 / 28.0 | 7.8 / 8.1 / 7.8 |
| 48 at about 947 KiB | 99.3 / 50.7 / 50.6 | 7.1 / 6.5 / 6.4 |
| 48 at about 1.9 MiB | 10.4 / 8.5 / 6.4 | 8.9 / 8.8 / 8.3 |
| 24 at about 3.8 MiB | 12.4 / 8.7 / 8.7 | 8.9 / 8.3 / 8.3 |
| 48 at about 3.8 MiB | 12.9 / 8.8 / 8.7 | 9.0 / 8.8 / 8.7 |

The `change repo --base '75c6281ee^' --head 75c6281ee --json` sample
took 60.97 seconds and peaked at 413.7 MiB. Review 11 measured
60.03 seconds and 504.1 MiB. The repair recorded 58.03 seconds and
387.1 MiB. All three outputs were 1,077,345 bytes. Comparing the review
11 and review 12 JSON showed only the new analyzer version and its
comparison identity change. The five staged Rust controls ran in 25,
75, 75, 25, and 16 ms for the small edit, ordinary tree, build-script
tree, cross-package import, and JSON edit respectively. Changed paths,
declaration counts, and placements held. These replays show no material
performance regression on the earlier samples. [Review 11 measurements](review-11.md#measurements),
[repair measurements](log.md#finding-ledger-10)

## Input Robustness Matrix

Invalid configuration and frontmatter produce located diagnostics where a
location is available. Unsupported detail stays scoped to its original path
or origin. The repair adds a header selection pass and changes where full
Markdown-path reads come from. The strict config, Cargo, and documentation
field validators still supply the public outcomes.

- **TOML, JSON, and YAML.** The existing public matrix checks duplicate
  keys, trailing or invalid content, and loader-specific syntax such as
  YAML null, aliases, and additional documents. The config result
  preserves meaningful empty collections and nulls. Cargo's separate
  validators distinguish absent, empty, invalid whole fields and invalid
  members, preserving valid regions and reporting uncertain ones.
  Cargo manifests and lockfiles share the TOML loader. [Public matrix](../../change-detection/lib/tests/l1/robustness.rs),
  [Cargo shape validators](../../change-detection/lib/src/cargo/shape.rs)
- **Markdown frontmatter.** The header tests check BOM, LF, CRLF, lone
  CR, invalid UTF-8, missing and near-miss fences, and overflow. The
  public tests cover duplicate keys, trailing invalid data, additional
  YAML documents, and absent or empty frontmatter. Absent
  `blast_radius` means no declaration, and an empty list contributes
  zero paths. Explicit null, bare null, a wrong field type, and invalid
  elements produce diagnostics while valid siblings still match. An
  invalid `kind` leaves the matches available. The direct double-fence
  probe kept the located error but revealed duplicate parsing before the
  field validator. [Envelope tests](../../change-detection/lib/src/documentation/tests.rs#L751),
  [public field cases](../../change-detection/lib/tests/l1/robustness.rs#L2404),
  [CLI wiring](../../change-detection/cli/tests/l1/loaders.rs)
- I checked the defaults, discarded parse errors, and filtered members
  at the changed boundary. The relevant optional value is the decoded
  prefix used for the envelope decision. The code preserves existing
  invalid-UTF-8 outcomes. The new issue is where and how often it
  invokes the envelope helper. [Prefix and strict reader](../../change-detection/lib/src/documentation/frontmatter.rs#L90)

## Unblocked Findings

### R12-F1 (high): A referenced Git blob can replace readable worktree module bytes

**Authority — spec.** “Take package ownership and dependency inputs from the
same side as the file being analyzed” and “Capture input bytes once per
side and reuse them throughout the report.” The default comparison uses
“final on-disk bytes with `HEAD`.” I staged a short `src/notes.md` update
in the existing literal Rust module fixture and edited the test
`notes::deep::probe`. Removing or corrupting only the staged module blob
left its exact bytes on disk and the old module blob intact. The worktree
report nevertheless returned a new-side Git read error and a test
observation without the established new-side module path. The old-side
placement remained available. [Comparison inputs](spec.md#comparison-inputs),
[public module fixture](../../change-detection/lib/tests/l1/document_headers.rs#L400)

The defect class is treating a blob ID named by Git as proof that Git can
supply bytes already read from the worktree. In the `change-detection`
library, [`capture_worktree`](../../change-detection/lib/src/capture.rs#L501)
records a local file's captured bytes and how to read them later. It
classifies IDs from HEAD and index entries as known. The Markdown branch
drops the bounded full copy and later asks the Git object reader to
restore it. The object ID proves equality if both copies are readable.
It gives no evidence that a backing object is available.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R12-F1.1 | Worktree capture, source selection, and Cargo placement | Valid short `notes.md` module staged and present on disk. Only its index object is removed or corrupt. | `partial`, exit 1, new-side `object_missing` or `object_unreadable`, and the new observation loses `notes::deep`. Intact control has both placements. | Preserve the established new-side placement from captured bytes. Report a Git error only where an unavailable object is required. |
| R12-F1.2 | Old and new worktree module routes | Same missing/corrupt object is still named by HEAD and the index, with the valid module present on disk. | `partial` with errors on both sides, and both placements become unknown. | Keep the independently captured new placement even if the old-side object is reported unavailable. |
| R12-F1.3 | Documentation header consumers and report outcome | Same edits with an ordinary guide, unchanged and renamed `.md` to `.md`. Also removed the disk copy as a negative control. | The disk copy yields the expected header and both effects even when the backing blob is unavailable. With no disk copy, the worktree reports the located old-side failure. | Keep the verified captured header and disclose a failure when required bytes cannot be recovered. |
| R12-F1.4 | Staged and committed snapshots | Same missing/corrupt blobs, for documentation and module cases. | Clean. Exit 1 with located object failures, and no invented placements or effects. | Preserve the Git-backed failure in both modes. |
| R12-F1.5 | Ordinary full-byte inputs and rename dispatch | Short exact renames from JSON, Rust, `Cargo.toml`, and `Cargo.lock` to `.disabled`, plus a Markdown-to-`.disabled` control, with the backing blob removed or corrupt. | The worktree routes that require the unavailable object return `partial` with a diagnostic. The intact controls use their proper labels. The Git-only modes fail, and no route claims full detail from a missing object. | Preserve the scoped old-side and analysis errors, while retaining independently captured input for any reader that needs it. |
| R12-F1.6 | Disk-only modules and size limits | Valid short unstaged module, closed-envelope disk-only control, intact pinned module just above the header window, and intact pinned module over 8 MiB. | The short and within-8-MiB Rust cases keep their placements where supported. The closed envelope and the 9 MiB full reads keep their located limits. | Keep these boundaries. |

Preserve bounded, independently captured full bytes when the worktree
cannot rely on the backing object and the bytes can still serve the
existing disk-only Rust module route. Keep the header-only path for
normal guides. A focused public test with one missing and one intact
object can check both the new-side placement and the diagnosed Git
reader. The repair does not need to extend the analysis size bounds.
[Worktree read](../../change-detection/lib/src/capture/worktree.rs#L410),
[source selection](../../change-detection/lib/src/capture.rs#L540),
[object and snapshot readers](../../change-detection/lib/src/capture/snapshot.rs#L72),
[Cargo module traversal](../../change-detection/lib/src/cargo/targets.rs#L287)

### R12-F2 (medium): Markdown capture scans bodies and repeats frontmatter parsing

**Authority — spec and plan.** The spec says “Read frontmatter only” and
“parse each distinct content once per report.” Plan rule 15 says “Read
Markdown bodies only for raw worktree equality, with no body parsing or
storage.” The capture step sends up to 1 MiB plus 4 KiB to the envelope
helper even when a three-line header is already complete. The helper
allocates offsets for every line in that input. When a guide opens with
matching four-dash fences around a valid YAML map, the same helper also
parses YAML to distinguish a frontmatter typo from a Markdown divider.
That parse now happens before the content cache and repeats in the
cached documentation reader. The report correctly identifies the
malformed header. [Spec documentation contract](spec.md#impact-reporting-and-documentation-metadata),
[plan rule 15](plan.md#necessary-rules),
[biscuit-file envelope and near-miss logic](../../biscuit-file/lib/src/frontmatter.rs#L109)

The defect class is using a whole-window envelope parser to choose which
prefix to keep. The `change-detection` library's
[`header_len`](../../change-detection/lib/src/documentation/frontmatter.rs#L167)
can use the fence boundary alone to trim a normal guide. Its current
implementation takes the same path that performs the semantic
near-miss check. I replayed one generated guide and 48 byte-identical
copies, each padded with about 947 KiB from the same CI guide. Changing
only the first and closing fence from three to four dashes changed
one or 48 valid effects to one or 48 located malformed-document
diagnostics in all three modes. The worktree case with 48 copies peaked
at 53.6 MiB for the near-miss versus 5.6 MiB for the intact fence.
Staged and commits peaked at about 6 MiB for the near-miss. The code
paths below establish parse repetition. The CLI does not expose a
counter for calls made inside the envelope helper.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R12-F2.1 | Worktree `of_unpinned` and `of_vec` | Untracked one-copy and 48-copy intact and four-dash guides. | The intact branch scans the window twice before trimming. The near-miss branch calls the helper twice per disk file and keeps the full window. | Stop at the decisive boundary without repeating the YAML decision or holding the body after a closed near-miss fence. |
| R12-F2.2 | Worktree pinned route and Git object retention | Same fixture after staging, in staged and committed modes, and worktree after the IDs become known. | Git object retention deduplicates by ID, but still scans the body window and parses the near-miss once during capture before the matcher does so again. A known worktree file also selects its prefix before the shared cache can help. | Reuse one bounded view where the ID is shared and leave the semantic diagnostic to cached analysis. |
| R12-F2.3 | Header views of already-full bytes and test snapshot | Same change to the leading fences, with a blob shared by Markdown and a full reader. | The public rename cases preserve labels. The production full-cache branch and test-only memory snapshot both call the same slicing helper and inherit its whole-window scan. | Select the view without another YAML parse. Leave the independent full reader available. |
| R12-F2.4 | Documentation matcher, limits, and projections | One and 48 copied guides, with three-dash, four-dash, and removed-fence controls. | The matcher emits the expected effect or diagnostic per path. Its content cache covers the final read only. A guide with no fence gives no effect or malformed diagnostic. | Preserve these outputs, with one semantic parse for each distinct document content. |
| R12-F2.5 | Bounded ambiguous, malformed, and overflow cases | Earlier LF, CRLF, lone CR, BOM, invalid-byte, and incomplete-fence fixtures. | The public results and prefix-equivalence controls pass. Ambiguous inputs can still consume the full bounded window. | Keep the same reported results and bounded fallback when the fence cannot be decided early. |

Use one bounded structural scan for prefix selection and defer YAML,
including the near-miss decision, to the existing cached documentation
reader. Stop after the known closing fence or a first line that rules
one out. Keep the existing window for undecidable inputs and the
separate full-byte fallback for valid disk-only Rust modules. A focused
work assertion on the intact and four-dash controls would catch the
repeated work that the current parser-input counter misses.
[Header construction](../../change-detection/lib/src/side.rs#L54),
[object-cache header view](../../change-detection/lib/src/capture/snapshot.rs#L84),
[documentation cache](../../change-detection/lib/src/documentation.rs#L53)

### R10-F1 (medium): Markdown body size can hide valid documentation effects

**Authority — spec and plan.** The spec calls for “explicit incomplete-analysis
reasons,” and plan rule 15 caps detailed analysis at “8 MiB per regular file
per side, 1 MiB of Markdown frontmatter.” The remaining issue is the
full-read guidance. It promises “Always, by reading the stored object
again” for a Markdown-path Rust module backed by Git. The public CLI
reported the legitimate 8 MiB limit on both sides in worktree, staged,
and committed modes when valid Rust source at `notes.md` was padded
to 9 MiB. It correctly withheld the nested test placement. The repair
restored the documentation effects and substantially reduced retention
in the prior fixture. [Spec](spec.md#outcome-and-delivery-boundary),
[plan rule 15](plan.md#necessary-rules),
[full-read table](../../change-detection/docs/report.md#limits-and-diagnostics)

The remaining instance is an unconditional capability claim whose
implementation is bounded.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R10-F1.13 | Report full-read table, overview, and repository skill | Intact module below the header window, just above it, and above 8 MiB, in all three modes. | The intact pinned module resolves within the full-file bound. The 9 MiB case emits a Cargo limit, despite the table's “Always.” The adjacent repository guidance states the general bound but omits it from the pinned read description. | State the 8 MiB full-reader bound and the lower capture bound for disk-only bytes. Distinguish documentation header behavior from the full reader's limit. |

Correct the guidance and the corresponding read-path comments where they
describe the exception. The cap and its observed output are correct as
implemented. [Cargo read](../../change-detection/lib/src/cargo/targets.rs#L287),
[overview](../../change-detection/docs/overview.md#limits),
[repository skill](../../.claude/skills/change-detection/SKILL.md#invariants)

## Blocked Findings

None.

## Recurrence

- **R12-F1 is a newly found sibling of R10-F1.10.** The full-read verification
  covered readable Git objects and worktree-only bytes. It missed the
  third case, where Git names the object and its copy is unavailable.
  Restore the bounded worktree fallback only where the old decision to
  drop bytes depended on the blob being readable.
  [Review 11 verification](review-11.md#previous-finding-verification)
- **R12-F2 is a newly found sibling of R10-F1.11 and repeats the shared-parse
  class in R1-F3.** The earlier performance sweep measured bytes retained
  and the final parser invocation. It missed YAML and whole-window line
  processing in prefix construction, before either counter can see the
  work. Keep the existing boundary for malformed or undecidable
  envelopes and make the prefix selection structural. No further
  malformed syntax recovery is needed.
  [Review 10 header finding](review-10.md#r10-f1-medium-markdown-body-size-can-hide-valid-documentation-effects),
  [review 1 parse-sharing finding](review-1.md#r1-f3-high-rust-module-discovery-bypasses-the-shared-parse-cache)
- **R10-F1.13 is partially repaired.** The documentation added the
  full-read exception requested in review 11. Its new unconditional
  wording misses the full reader's existing cap.
  [Review 11 retention finding](review-11.md#r10-f1-medium-markdown-body-size-can-hide-valid-documentation-effects)

## Implementation-record correction

I corrected the repair log's unconditional pinned-module size claim and
qualified the closed-header retention claim. Direct CLI probes established
the 8 MiB limit and the distinct treatment of disk-only guides without a
completed envelope. [Dated correction](log.md#record-correction-2026-11-29-review-12)
