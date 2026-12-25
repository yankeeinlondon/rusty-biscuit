---
$schema: feature-review.yaml
ready: false
findings:
  - 'R4-F1 (high): Staging-only paths trigger effects in the worktree comparison'
  - 'R4-F2 (medium): Comparison identity omits native interpretation of relative documentation paths'
  - 'R4-F3 (medium): Inherited dependency diagnostics point to the wrong manifest field or span'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-28T01:47:01-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-4.md
previous: 2026-10-26-change-detection/review-3.md
next: 2026-10-26-change-detection/review-5.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: antigravity/gemini-4-neon
---

# Review 4 of Change Detection

Three findings block production readiness. A worktree report can list effects
for changes that exist only in the index. The review also found a comparison
identity shared by two different documentation analyses and incorrect
locations on diagnostics from inherited Cargo dependencies. All three
repairs fit the advisory reporting scope.

## Previous Finding Verification

I checked review 3 and its repair ledger before reviewing new work. The
earlier reviews contain no Human rulings or open blocked findings. The spec's
decisions to read manifests from the captured sides and finish at advisory
reporting remain in effect. The savings study recorded insufficient data,
which closes automatic test selection for this feature.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1 — Incomplete Rust spans hide declaration and implementation changes | R1-F1.1–.15 | **verified fixed** | The source comparison consumes the complete Tree Hugger spans. The declaration span suite passed, including constants, fields, variants, implementation headers, and changed ranges and relationships. [Public span tests](../../change-detection/lib/tests/l1/declaration_spans.rs) | None. |
| R1-F2 — Attribute normalization erases meaningful literal changes | R1-F2.1–.13 | **verified fixed** | Literal-aware normalization and the complete-text fallback preserve edits even when normalized facets agree. The declaration text and source comparison tests passed again. [Public text tests](../../change-detection/lib/tests/l1/declaration_text.rs) | None. |
| R1-F3 — Rust module discovery bypasses the shared parse cache | R1-F3.1–.7 | **verified fixed** | Cargo module discovery uses the same Rust cache as source comparison. The three public parse-log tests passed again across sides, shared modules, and the configuration and documentation controls. [Parse-sharing tests](../../change-detection/lib/tests/l1/parse_sharing.rs) | None. |
| R1-F4 — Cargo validation failures become authoritative empty or missing facts | R1-F4.1–.16 | **verified fixed** | The feature-list, rejected-scalar, membership, and lock-row tests passed again. Lock comparison still checks whether the opposite side rules out a row before inferring addition, removal, or pairing. [Robustness tests](../../change-detection/lib/tests/l1/robustness.rs) | None. The Cargo diagnostic defect below concerns location information for an already-reported failure. |
| R1-F5 — Published caller-skill links do not resolve after installation | R1-F5.1–.7 | **verified fixed** | Review 2 checked every installed bundle. A fresh temporary publication of the change-detection bundle passed the link checks and its schema matches the source byte for byte. [Review 2 verification](review-2.md#previous-finding-verification) | None. |
| R2-F1 — Unreadable manifest regions become dependency additions or removals | R2-F1.1–.26 | **verified fixed** | The full manifest-region suite passed in both comparison directions, including the injected read failure and valid sibling controls. The CLI test also confirmed the summary only counts established dependency changes. [Region tests](../../change-detection/lib/tests/l1/manifest_regions.rs), [CLI loader tests](../../change-detection/cli/tests/l1/loaders.rs) | None. |
| R3-F1 — Comparison identity omits root-sensitive documentation interpretation | R3-F1.1–.13, checked below | **verified fixed** | The analysis binds rooted path normalization in every comparison mode. The checked-in guidance and installed copy describe that input. The fresh test run and independent CLI comparisons verified the rooted cases. | None of the requested rooted cases remains. R4-F2 covers a sibling involving native parsing of relative paths. |

| Required instance | Verification evidence | Result |
|---|---|---|
| R3-F1.1 — Old-side rooted declaration | An old-only absolute entry produces one old-side effect in the original checkout. Relocating changes the effect and comparison ID. The old-only public test passed. | Fixed |
| R3-F1.2 — New-side rooted declaration | The new-only fixture gives the corresponding new-side effect and distinct ID. The new-only public test passed. | Fixed |
| R3-F1.3 — Both-sides diagnostics | Relocation of a declaration on both sides merges the rejection into one `blast_radius_invalid_entry` diagnostic with side `both`. The unchanged-target control also changes the ID when relocation changes only the diagnostic. | Fixed |
| R3-F1.4 — Committed mode | The original checkout and relocated copy of the same commits have equal side inventories and different comparison IDs. | Fixed |
| R3-F1.5 — Staged mode | The original and relocated checkouts have equal HEAD and index inventories and different comparison IDs. | Fixed |
| R3-F1.6 — Worktree mode | The original and relocated checkouts have equal HEAD and worktree inventories and different comparison IDs. | Fixed |
| R3-F1.7 — Bare repository | The bare comparison rejects the absolute path and shares the relocated ID. Its comparison ID differs from the original checkout's. | Fixed |
| R3-F1.8 — Identity assembly | The comparison ID includes the interpreted rooted declarations when present. Incomplete reports omit the comparison ID, and the public tests check that local absolute path text stays out of the serialized output. [Identity builder](../../change-detection/lib/src/capture/identity.rs#L140), [report assembly](../../change-detection/lib/src/lib.rs#L339) | Fixed |
| R3-F1.9 — Relative and dot-segment control | `./src/./lib.rs` produces equal identities and equal effects across the original and relocated checkouts in all modes, and in the bare committed comparison. | Clean |
| R3-F1.10 — Root-independent analyzers | The public tests compare full file and Rust declaration results across contexts. Config and Cargo consume captured bytes and repository-relative paths. | Clean |
| R3-F1.11 — Side inventory identities | Both side IDs agree across relocations even where the comparison ID and documentation results differ. | Clean |
| R3-F1.12 — Supplied test-input facts | The public test changes the supplied facts alongside a rooted declaration and observes a different comparison ID. | Clean |
| R3-F1.13 — Guidance and published schema | Code comments, the overview, report reference, schema description, and package skill describe the rooted normalization input. I checked the installed bundle and a fresh temporary publication. R4-F2 identifies a separate portability claim to correct alongside the remaining identity behavior. [Report reference](../../change-detection/docs/report.md#comparison-and-identities), [schema](../../change-detection/docs/change-report-v1.schema.json) | Fixed for the required rooted case |

The ten public identity tests passed. The CLI verification used fixed Git
commits, then copied the repository and index before the head commit for the
local modes. The fixtures used one documentation path spelling per control,
plus a rooted path to an unchanged file. [Public identity tests](../../change-detection/lib/tests/l1/root_interpretation.rs)

## Verification and spec coverage

- `just test` in `change-detection/` ran 494 tests across four binaries.
  All passed, zero were skipped, and none reached five seconds. Nextest
  execution took 10.319 seconds.
- `just lint` passed for the library and CLI. `just check-tier-coverage
  change-detection` listed zero stranded tests. Both crates declare their
  consolidated Level 1 binaries, and the public fixture modules were present
  in the run.
- `just test captured_` in `tree-hugger/` ran eight tests. All passed,
  with 5,826 outside the filter and none reaching five seconds. Nextest
  execution took 0.377 seconds. The recipe took 4 minutes 25 seconds,
  chiefly before test execution.
- A fresh `just publish-skills` to a temporary destination passed its link
  checks. The published JSON schema matched the source.

| User-facing requirement | Verification level and evidence | Result |
|---|---|---|
| Worktree, index and committed capture, unborn repositories, conflicts and required read failures | Level 1 public fixtures with real temporary Git repositories and deterministic capture hooks | Capture and outcome checks pass. Effect consumers have R4-F1. |
| Dirty-checkout independence, rename pairing, file modes, symlinks, submodules and byte-native paths | Level 1 public capture fixtures, including Git objects that the host cannot materialize | Appropriate coverage for capture. |
| Rust declarations, facets, tests, mixed roles, changed ranges and uncertainty | Level 1 public source analysis and Tree Hugger extraction tests | Prior repairs remain verified. |
| Configuration scalars, literal keys, array order, locations and redaction | Level 1 structural comparison matrix plus subprocess tests of JSON and text streams | Appropriate coverage for ordinary configuration. Cargo's inherited source diagnostics have R4-F3. |
| Captured workspace membership, dependency fields, lockfile changes, old-side relationships, transitive routes and cycles | Level 1 Cargo and impact fixtures plus fresh CLI controls | Structural and graph controls pass. R4-F3 affects invalid inherited source locations. |
| Documentation candidates from unchanged and changed documents, removed declarations, malformed siblings, deleted files, manifest matches and legacy Sniff projection | Level 1 public matching and parser tests plus fresh CLI comparisons | Existing acceptance fixtures pass. R4-F1 and R4-F2 expose additional cases. |
| Deterministic identities, JSON schema, arguments, streams and outcomes | Level 1 repeatability, public identity, and CLI tests plus same-object comparisons | Rooted relocation is verified. R4-F2 records an omitted input to the comparison ID. |
| Test-input evidence for the captured side and declared cross-package inputs | Level 1 public fact-binding and impact tests plus restored-path comparisons | R4-F1 affects which paths are offered to both consumers. |
| Shared parses and advisory-only delivery | Level 1 parser invocation logs, inspected report path and recorded savings study | Shared parses verified. The request path stops at the advisory report. |

The CLI's acceptance criteria concern data, streams, and process exit codes.
Level 1 observes each of those boundaries. No requirement depends on a
terminal emulator's rendering or on operating-system input events. Cross-OS
CI is independent of this review's readiness decision.

## Input Robustness Matrix

The default is a located diagnostic for invalid input and a limit when
the corresponding facts cannot be established. The command preserves
the file row and facts from independent analyzers when possible. It runs
no repository code and publishes no evidence.

The exceptions remain deliberate. JSON and YAML null are ordinary
configuration values. Cargo uses field-specific defaults on absence,
distinguishes empty declarations from invalid ones, and retains valid
siblings in lists and records where it can establish them. A malformed
dependency region or lock record keeps the relevant absence uncertain.
Documentation retains usable entries alongside invalid or empty elements.

I checked the public tests for the TOML, JSON, YAML and Markdown-frontmatter
loaders, including duplicate keys, trailing or additional documents,
format-specific syntax and UTF-8 boundaries. I also checked the shared
Cargo validators and downstream consumers for defaults, optional-field
collapse, filtered string projections and ignored parse failures. The
manifest-region and lockfile suites exercise rejection and comparison in
both directions. R4-F3 is the new located-error failure. Its instance table
covers the valid, absent, invalid-shape and source-locator paths that share
the failing diagnostic code, along with the independent lockfile reader.

## Unblocked Findings

### R4-F1 (high): Staging-only paths trigger effects in the worktree comparison

**Authority — spec.** The default mode must “compare final on-disk bytes
with `HEAD`.” Documentation matches “any changed path” on its own side,
and test-input relationships describe what may be affected by a changed
input. Worktree capture correctly preserves a staged edit undone on disk
as `unchanged_on_disk`. The documentation and test-input consumers receive
that inventory row as a change, including when the staged path is absent
from both sides. [Comparison inputs and impact reporting](spec.md#comparison-inputs), [documentation matcher](../../change-detection/lib/src/documentation.rs#L141), [effect assembly](../../change-detection/lib/src/lib.rs#L340)

The defect class is treating a row retained to explain staging as a content
change when deciding which effects to report.

Starting with the restored-edit capture fixture, I added an unchanged
guide declaring `src/lib.rs` and `src/added.rs`, plus a dependent package
whose `source-inputs` named both paths. I staged a modification of the first
and an addition of the second, then restored the first and deleted the
second on disk. `change repo --staged --json` observed the staged changes.
`change repo --json` correctly returned two `unchanged_on_disk` rows but
still attached document and declared-input effects to both rows on both
sides. The absent path also lost the unresolved-target limit for its
declaration.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R4-F1.1 | File inventory and per-file analysis | Restored edit and undone addition | Clean. Two staging rows survive. Equal bytes, or no entry on either side, produce no structured change. | Keep staging information and the file rows. |
| R4-F1.2 | Documentation matcher on old and new sides | Same guide declares the restored edit and the absent addition | Four effects. The addition absent on both sides also skips `blast_radius_unresolved`. | Zero change effects. Continue normal target-existence checks for each declaration. |
| R4-F1.3 | Declared Cargo `source-inputs` effects | Dependent package declares both paths | Four `candidate` effects. | Neither path triggers the candidate. |
| R4-F1.4 | Supplied test-input relationship and completeness decisions | Exact-side facts cover a restored path, or omit staging-only paths | A temporary program using the public API observed four `test_input` effects with covering references and four `test_input_facts_incomplete` limits with empty coverage. The staged control reported three effects or three limits for the actual staged paths. [Fact binding](../../change-detection/lib/src/impact.rs#L208) | Staging-only paths need no coverage and cannot produce a test-input effect for this comparison. |
| R4-F1.5 | Reverse Cargo consumers and file-local Rust effects | Same restored changes, with a declared path dependency and a changed staged Rust body | Clean. The worktree report has no Cargo-dependent or file-local effects. | Keep using final disk bytes to decide these effects. |
| R4-F1.6 | Human summary and effect listing | Same comparison through `--plain` | “2 changed files: 2 unchanged on disk” and eight effects. | Count or label the staging-only rows accurately and show only effects of the compared content. |
| R4-F1.7 | Positive control in staged comparison | Same HEAD and index, with disk restored | Clean. Both paths have effects where present in the compared sides. The added path has no old-side effect. | Retain staged effects and the old-side behavior for genuine deletions and renames. |

Use one set of actual changed paths per side, excluding
`unchanged_on_disk` rows, when selecting path-driven effects. The full
file inventory and staging data remain available for display. Extend the
existing Level 1 restored-edit and undone-addition coverage to check the
public relationships, supplied-facts completeness, documentation limits,
and the plain summary. [Capture controls](../../change-detection/lib/tests/l1/capture.rs#L830)

### R4-F2 (medium): Comparison identity omits native interpretation of relative documentation paths

**Authority — spec.** Comparison context must record “identities of the
captured inputs that affect the report.” The library uses Sniff's native
path interpretation, so the same committed `blast_radius: ['src\lib.rs']`
declaration can name `src/lib.rs` on Windows and a single component with a
backslash on macOS. Both interpretations bypass the rooted-entry digest.
The same `comparison_id` can then describe an unresolved path or two
documentation effects. [Comparison inputs](spec.md#comparison-inputs), [Sniff normalization](../../sniff/lib/src/filesystem/docs.rs#L1053), [frontmatter identity selection](../../change-detection/lib/src/documentation/frontmatter.rs#L342)

The defect class is omitting context from the comparison identity when a
downstream analyzer uses that context to interpret captured input. This is
a sibling of review 3's rooted-path finding. A relative path pasted from
Windows is plausible, and the mismatch requires using the same repository
on different hosts.

I transferred the same two Git commits as a bundle to native Windows and
compared the documented path on both hosts. With the single-quoted
backslash spelling, macOS reported one `blast_radius_unresolved` limit for
both sides. Windows reported one effect per side. Both emitted comparison
ID `4f5b7e157f272b4a58f77fed8eb603b3d8b155c473e556fb5aa4f803c696527c`
and equal side inventory IDs. Changing the declaration to
`./src/./lib.rs` gave equal IDs and two effects on both hosts. The Windows
probe used the existing built CLI on the configured rig. I also checked
the current source's native path handling and identity predicate, which
take the same path for these strings.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R4-F2.1 | Old and new documentation parsing and projection | `src\lib.rs` on both sides | Same non-rooted branch on both hosts. Windows matches the changed path on both sides. macOS reports an unresolved declaration. | Bind the interpretation used on each side. |
| R4-F2.2 | Drive-prefixed path classification | `C:src/lib.rs` | macOS treats it as an unresolved Git-relative name. Windows interprets a drive prefix, which the matcher rejects as an invalid entry. A drive-relative prefix is neither absolute nor rooted and receives no digest. | Bind differing interpretations of this spelling as well. |
| R4-F2.3 | Committed comparison ID | Same Git bundle and relative backslash spelling | Equal side inventories and comparison ID with different documentation effects. | Keep the captured side identities and distinguish differing analyses. |
| R4-F2.4 | Staged and worktree IDs | Same fixture HEAD, index and disk contents on both hosts | Both modes give equal side inventories and comparison IDs across hosts. Each reproduces the documentation mismatch for backslashes and the diagnostic mismatch for drive prefixes. | Bind interpreted paths in both modes. |
| R4-F2.5 | No-root and rooted cases | Bare copies on both hosts, then the rooted relocation control | Both native relative mismatches reproduce in bare mode with equal comparison IDs. The rooted in-checkout case correctly changes ID when relocation or removal of the root changes its meaning. | Cover the same relative interpretation without a worktree root and retain the verified rooted behavior. |
| R4-F2.6 | Portable relative-path control | `./src/./lib.rs`, same bundle | Clean. Equal side inventories and comparison ID. Two effects on both hosts. | Preserve stable IDs for portable relative entries. |
| R4-F2.7 | Other analyzers and supplied test-input options | Same captured Rust, Cargo, configuration and test-input fixtures | Clean for this class. These readers use captured bytes and byte-native repository paths. Supplied facts are already bound by their digest. | Preserve their identities. |
| R4-F2.8 | Identity guidance and cache-key use | Report reference, overview, schema and published skill describe roots as the exception | The portability claim overlooks the different analyses above. A reader using the ID as a cache key cannot distinguish them. | Describe the interpretation input and the portability conditions that hold. |

Extend the existing normalization digest to cover native path spellings
whose interpretation can change, including relative backslashes and drive
prefixes. Reuse the interpreted repository target or rejection from
documentation matching. Keep ordinary slash-separated relative paths
portable and preserve Sniff's matching behavior. Add a Level 1 fixture with
the same fixed Git objects on macOS and Windows and document how to compare
the identity outputs. Update and republish the caller guidance. This keeps
the existing JSON shape. [Identity composition](../../change-detection/lib/src/capture/identity.rs#L115), [caller guidance](../../change-detection/docs/overview.md#versions-and-identities)

### R4-F3 (medium): Inherited dependency diagnostics point to the wrong manifest field or span

**Authority — spec.** A diagnostic includes its comparison side and “path
or location when known.” Invalid inherited source definitions already have
both locations available. The change-detection package's dependency
resolver uses the workspace manifest text and path with a byte range or
field path taken from the member's declaration. For an inherited
dependency edited to contain both `git` and `path`, the report sent the
reader to line 6 of a five-line workspace manifest. The source conflict
was on line 5. [Report contract](spec.md#library-cli-and-planner-boundaries), [inherited source resolution](../../change-detection/lib/src/cargo/deps.rs#L238), [source diagnostics](../../change-detection/lib/src/cargo/deps.rs#L300)

The defect class is attributing an invalid value to a field path or source
span from a different declaration than the one containing it.

I used a workspace with one member and a valid `[workspace.dependencies]`
Git dependency. The member inherited it farther down its manifest. One
source edit per run exercised the workspace definition and the inherited
consumer. The JSON result contained the extra EOF diagnostic on the
appropriate side when I put the bad manifest on either side. Plain stderr
also printed both locations for the new-side case.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R4-F3.1 | Source conflict reached through inheritance | Workspace definition has both `path` and `git` | A second `invalid_field` is assigned to root `Cargo.toml:6:1` at EOF, with member field `dependencies.pkg.path`. Reversing sides gives the same wrong location on the old side. | Report the workspace definition's actual field and span on the correct side. |
| R4-F3.2 | Source omission for inherited Git dependencies | Workspace `git = "invalid-locator"` | Two `locator_omitted` diagnostics name one value and span. One field starts with member `dependencies`, the other has `workspace.dependencies` as one segment. | Use the actual workspace field and value span once. Keep the locator omitted. |
| R4-F3.3 | Source omission for inherited registry indexes | Workspace `registry-index = "invalid-locator"` | Same two incompatible field paths for one source value. | Use the actual workspace field and value span once. |
| R4-F3.4 | Workspace definition read directly by the resolver | Conflicting sources, omitted locator, or forbidden `optional = true` | The definition's span is in the correct manifest. Its field uses the combined `workspace.dependencies` segment. | Emit separate workspace and dependencies segments, as the shape validator does. |
| R4-F3.5 | Direct declarations in normal, development, build, and target tables | Conflicting sources in every dependency table, with and without a target condition. Also an omitted locator in the normal dependency table. | Clean for cross-manifest attribution. The span belongs to the named manifest. Locator diagnostics use the generic terminal field segment `source` for Git and registry-index values. | Preserve the declaring document and use the actual key when emitting a locator diagnostic's field path. |
| R4-F3.6 | Manifest shape validation and missing/default controls | `git = 123`, `git = ""`, absent definition, valid Git definition | Clean. The wrong type and empty string report `["workspace","dependencies","pkg","git"]` with the correct span. The missing definition gives a member-located inheritance limit. The valid definition emits no source diagnostic. | Retain these outcomes. |
| R4-F3.7 | Inherited semantic limits and rejected member overrides | External or unresolved path, and a member-local version beside `workspace = true` | Clean. Limits name the proper root and member declaration spans, and the override diagnostic points to the member. | Preserve attribution to the declaration that produced the message. |
| R4-F3.8 | Lockfile locator omission | Malformed Git locator in a valid `[[package]]` row | Clean. One diagnostic points to the correct lockfile and row. | Preserve the independent lockfile location. |
| R4-F3.9 | Text and machine projections | The inherited conflicting source | JSON carries the mismatched field and span. The shared text formatter prints the bad EOF location in stderr. | Both outputs use the same corrected diagnostic. |

Keep the declaration that supplied the source value, including its
field and span, together with its manifest when classifying it. Use the
member declaration when the dependency resolution produces a
member-specific limit. This lets identical definition diagnostics collapse
and keeps the same error codes and JSON shape. A public-result test can
assert the correct field and location with the two manifests using
deliberately different offsets. [Cargo shape diagnostics](../../change-detection/lib/src/cargo/shape.rs#L65), [text diagnostics](../../change-detection/cli/src/render.rs#L305)

## Blocked Findings

None.

## Recurrence

R4-F2 is a newly found sibling of **R3-F1, Comparison identity omits
root-sensitive documentation interpretation** in [review 3](review-3.md#r3-f1-medium-comparison-identity-omits-root-sensitive-documentation-interpretation).
That repair verified rooted normalization and same-host relative relocation.
Its sweep should also have followed native interpretation from the Sniff
parser into target matching, diagnostics and identity hashing for relative
backslash and drive-prefix spellings. The rooted cases remain fixed. R4-F2's
table covers both native spellings, all comparison modes, the no-root path,
portable controls, and the caller's interpretation of the ID. This is
medium priority because the mismatch requires a native spelling and a
comparison across hosts.

R4-F1 concerns which captured paths count as changes for effects. The earlier
Cargo findings concerned invalid input that an absence decision treated as
known. R4-F3 concerns the location of an already emitted diagnostic, so
the earlier Cargo validation repairs remain verified. Neither new class
recurs in reviews 1 through 3.

## Implementation-record corrections

The iteration 3 repair log now limits its portability claim to the
slash-separated relative paths exercised by the tests. The same fixed
commits with a native backslash declaration produced different reports on
macOS and Windows while sharing a comparison ID. The correction records the
observed behavior.
[Repair log](log.md#record-correction-2026-11-28)
