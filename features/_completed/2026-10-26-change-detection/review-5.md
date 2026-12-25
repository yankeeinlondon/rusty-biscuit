---
$schema: feature-review.yaml
ready: false
findings:
  - 'R5-F1 (high): A circular Rust module path prevents the report from finishing'
  - 'R5-F2 (high): Renames can hide analysis required by one of the two paths'
  - 'R5-F3 (high): Rejected Cargo dependencies can establish membership or a dependency edge'
  - 'R5-F4 (medium): Cargo dependency diagnostics can point away from the written field'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-28T19:04:09-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
implemented_by: antigravity/gemini-4-neon
log: '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md'
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-5.md
previous: 2026-10-26-change-detection/review-4.md
next: 2026-10-26-change-detection/review-6.md
---

# Review 5 of Change Detection

Four findings block production readiness. The three findings from review 4
pass their original checks. This review reproduced a report that stalls on a
circular Rust module declaration, missing observations after a rename, and two
Cargo defects involving invalid dependency declarations.

## Previous Finding Verification

I checked the review 4 ledger against the implementation and ran its
assertions through the current Level 1 suite. Reviews 1 through 4 contain no
Human rulings. The spec's decisions to read manifests from the captured sides
and finish at advisory reporting still apply. The savings study's recorded
`insufficient-data` result closes automatic test selection for this feature.
[Review 4 ledger](log.md#finding-ledger-3), [spec decisions](spec.md#outcome-and-delivery-boundary), [savings study](implementation-log.md#potential-savings-study-task-measure-potential-savings)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R4-F1 — Staging-only paths trigger effects in the worktree comparison | R4-F1.1–.7 | **verified fixed** | The public fixture checks both staging-only rows and their retained staged entries, the absent target's documentation limit, and the absence of document, declared input, Cargo and file-local effects. Covered and uncovered facts assert zero staging-only effects and coverage requirements. The staged positive control, deletion and rename controls, and plain summary tests passed. [Capture tests](../../change-detection/lib/tests/l1/capture.rs), [CLI tests](../../change-detection/cli/tests/l1/cli.rs) | None. |
| R4-F2 — Comparison identity omits native interpretation of relative documentation paths | R4-F2.1–.8, plus ledger sibling .9 | **verified fixed** | Backslash, drive-prefix and dot-prefixed drive controls assert side-local results and distinct native identity inputs. The macOS tests covered committed, staged, worktree and bare comparisons, with rooted relocation, portable slash controls, side inventory IDs and supplied facts. I inspected the native path branch and the tests' Windows assertions. A fresh temporary publication verified the updated caller guidance and byte-identical schema. [Identity tests](../../change-detection/lib/tests/l1/root_interpretation.rs), [interpretation selection](../../change-detection/lib/src/documentation/frontmatter.rs), [report contract](../../change-detection/docs/report.md#comparison-and-identities) | None. The repair log records the native Windows run. This review reran the suite on macOS. |
| R4-F3 — Inherited dependency diagnostics point to the wrong manifest field or span | R4-F3.1–.9 | **verified fixed** | Public tests verify inherited source conflicts in both directions, both omitted locator keys, workspace field segments, all six direct dependency table variants, valid and invalid shape controls, member-specific limits and overrides, and the independent lockfile locator. The CLI test verifies the single correct workspace location in JSON and stderr. The source resolver uses the same declaring document and declaration for the source span. [Cargo matrix](../../change-detection/lib/tests/l1/robustness.rs), [CLI loader tests](../../change-detection/cli/tests/l1/loaders.rs), [dependency resolver](../../change-detection/lib/src/cargo/deps.rs) | None of the required cases remains. R5-F4 covers semantic diagnostics and multiline inputs the earlier sweep missed. |
| R1-F1 — Incomplete Rust spans hide declaration and implementation changes | R1-F1.1–.15 | **verified fixed** | The declaration-span suite passed for constants, fields, variants, implementation headers, changed ranges and relationships. [Span tests](../../change-detection/lib/tests/l1/declaration_spans.rs) | None. |
| R1-F2 — Attribute normalization erases meaningful literal changes | R1-F2.1–.13 | **verified fixed** | The declaration-text and source suites passed for literal whitespace, facet edits and the complete-text fallback. [Text tests](../../change-detection/lib/tests/l1/declaration_text.rs) | None. |
| R1-F3 — Rust module discovery bypasses the shared parse cache | R1-F3.1–.7 | **verified fixed** | Parse logs show one extraction per distinct captured content, including files shared by targets and sides. The configuration and documentation controls also passed. [Parse-sharing tests](../../change-detection/lib/tests/l1/parse_sharing.rs) | None. R5-F1 concerns traversal after extraction. |
| R1-F4 — Cargo validation failures become authoritative empty or missing facts | R1-F4.1–.16 | **verified fixed** | Feature-list, rejected-scalar, membership-shape and lockfile cases passed. Rejected package and version values compare differently from absent values. [Robustness tests](../../change-detection/lib/tests/l1/robustness.rs) | None of the required cases remains. R5-F3 follows rejected fields into additional decisions about internal targets and automatic membership. |
| R1-F5 — Published caller-skill links do not resolve after installation | R1-F5.1–.7 | **verified fixed** | Review 2 checked all four installed bundles. I republished the changed bundle into a temporary directory and checked its links, report guidance and bundled schema. [Review 2 verification](review-2.md#previous-finding-verification) | None. |
| R2-F1 — Unreadable manifest regions become dependency additions or removals | R2-F1.1–.26 | **verified fixed** | The manifest-region matrix passed in both directions, including an injected read failure and valid siblings. The CLI still counts only established changes. [Manifest-region tests](../../change-detection/lib/tests/l1/manifest_regions.rs), [CLI loader tests](../../change-detection/cli/tests/l1/loaders.rs) | None. |
| R3-F1 — Comparison identity omits root-sensitive documentation interpretation | R3-F1.1–.13 | **verified fixed** | Rooted, relocated and bare controls passed in the applicable modes, along with the supplied-fact and unchanged-target diagnostic controls. [Identity tests](../../change-detection/lib/tests/l1/root_interpretation.rs) | None. |

## Verification and spec coverage

- `just test` ran 520 Level 1 tests across four binaries on macOS. All passed,
  zero were skipped, and none reached five seconds. Nextest execution took
  12.473 seconds. `just lint` passed for both crates and
  `just check-tier-coverage change-detection` found zero stranded tests.
- The change-detection caller skill published to a temporary directory with
  verified links. Its bundled JSON schema matched the source byte for byte.
- I ran `target/debug/change` against disposable Git repositories based on the
  public capture, analyzer and loader fixtures. The findings give the probes
  and their positive controls.

| User-facing requirement | Verification level and evidence | Result |
|---|---|---|
| Worktree, index and committed capture, unborn repositories, conflicts, required read failures and stable report identities | Level 1 public Git fixtures and capture hooks, plus CLI argument, outcome and stream tests | Appropriate. Rename capture retains both paths. R5-F2 concerns analysis after capture. |
| Byte-native paths, ambiguous renames, executable modes, symlinks and submodules | Level 1 public capture tests, including Git objects for paths a host may be unable to materialize | Appropriate for capture. |
| Rust declarations, mixed roles, test identities, local references and unsupported source behavior | Level 1 Tree Hugger extraction and public change-detection tests, plus CLI module and rename probes | Circular module lookup and path-specific observations need coverage under R5-F1 and R5-F2. |
| Structural config changes, duplicate keys, malformed inputs, redaction and locations | Level 1 public loader matrix and CLI output checks | Ordinary cases pass. R5-F2 identifies paths that bypass the loaders. |
| Cargo membership, inheritance, lockfiles, old-side and transitive effects | Level 1 public Cargo and impact tests and CLI fixtures | Dependency graph cycles pass. The findings cover the separate module walk, lockfile routing, invalid target decisions and diagnostic locations. |
| Documentation candidates, removed declarations, changed manifests and compatibility with Sniff's existing matching | Level 1 public tests and native path-interpretation fixtures | The candidate matcher reads each document on its own captured side. R5-F2 affects the file classification. |
| Supplied test-input facts, declared source inputs and advisory-only operation | Level 1 public fact-binding, impact, stream and read-only capture tests | The CLI's request path ends at the advisory report. |

Level 1 observes the fields, diagnostics, stdout, stderr and exit status
promised here. These requirements do not depend on terminal-emulator rendering
or OS keyboard events. This review's fresh run supplied macOS evidence.

## Input Robustness Matrix

Invalid inputs normally yield located diagnostics and a limit when a fact
cannot be established. Independent analyzers keep their observations. The
command runs no repository code and publishes no evidence. JSON and YAML null
are valid configuration values. Cargo uses field-specific defaults on absence
and diagnoses rejected array elements while preserving usable siblings.
Empty mappings and lists are explicit values. TOML has no null. Markdown
frontmatter treats an absent declaration as ordinary, an empty list as zero
targets, and a written null as an invalid field.

I checked the public-result tests for the TOML, JSON, YAML and Markdown
frontmatter loaders, including duplicate keys, trailing or additional
documents and format-specific syntax. The CLI tests exercise valid and
invalid inputs through the report. I also traced `#[serde(default)]`, `Option`,
`filter_map`, `unwrap_or_default` and `.ok()` in the readers. The failing
cases concern routing before the loader (R5-F2) and decisions made using
already-validated fields (R5-F3 and R5-F4).
[Loader matrix](../../change-detection/lib/tests/l1/robustness.rs), [CLI wiring](../../change-detection/cli/tests/l1/loaders.rs), [unreadable manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs)

## Unblocked Findings

### R5-F1 (high): A circular Rust module path prevents the report from finishing

**Authority — spec.** Acceptance requires that “relationship cycles
terminate.” The report also needs “explicit incomplete-analysis reasons.”
The change-detection package's Rust module walker uses the file and its
growing module name together as its visited key. A path attribute that
returns to a file in the same chain gives that file another name and keeps
the walk running. A circular module introduced during a refactor prevents
the CLI from returning any report, including independent observations.
[Spec acceptance](spec.md#delivery-and-acceptance), [Cargo module walker](../../change-detection/lib/src/cargo/targets.rs#L193)

The defect class is using an identity that grows at every step to detect
a cycle in a finite set of captured files.

I used the public Cargo module fixture's pattern of `mod common;` in
`src/lib.rs` and a test in `src/common.rs`. I added
`#[path = "common.rs"] mod common;` in `src/common.rs` and edited the test
body. In a second fixture, `common.rs` and `support.rs` refer to each other.
`change repo --staged --json` returned promptly for the acyclic controls. I
terminated each circular run after 1.5 seconds with no stdout. The walk
has no stopping condition for those sequences of distinct module names.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R5-F1.1 | Literal `#[path]` traversal | `common.rs` declares an alias for itself and its test body changes | Times out without output as the module path grows on every visit. | Cut the cycle for that target, disclose incomplete module resolution and finish. |
| R5-F1.2 | Multi-file literal traversal | `common.rs` and `support.rs` name each other | Same timeout. The second file does not repeat the composite visited key. | Detect indirect revisits of the same file in the active chain. |
| R5-F1.3 | Target and side consumers | Changed Rust file in a package with a circular chain | The package's module map stalls before declaration, test and effect reporting. All target kinds use this walker. The build script's own context bypasses it. | Finish on both captured sides, preserving independent observations and established module paths. |
| R5-F1.4 | Legitimate module reuse | One target declares two names backed by the same `common.rs`, with no revisit in either chain | Clean. The test body edit returns both module identities. | Keep both names. A global visited-file set would lose one. |
| R5-F1.5 | Conventional modules and unsupported attributes | Normal `mod common;` and existing missing or unsupported-path fixtures | Clean. Conventional children descend into new paths. Unsupported and missing paths cannot add a parent to the queue. | Preserve the known and uncertain outcomes. |
| R5-F1.6 | Cargo membership, reverse effects and other reference paths | Dependency-cycle and shortest-route tests, plus inspection of Rust, documentation and supplied test-input references | Clean. Cargo queues finite manifest or package identities once. Other effects project finite references or supplied paths directly. | Preserve existing traversal and deduplication. |

Track file paths in each active module ancestry. Stop expanding a branch
when it returns to a file already in that ancestry and use the existing
located module-resolution limit. Preserve repeated imports in independent
branches. A Level 1 test with one affected side should assert that the
report finishes, keeps the limit on that side and retains the independent
results. [Module context](../../change-detection/lib/src/cargo.rs#L311), [reverse traversal](../../change-detection/lib/src/impact.rs#L51)

### R5-F2 (high): Renames can hide analysis required by one of the two paths

**Authority — spec.** “Compare the available sides of additions,
modifications, deletions, renames, file-mode changes, and file-type
replacements.” The Rust section requires added and removed declarations
and tests. The dependency section separates lockfile resolutions from
manifest requirements. Moving `tests/probe.rs` to `tests/probe.rs.disabled`
disables an integration test. Change Detection keeps the rename but omits the
removed test and describes the old Rust file as unsupported. In reverse it
parses both sides as Rust and reports no added test.
[Comparison inputs](spec.md#comparison-inputs), [test requirements](spec.md#tests-and-coverage), [analysis routing](../../change-detection/lib/src/lib.rs#L269)

The defect class is using the destination's filename or identical bytes
as proof that both sides belong to the same analysis domain.

I used the public capture fixture's one-to-one move with an integration
test, config files and a Cargo lockfile. Each probe changed only the path,
and I reversed the committed comparisons. The Rust case reproduced in
staged, worktree and committed modes. The staged plain report listed the
rename and two unsupported-format limits with no test change.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R5-F2.1 | File pairing | Move the sole copy of the integration test, preserving bytes | Clean. One `renamed` row carries both paths and identical-content evidence in all three modes. | Keep the proven file row and both paths. |
| R5-F2.2 | Rust declaration, test and file-local analysis | `tests/probe.rs` ↔ `tests/probe.rs.disabled`, with a test calling a local helper | Forward, no declarations or tests and an old-side `unsupported_format`. Reverse, two unchanged Rust declarations, no added test and a spurious old-side `target_unknown`. The dropped old declaration cannot contribute local effects. | Use the `.rs` path's own context. Report its removal or addition, with limits and any effects on that side. |
| R5-F2.3 | Generic config routing | `settings.json` ↔ `settings.json.example`, and valid YAML `enabled: true` moved to `settings.json` | No config addition or removal. The YAML-only text gets no invalid-JSON diagnostic because equal bytes skip parsing. A valid JSON document moved between `.yml` and `.json` gives no per-format observation either. | Analyze supported paths in their own formats and validate a newly named format, without comparing values across formats. |
| R5-F2.4 | Same-format equality shortcut | Valid JSON and duplicate-key JSON, TOML and YAML each moved to another path of the same format | The valid control correctly shows no value changes. All three malformed files carry their format labels with no diagnostic or limit. | Preserve the valid result and report the duplicate-key error on the malformed sides. Reuse the parse. |
| R5-F2.5 | Cargo lockfile dispatch | `Cargo.lock` ↔ `Cargo.lock.saved` with a local package row, and a move to `nested/Cargo.lock` as a control | Neither suffix-changing direction emits a lock resolution change. Moving away labels the old lockfile unsupported. A move that preserves the lockfile name correctly gives no resolution change. | Report addition or removal when the move enters or leaves the lockfile domain. |
| R5-F2.6 | Cargo manifest discovery and generic TOML | `Cargo.toml` ↔ `Cargo.toml.saved` with a registry dependency | The dependency is correctly removed or added. Generic TOML loses the side-specific structured observation. | Preserve manifest handling and classify TOML by its own path. |
| R5-F2.7 | Markdown file analysis and documentation candidates | `README.md` ↔ `README.md.disabled` with a declaration on the moved path | Candidate matching follows the Markdown side. Moving away marks the file row file-level and emits an old-side unsupported-format limit for the Markdown that was actually read. | Preserve the candidate and describe analysis of the Markdown side accurately. |
| R5-F2.8 | Unsupported source and config limits | `r.py` ↔ `r.txt` | Both sides get the destination's unsupported-language or unsupported-format code. | Classify the Python path as an unsupported language and the text path as unsupported config. |
| R5-F2.9 | Display and independent path-driven effects | Plain staged Rust move, and existing old/new document and test-input path controls | Plain output shows only the rename and misleading limits. The path-driven effects already use both actual path sets independently. | Display the corrected changes and limits. Preserve effect selection on both paths. |

Keep the capture row and choose analyzer eligibility from each endpoint's
own entry and path. Pair sides within a common analysis domain. Pass a
one-sided input when a move enters or leaves that domain. Use the current
file analysis field with a documented precedence when both sides use different
analyzers. Detail records and limits can keep the side-specific observations
without new wire fields. Add Level 1 tests for the same-format control and
changed-format routes. [Config comparator](../../change-detection/lib/src/config.rs#L289), [lockfile comparator](../../change-detection/lib/src/cargo/lock.rs#L73), [documentation matcher](../../change-detection/lib/src/documentation.rs#L41)

### R5-F3 (high): Rejected Cargo dependencies can establish membership or a dependency edge

**Authority — plan.** The captured Cargo dependency rules say to “admit
only the unambiguous internal manifest target” and that “an invalid or
unresolved internal path/inheritance has a diagnostic and no resolved edge.”
Dependency resolution diagnoses `package = 123`, then falls back to the
dependency alias when looking up the internal package. The workspace
membership reader can also enroll a package solely through a declaration
that the dependency resolver has rejected. A reviewer can see a definite
membership or a possible downstream consumer based on a declaration whose
target could not be established.
[Captured membership and dependency rules](plan.md#necessary-rules), [automatic membership](../../change-detection/lib/src/cargo/workspace.rs#L106), [dependency target lookup](../../change-detection/lib/src/cargo/deps.rs#L334)

The defect class is treating a rejected or mismatched identity field as
sufficient evidence to name a target in a downstream decision.

I used the public workspace pattern with `app` as an explicit member and a
path dependency enrolling `core`. I edited `core/src/lib.rs` in the new
revision to expose ownership and effects on both sides. Each dependency
test changed one field or added a competing field. The clean side reports
`core` as a member and `app` as a consumer. Reversing the bad development
dependency comparison produced the same false result on the opposite side.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R5-F3.1 | Direct automatic membership and dependency resolution | Normal dependency adds `git` beside an internal `path` | The bad side is correctly unresolved and has no edge. Its owner still says `member`, although this was the only route to membership. | Keep the valid side and leave the bad side's automatic membership unestablished. |
| R5-F3.2 | Rejected package name, manifest facts and reverse impact | Development dependency uses `package = 123` with a valid path. The alias happens to match the package at that path. | The bad side diagnoses the field but reports `path_internal` and a `cargo_declared` effect. Automatic membership stays established. Reversing the comparison leaves both effects. | A rejected name cannot establish the target, edge or automatic membership. A missing name can still default to the alias. |
| R5-F3.3 | Direct inheritance selector | Build dependency adds `workspace = 123`, then a target-conditioned build dependency uses `workspace = false` | Wrong type withholds the edge but still joins the member. Explicit false emits a diagnostic yet keeps both membership and the edge. | A rejected selector cannot serve as a direct-path declaration. |
| R5-F3.4 | Conditioned dependency identity and path validator | Target normal dependency uses `package = "other"` for a manifest named `core`. Target development dependency uses `path = ""`. | The name mismatch withholds the edge but still joins the member. The empty path correctly establishes neither. | Resolve the captured manifest's name before enrolling it. Keep the empty-path rejection. |
| R5-F3.5 | Inherited definition's identity | Downstream normal, development, build and target dependencies inherit definitions with `package = 123`, `workspace = 123`, competing `path` and `git`, or a package-name mismatch | Wrong-type package and workspace fields can produce an internal consumer edge. The conflicting source and name mismatch withhold the edge but still enroll the member. The workspace definition's own report and its consuming declaration can disagree. | Use the same identity checks for the workspace definition and all consumers before resolving or enrolling the target. |
| R5-F3.6 | Explicit membership, exclusion and ordinary source controls | Explicit `members` includes `core` beside a bad package field. A valid path reaches an excluded package. A Git-only edit removes the internal path. | Explicit ownership remains proven, but the bad package field still produces an edge. The excluded and Git controls behave correctly. | Keep explicitly proven membership and valid links to excluded or standalone packages. Withhold the invalid edge. An external Git declaration does not enroll `core`. |
| R5-F3.7 | Shared validator controls | Absent and explicit valid package fields, absent or empty path, wrong-type fields, and unreadable tables in the public matrix | Omitted package follows the alias. Empty strings and wrong types receive `invalid_field`. Invalid dependency regions do not prove membership or absence of declarations. The rejected-package fallback only becomes authoritative in target resolution and membership. | Retain the field diagnostics and absence rules. Distinguish their outcomes when deciding an internal target. |
| R5-F3.8 | Unrelated rejected fields and lockfile reader | A malformed `optional` value on an unambiguous path, and malformed lock identity fields | The path still names the same package with unknown optional status. Lock records with invalid name, version or source already withhold the affected pairing or absence decision. | Keep independent path facts when the rejected field does not identify the target. Preserve lockfile uncertainty. |

Reuse one side-local decision about whether a declaration identifies an
internal path target when enrolling members and building reverse edges.
The decision can use the captured target manifest's name and the
declaration's validated source, package and inheritance fields before
calculating membership. Keep separate facts for a conclusively declared
member and for an incomplete dependency. A Level 1 fixture can assert
ownership, manifest facts and effects together in both directions.
[Workspace path extraction](../../change-detection/lib/src/cargo/workspace.rs#L363), [Cargo edge projection](../../change-detection/lib/src/cargo.rs#L383), [reverse effect traversal](../../change-detection/lib/src/impact.rs#L51)

### R5-F4 (medium): Cargo dependency diagnostics can point away from the written field

**Authority — spec.** A diagnostic includes the affected side and “path or
location when known.” The dependency resolver in the change-detection
package emits a field path the manifest never wrote when an edition-2024
member inherits a dependency and writes `default_features = false`. The
report invents `default-features` and points at the table header. In an
expanded TOML table, several fields can sit between that header and the
one the user needs to change.
[Report requirements](spec.md#library-cli-and-planner-boundaries), [inherited dependency diagnostics](../../change-detection/lib/src/cargo/deps.rs#L195)

The defect class is losing the authored spelling or value span when a
parsed dependency field reaches semantic validation.

I used the public inheritance fixture with a root Git dependency and its
member declaration written as `[dependencies.pkg]`. The offending member
value was on line 7. Reversing the commits moved the diagnosis to the old
side and kept the wrong field and line. Plain stderr pointed to line 5,
the header. I also ran the inherited case in a target-conditioned table.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R5-F4.1 | Inherited default-feature semantic check | Edition 2024 member with `default_features = false`, with normal and target-conditioned tables | Both emit `default-features`. Normal JSON and plain output point to the header at `member/Cargo.toml:5:15`, with the authored field on line 7. The reversed comparison gives the same wrong field and line on the old side. | Use `default_features` and the value's span on the rejecting side. |
| R5-F4.2 | Direct and inherited default-feature checks with actual key spellings | Direct legacy spelling, inherited hyphen spelling, and both spellings together | The direct legacy and inherited hyphen errors use the right key but header location. With both keys, the duplicate diagnostic locates the alternate value correctly and the semantic diagnostic still names the header. | Keep the correct key and duplicate behavior. Use the rejected value span for semantic diagnostics. |
| R5-F4.3 | Shared boolean and alias shape checks | Omitted field, accepted edition-2021 control, wrong-type string `"false"` and both aliases | The absent and earlier-edition controls give no error. The wrong-type diagnostic names the authored underscore key at line 7. The duplicate-key diagnostic names the second spelling at line 8. | Preserve the distinction between omitted, accepted, malformed and duplicate fields. |
| R5-F4.4 | Other named semantic dependency fields | Expanded member table with an inherited `version` override or a direct `workspace = false`, and a workspace definition with forbidden `optional = true` | Correct owning manifest and field path. Each diagnostic points to the table header even though the offending value is on a later line. | Preserve the owning manifest and use the named value's available span. |
| R5-F4.5 | Legacy dependency table spelling check | An edition-2024 `[dev_dependencies]` header with two entries | One diagnostic per child names and locates the child alias. The rejected spelling is the table name. The build and target-conditioned variants share this branch. | Attribute the diagnostic to the authored table and its location. |
| R5-F4.6 | Source conflicts, locator omissions and consumer-specific limits | Target-conditioned legacy table with a source conflict, legacy build table with an omitted registry index, plus the inherited locator, path and lockfile controls | Clean. Source conflicts and omissions name the actual field and value span. External and unresolved path limits deliberately describe each declaration that resolves the path. Lockfile source attribution stays independent. | Preserve the repaired source locations and declaration-level limits. |
| R5-F4.7 | Human and machine projection | Same multiline inherited declaration in `--json` and `--plain` | Both carry line 5. The formatter reads the library's location as supplied. | Both outputs should receive the corrected library location. |

Carry the authored key and span from the existing TOML parse to the
semantic checks that name that field. The source resolver already does
this for `path`, `git` and `registry-index`. Put the legacy-table diagnostic
on the table declaration. Add one public-result test with multiline fields
and a plain-output control. The diagnostic codes and wire fields can stay
the same. [Manifest field parsing](../../change-detection/lib/src/cargo/manifest.rs#L477), [plain diagnostic rendering](../../change-detection/cli/src/render.rs#L305)

## Blocked Findings

None. Each repair fits the existing advisory report contract.

## Recurrence

- **R5-F3** is a newly found sibling of **R1-F4, Cargo validation failures
  become authoritative empty or missing facts**, in review 1. The earlier
  sweep followed a rejected package name into change comparison, where the
  rejection now differs from absence. It missed the match against the
  target manifest, automatic membership, the resolved internal edge and its
  projection as a reverse effect. The review 2 fix for unreadable manifest
  regions still works. These are readable declarations carrying an
  invalid identity. [Review 1 Cargo finding](review-1.md#r1-f4-medium-cargo-validation-failures-become-authoritative-empty-or-missing-facts), [review 2 manifest-region finding](review-2.md#r2-f1-medium-unreadable-manifest-regions-become-dependency-additions-or-removals)
- **R5-F4** is a newly found sibling of **R4-F3, Inherited dependency
  diagnostics point to the wrong manifest field or span**, in review 4.
  The previous repair corrected the source conflict and locator paths. Its
  sweep should also have checked the inherited default-feature spelling,
  the other semantic checks that take a declaration span, and expanded
  tables where the field and declaration are on different lines. The
  original child cases still pass. Reusing authored field coordinates
  bounds the repair to existing validation. [Review 4 diagnostic finding](review-4.md#r4-f3-medium-inherited-dependency-diagnostics-point-to-the-wrong-manifest-field-or-span)

The circular traversal in R5-F1 and the analyzer selection in R5-F2 are
new classes. The shared Rust parse cache and the staging-only path repair
continue to pass their previous controls.

## Implementation-record corrections

I corrected two statements in the implementation record. A staging-only
Markdown file can still have a limit from the independent documentation
scan, and a YAML file rejected at UTF-8 decoding has a diagnostic with a
path but no text span. Both corrections are dated and include the direct
CLI evidence. [Implementation record](implementation-log.md#record-corrections-2026-11-28-review-5)
