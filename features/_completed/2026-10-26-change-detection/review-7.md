---
$schema: feature-review.yaml
ready: false
findings:
  - 'R7-F1 (high): Invalid declared test inputs can produce cross-package effects'
  - 'R7-F2 (high): Rust reports lose test roles and target identities established by module placement'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-28T23:18:00-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-7.md
previous: 2026-10-26-change-detection/review-6.md
next: 2026-10-26-change-detection/review-8.md
log: '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md'
implemented_by: codex/gpt-6.2-sol
---

# Review 7 of Change Detection

Change Detection needs two repairs before it is production ready. Invalid Cargo
test-input declarations can reach the effects list. Rust source reporting can
lose the test-only context of a module in a separate file or omit a known test
target when it shares the build script's source. All six findings in
review 6 pass their required checks.

## Previous Finding Verification

I checked all 57 child instances from the repair ledger against the public
tests, affected implementation paths and staged CLI controls. Reviews 1–6
contain no Human rulings. The spec's rulings keep analysis advisory, read
manifests from the compared sides, and close automatic selection for this
feature after the savings study found insufficient data. [Review 6](review-6.md),
[repair ledger](log.md#finding-ledger-5), [spec](spec.md),
[savings study](implementation-log.md#potential-savings-study-task-measure-potential-savings)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R6-F1 — Edition-2024 dependency tables Cargo rejects can still establish internal links | R6-F1.1–.9 | **verified fixed** | The passing public cases cover all four table positions in both directions, table locations, explicit membership, independent canonical and normal links, empty and shadowed spelling, a changed edition, and absent, wrong-type and unknown inherited editions. Workspace enrollment and manifest publication share edition eligibility. The comparison retains the unreadable-region limit, and the reverse edge uses the accepted side. [Cargo identity tests](../../change-detection/lib/tests/l1/cargo_identity.rs), [workspace enrollment](../../change-detection/lib/src/cargo/workspace.rs), [publication and comparison](../../change-detection/lib/src/cargo.rs) | None. |
| R6-F2 — Ignored member keys erase valid inherited Cargo path links | R6-F2.1–.9 | **verified fixed** | The public cases check string and invalid consumer path, Git, package, registry, registry-index, version and Git references, each through exact membership, dependency facts or effective comparison as applicable. A real optional change preserves the inherited path or external source. Existing controls still reject direct or definition conflicts and bad inheritance selectors. The declaration's effective source comes from the selected definition at both consumers. [Cargo identity tests](../../change-detection/lib/tests/l1/cargo_identity.rs), [dependency resolver](../../change-detection/lib/src/cargo/deps.rs) | None. |
| R6-F3 — Rejected Cargo target settings still produce named test targets | R6-F3.1–.11 | **verified fixed** | The passing matrix covers the five auto flags, five target kinds, absent/empty and rejected declarations, edition-dependent discovery, reserved names and roots, collisions, shared explicit roots, and independently usable targets with limits. Wrong-type required features keep independently known identity and a rejected package name withholds only name-dependent defaults. Staged CLI controls distinguish the invalid auto flag from its valid explicit sibling and confirm the two edition-2015 default controls with offline Cargo metadata. [Target discovery tests](../../change-detection/lib/tests/l1/target_discovery.rs), [CLI tests](../../change-detection/cli/tests/l1/loaders.rs), [discovery](../../change-detection/lib/src/cargo/targets.rs) | None of the original settings and candidate cases remains. R7-F2 concerns context lost after discovery. |
| R6-F4 — Rust test identities can disappear or be attributed to the wrong side | R6-F4.1–.11 | **verified fixed** | Passing public cases cover exact target/module renames, edited target/kind/package identities, unchanged alias moves, an ordinary body edit, attribute removal and cross-domain rename. They also verify sharing one target while another changes, same-named distinct owners, side-local evidence for unresolved context, unchanged declarations and counts, scoped uncertainty, and located module-path limits beside a stable candidate. [Test identity tests](../../change-detection/lib/tests/l1/test_identities.rs), [rename tests](../../change-detection/lib/tests/l1/rename_routing.rs), [CLI tests](../../change-detection/cli/tests/l1/loaders.rs) | None of those identity comparisons remains. R7-F2 is a newly found sibling in how placement facts reach source analysis. |
| R5-F4 — Cargo dependency diagnostics can point away from the written field | R5-F4.1–.12 | **verified fixed** | All multiline span controls pass, including direct and inherited spelling, duplicate and shape diagnostics, four legacy table positions, locator ownership and CLI JSON/plain output. The original .8 now keeps the member value at 8:20 beside a missing or malformed definition. The added controls cover rejected selectors, the consuming edition for workspace values, unused definitions and unsupported editions. [Public diagnostic tests](../../change-detection/lib/tests/l1/robustness.rs#L973), [inheritance resolver](../../change-detection/lib/src/cargo/deps.rs#L228), [CLI tests](../../change-detection/cli/tests/l1/loaders.rs) | None. |
| R6-F5 — Cargo lockfile diagnostics point to record headers instead of written values | R6-F5.1–.5 | **verified fixed** | Public checks locate wrong-type and empty name, version and source in both record formats. Redacted locators use 6:10 for a row and 4:10 for a legacy root on both sides. Missing fields, duplicate rows, whole fields and list elements retain their correct fallback or value spans and uncertainty. The CLI reproduces the fixed package location in JSON and plain stderr. [Lockfile matrix](../../change-detection/lib/tests/l1/robustness.rs#L2060), [lockfile reader](../../change-detection/lib/src/cargo/lock.rs), [CLI tests](../../change-detection/cli/tests/l1/loaders.rs) | None. |

## Verification and spec coverage

On macOS, `just test` in `change-detection/` ran 678 Level 1 tests. All
passed, zero were skipped, and none reached five seconds. Nextest execution
took 13.854 seconds. `just lint` passed for both crates.
`just check-tier-coverage change-detection` found zero stranded tests.
Both crates declare their Level 1 test binary and the library lists each
new module in that binary. The caller skill published to a temporary
directory and its bundled report schema matched the source byte for byte.
[Library test target](../../change-detection/lib/tests/l1/main.rs),
[CLI test target](../../change-detection/cli/tests/l1/main.rs)

| User-facing requirement | Verification level and evidence | Result |
|---|---|---|
| Compare worktree, index and resolved commit bytes, including unborn repositories and conflicted or missing inputs | Level 1 hermetic Git fixtures, capture hooks and CLI stream/exit tests | Staged and disk differences, staging-only rows, and partial/failed capture passed. |
| Preserve byte-native paths, unique and ambiguous renames, file modes, symlinks and gitlinks | Level 1 public Git inventories and direct-tree comparisons | Tests cover clean/dirty equivalence and byte paths some hosts cannot materialize. |
| Compare configuration structure and preserve known locations, uncertainty and redaction | Level 1 public loader matrix and JSON/plain CLI controls | Mapping order, scalar types, array order, literal dotted keys, malformed input and locator redaction passed. |
| Report Rust declarations, roles, test placements and file-local relationships with limits | Level 1 public declaration spans, roles, test identities, changed ranges, parse counters and staged CLI probes | The prior identity checks pass. R7-F2 covers missing module context and a shared target. |
| Report side-local Cargo membership, dependencies, resolution, and downstream routes | Level 1 public manifest/lockfile, cycle and route fixtures, and staged CLI controls | Membership, removed and indirect effects, conditional fields, source attribution, lock resolution and location controls passed. |
| Match unchanged and removed documentation metadata against changed paths on its own side | Level 1 public fixtures, captured path-interpretation checks and Sniff parity | Deleted inputs, changed manifests, mixed metadata and existing Sniff results passed. |
| Apply established test-input rules and keep planner and evidence decisions independent | Level 1 public fact binding, source-input declaration and read-only CLI fixtures | Fact binding and advisory operation have coverage. R7-F1 covers invalid declared-input effects that bypass eligibility. |
| Emit stable schema-versioned reports, limits and documented exit codes | Level 1 schema validation of fixture reports, deterministic identities and JSON/plain CLI tests | Appropriate for the command contract, which concerns records, streams and exit codes. |

## Input Robustness Matrix

Invalid loader input produces a diagnostic with its path and any available
text location. The affected structured result carries its applicable limit.
Independently established facts stay available. Analysis runs no repository
code and writes no CI evidence.

- The TOML, JSON and YAML document tests distinguish duplicate keys and
  trailing or malformed content. The YAML suffixes use one loader. Markdown
  has separate fence and location handling with tests for duplicate keys,
  tags, a second YAML document and invalid syntax. Generic JSON and YAML
  preserve null, empty mappings, arrays and strings as data. TOML rejects
  null syntax.
- Cargo's typed fields use the shared table, scalar, list and element
  validators. Omitted booleans get their declared defaults, an omitted
  lockfile source identifies a local row, and missing required lockfile
  fields use the record location. Invalid and empty target settings now
  retain distinct outcomes, including independent explicit targets. The
  `source-inputs` field shape check works. Its semantic checks are missing.
  The complete row and its downstream effects are in R7-F1.
- Markdown `blast_radius` coverage distinguishes absence and an empty
  explicit list from null, wrong whole-field types, and mixed or all-invalid
  elements. Declarations with valid siblings still match. Checks include
  frontmatter positions and side-local interpretation.
- I traced the validators and callers for permissive defaults, optional
  values that hide the difference between omission and invalid input,
  `filter_map`, `unwrap_or_default`, and `.ok()`. R7-F1 concerns strings
  that pass the shape check and are copied into the impact join without
  applying the declaration's repository rules. The earlier review's
  decision to trust supplied producers for ordinary source-path eligibility
  still applies. [Public loader matrix](../../change-detection/lib/tests/l1/robustness.rs),
  [CLI wiring](../../change-detection/cli/tests/l1/loaders.rs),
  [review 1 decisions](review-1.md)

## Unblocked Findings

### R7-F1 (high): Invalid declared test inputs can produce cross-package effects

**Authority — spec and plan.** The spec says to “use the planner's
established test-input rules” for relationships inferred from declared
cross-package source inputs. The plan admits captured **valid**
`source-inputs` declarations and retains internal prompt exclusions.
The planner's rule requires a normalized path to a source file outside the
declaring package. A developer copying an `include_str!` path for a Markdown
fixture into `source-inputs` gets a declared effect even though the
declaration is invalid. A declaration naming the package's own source gets
the same treatment. [Spec tests and coverage](spec.md#tests-and-coverage),
[plan rule 12](plan.md), [planner's source-input rules](../../docs/cicd/test-inputs.md#another-packages-source-source-inputs)

The defect class is admitting a declaration on its string shape alone and
using that value as evidence of a cross-package test relationship.

I used the two-package public Cargo fixture's `app` declaration of
`engine/src/lib.rs` as a control. Each staged CLI probe changed one
declaration element or the field shape. All targets named by positive
probes appeared in the staged file list.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R7-F1.1 | Declaring package and candidate effect | `app` lists its own `app/src/lib.rs` | JSON and plain output show the path pointing to `app` as a candidate. The field has no diagnostic. | Locate the invalid self-declaration and omit that candidate. |
| R7-F1.2 | Source eligibility | `docs/input.md` replaces the cross-package Rust path | A declared `candidate` reaches the report without a diagnostic. | Locate the invalid declaration. Ordinary non-source reader facts can still come from the producer. |
| R7-F1.3 | Internal prompt exclusion in the declared-input path | A tracked `template.rs` under each of `prompts/`, `darkmatter/prompts/` and `claudine/prompts/` | Each excluded path produces a declared candidate. | Omit test-input effects for all three internal directories. |
| R7-F1.4 | Normalized path and same-side entry check | `./engine/src/lib.rs`, `engine/../engine/src/lib.rs`, a missing source file and a tracked symlink named `symlink.rs` | Unnormalized and missing paths silently yield no candidate. The symlink yields a candidate. | Locate each malformed path or unavailable regular-file target on its declaring side. Keep captured deletion-side files eligible and leave symlink targets unread. |
| R7-F1.5 | Repeat entries and relationship deduplication | Duplicate `engine/src/lib.rs` strings | Report deduplication emits a single candidate without diagnosing the invalid repeat. | Locate the repeated element and keep the independently valid first declaration. |
| R7-F1.6 | Shared Cargo shape validator and ordinary effect projection | Omitted field, `[]`, whole-field integer, integer-only and empty-string lists, mixed valid path and integer, and valid cross-package control | Clean. Omitted and empty issue no candidate or diagnostic. Wrong shapes get a field or indexed value location. The valid sibling survives and appears in plain output. TOML has no null field. | Preserve the same outcomes and apply semantic admission to the surviving strings. |
| R7-F1.7 | Supplied readers and coverage, competing effect types | Matching reader facts with and without references and coverage for the three internal prompt paths, plus a non-source Markdown reader control | Clean. The library omits prompt reader effects and requires no prompt coverage. A valid Markdown fact still binds. A separate public fixture checks that staging-only rows create neither declared nor supplied effects. | Preserve supplied-fact behavior and the staging-only exclusion. |

Validate each declaration against its declaring package and the captured
inventory before it reaches `candidate` projection. Use the existing
field/index diagnostics and the planner's path and source rules. Retain
independent valid strings and test one deletion through the old side.
The existing captured declarations and report fields support this repair.
[Cargo declaration loader](../../change-detection/lib/src/cargo/manifest.rs#L618),
[declaration collection](../../change-detection/lib/src/cargo.rs#L275),
[candidate projection](../../change-detection/lib/src/impact.rs#L126),
[supplied fact binding](../../change-detection/lib/src/impact.rs#L208)

### R7-F2 (high): Rust reports lose test roles and target identities established by module placement

**Authority — spec and plan.** The spec requires retaining both
production and test roles and describing known target and module identities
on each side. The plan says to “use test module/target context for test
role” and associate changed tests “with all known targets.” A library's
`#[cfg(test)] mod helpers;` is an ordinary way to keep shared test code
outside the library root. The helper declarations in that file are
reported as production code. [Spec source changes](spec.md#source-and-public-interface),
[spec tests and coverage](spec.md#tests-and-coverage), [plan rule 11](plan.md)

The defect class is dropping context when a discovered Rust module or
target is transferred into file-level source analysis. Cargo walks a
literal module path but drops its gate. A build-script match returns
before using the independently known ordinary targets.

I used the public mixed-role fixture's Rust shape, with an ordinary helper
and a `#[test]` using it. I staged the same source under each placement.
The staged CLI probes read both the role list and the test record's target
and module on the new side. Offline Cargo metadata confirmed the explicit
shared build-script test target.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R7-F2.1 | Direct conventional module path and role projection | `#[cfg(test)] mod helper;` in the library and a test/helper in `src/helper.rs` | The import and attributed function are test roles. The helper declaration is production. The cfg limit is on the library source alone. The named lib target and `helper` module survive. | Mark the helper test-only and retain the test candidate with the side-local conditional limit on the affected source. |
| R7-F2.2 | Inline ancestors, nested out-of-line imports and literal paths | A test-gated enclosing inline module, a second out-of-line import under a gated parent, or a gated import with `#[path = "helper.rs"]` | Each resolves its test module correctly. Every ordinary helper reached that way is still production, and the module gate is visible only where written. | Carry the gate across each traversal route and keep established module identities. |
| R7-F2.3 | Multiple placements of one file | One test-gated import and one unconditional literal path to the same helper | Both module identities appear for the test. The ordinary helper's role is production only. | Keep both modules and both roles for the shared helper. |
| R7-F2.4 | Conditional uncertainty for a literal module | `#[cfg(unix)] mod helper;` and control `#[cfg_attr(unix, path = "other.rs")]` | The literal module's gate appears on the parent only. The dynamic path control already retains explicit unknown module paths on each candidate file. | Keep the non-test gate as uncertainty for the reached file, without marking it test-only. Preserve the dynamic-path control. |
| R7-F2.5 | Build-script and ordinary target coexistence | An explicit `[[test]]` named `probe` using `build.rs` | Cargo lists `custom-build` and `test probe` for the same source. JSON reports the test with no target or module. Plain output adds an unknown-target limit even though discovery knew the target. | Keep the build-script limit and the explicit test target with its root module. A separate build script and test target already report independently. |
| R7-F2.6 | Same-file test detection and ordinary target controls | An inline `#[cfg(test)] mod` in the crate root, a normal out-of-line library module, and conventional integration, bench and example roots | Clean. Inline test helper roles, ungated production roles and known target/module identities follow their existing rules. | Preserve those results. |

Carry literal `#[cfg(test)]` and general conditional context through
the existing module walk and combine them across known placements. Preserve
the existing candidate identity for plain literal paths and the limit for
unsupported ones. Let build-script status coexist with ordinary targets.
Use public Level 1 cases for a changed helper with an unchanged gated
parent and a shared source with two placements. A plain CLI control can
assert the affected path in the limit. [Tree Hugger module metadata](../../tree-hugger/lib/src/file/captured.rs#L89),
[Cargo module walk](../../change-detection/lib/src/cargo/targets.rs#L249),
[file context](../../change-detection/lib/src/cargo.rs#L345),
[role and limit projection](../../change-detection/lib/src/source/compare.rs#L127)

## Blocked Findings

None. Both repairs can use the existing report schema and preserve the
advisory boundary. No author ruling is needed.

## Recurrence

- **R7-F1** is a newly found sibling of the rejected-declaration class
  in **R5-F3**. The earlier sweep checked membership, dependency facts
  and reverse Cargo effects. A parallel Cargo declaration reaches the
  test-input candidate list. The earlier **R1-F4.14** control proves the
  list's syntax and mixed shapes, and **R4-F1** checks changed-path
  eligibility. Those checks did not verify the eligibility of the
  declared path itself. The sweep here covers declaration admission,
  candidate projection, and the supplied-record control.
  [Review 5 finding](review-5.md#r5-f3-high-rejected-cargo-dependencies-can-establish-membership-or-a-dependency-edge),
  [review 1 finding](review-1.md#r1-f4-medium-cargo-validation-failures-become-authoritative-empty-or-missing-facts),
  [review 4 finding](review-4.md#r4-f1-high-staging-only-paths-trigger-effects-in-the-worktree-comparison)
- **R7-F2** is a newly found sibling of **R6-F4**. The identity repair
  checked stable, changed and unresolved placements that reached the
  comparison. Its sweep missed the qualifiers carried by module imports
  and the early build-script return that drops an independent placement
  before comparison. The repair can carry these facts through the
  existing traversal and report fields. The scope is bounded by the
  plan's explicit roles and known identities. [Review 6 finding](review-6.md#r6-f4-high-rust-test-identities-can-disappear-or-be-attributed-to-the-wrong-side)

## Implementation-record correction

I clarified the initial record's statement about skipping internal prompt
folders. The exclusion holds for supplied reader facts and their coverage
checks. Declared Cargo candidates can still reach the report for those
paths. The dated note records the separate CLI and API results.
[Initial implementation record](implementation-log.md#record-correction-2026-11-28-review-7)
