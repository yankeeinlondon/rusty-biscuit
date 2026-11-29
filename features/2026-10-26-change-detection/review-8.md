---
$schema: feature-review.yaml
ready: false
findings:
  - 'R8-F1 (high): Rust re-exports lose their evidence in the report'
  - 'R8-F2 (high): Rust module walks omit statically resolved placements'
  - 'R8-F3 (medium): Raw identifier spelling can change a Rust test identity'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T00:25:15-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-8.md
previous: 2026-10-26-change-detection/review-7.md
next: 2026-10-26-change-detection/review-9.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: codex/gpt-6.2-sol
---

# Review 8 of Change Detection

Change Detection needs three repairs before production. It discards Rust
re-export evidence, misses some routes from Cargo targets to shared source,
and compares raw identifier spellings inconsistently when describing test
identities. The 24 cases in the review 7 repair ledger passed their original
checks. The placement cases below exercise additional routes.

## Previous Finding Verification

I checked the review 7 ledger against the implementation, public Level 1
tests, and direct CLI controls. Reviews 1–7 contain no Human rulings. The
spec's decisions to use captured manifests and finish with advisory reporting
still apply. Review 7 closed the last carried finding from earlier iterations,
the inherited dependency diagnostic from review 5.
[Review 7](review-7.md),
[repair ledger](log.md#finding-ledger-6),
[spec decisions](spec.md),
[review 7 verification](review-7.md#previous-finding-verification)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R7-F1 — Invalid declared test inputs can produce cross-package effects | R7-F1.1–.10 | **verified fixed** | **.1–.2** The exact candidate and indexed diagnostic assertions reject a self-path and Markdown declaration while the supplied Markdown reader still binds. **.3, .7** All three prompt directories are excluded from declared and supplied effects and coverage, and staging-only rows stay out. **.4** Captured staged and committed tests reject unnormalized, missing, symlink, and gitlink inputs and preserve the old-side candidate for a deleted regular file. **.5–.6** Duplicate, absent, empty, wrong-type, empty-string, mixed, and valid cases preserve the good entries and report the written positions in the API and CLI. **.8–.9** An invalid package name still yields independent path diagnostics. The nested directory, root package, uppercase and Unicode suffix, and leading-dot controls pass. **.10** The mixed-producer test checks the retained set exactly at and above 10,000 distinct records and verifies one limit. The documentation-only cap control also passes. [Field validation](../../change-detection/lib/src/cargo/manifest.rs#L643), [public cases](../../change-detection/lib/tests/l1/robustness.rs#L1955), [captured modes](../../change-detection/lib/tests/l1/capture.rs), [cap case](../../change-detection/lib/tests/l1/analysis.rs#L668), [CLI controls](../../change-detection/cli/tests/l1/loaders.rs) | None of the ledger's cases remains open. |
| R7-F2 — Rust reports lose test roles and target identities established by module placement | R7-F2.1–.14 | **verified fixed** | **.1–.4** The direct conventional and literal imports, inline and external ancestry, mixed routes, non-test gates, and dynamic paths give their exact expected roles, candidates, and limits. **.5–.6** Shared build-script roots keep both roles, the ordinary target and the build limit. The same-file, normal module, integration, bench, and example controls pass. **.7–.8** File and inline inner attributes reach external children and the same-file limits point to the exact affected scopes. **.9–.10** Alternate gates at one identity keep both roles and one placement, and the example and library share one root identity with both targets. **.11–.12** Explicit shared build roots preserve ordinary additions and removals, and the path tests distinguish the verified direct, raw, nested conditional, and qualified forms. **.13–.14** The changed gate stays side-local and leaves the unchanged test identity alone. The shared-target case records one parse per distinct content. [Public placement cases](../../change-detection/lib/tests/l1/test_identities.rs), [shared parse control](../../change-detection/lib/tests/l1/parse_sharing.rs#L70), [captured extraction](../../tree-hugger/lib/tests/l1/captured_rust.rs), [CLI controls](../../change-detection/cli/tests/l1/loaders.rs) | None of the enumerated cases remains open. R8-F2 adds unvisited paths and R8-F3 checks identifier spelling in the identity projection. |

## Verification and spec coverage

On macOS, `KACHE_DISABLED=1 just test` in `change-detection/` passed all
710 Level 1 tests with zero skipped and zero at or above five seconds.
Nextest took 14.389 seconds and the longest reported test took 1.057 seconds.
`just lint` passed for both Change Detection crates. In `tree-hugger/`,
the focused `just test captured_rust` and `just test symbols_reexports_rust`
runs passed eight and 35 tests, respectively, with zero at or above five
seconds. `just check-tier-coverage change-detection tree-hugger` found no
stranded tests. The affected tests are reached by declared Level 1 targets.
I used fresh temporary Git repositories for CLI probes and compiled selected
Rust fixtures separately to check their module paths.
[Change Detection library target](../../change-detection/lib/tests/l1/main.rs),
[CLI target](../../change-detection/cli/tests/l1/main.rs),
[Tree Hugger target](../../tree-hugger/lib/tests/l1/main.rs)

| User-facing requirement | Verification level | Evidence and result |
|---|---|---|
| Worktree, staged and direct commit comparisons, including unborn repositories and capture failures | Level 1 public Git fixtures, injected read failures, and CLI tests | Staged bytes and disk changes, staging-only rows, pinned comparisons, missing objects, outcomes and exit codes pass. [Capture fixtures](../../change-detection/lib/tests/l1/capture.rs), [CLI fixtures](../../change-detection/cli/tests/l1/cli.rs) |
| Byte-native path identity, unique and ambiguous renames, mode changes, symbolic links and submodules | Level 1 public Git inventories and committed comparisons | Cases include byte paths that can be stored in Git even where they cannot be materialized, and routing each side of a rename to its analyzer. [Capture fixtures](../../change-detection/lib/tests/l1/capture.rs), [rename fixtures](../../change-detection/lib/tests/l1/rename_routing.rs) |
| Native configuration comparison and redaction | Level 1 public loader results and CLI output | Duplicate keys, malformed input, scalar types, order, literal dotted segments, and redaction of values, parser text and source locator credentials pass. [Loader matrix](../../change-detection/lib/tests/l1/robustness.rs), [CLI loaders](../../change-detection/cli/tests/l1/loaders.rs) |
| Cargo ownership, inheritance, lockfile changes and downstream dependency routes | Level 1 public manifest and lockfile results, staged controls, and route fixtures | Both sides, removed and indirect effects, cycles, conditional metadata, rejected fields and evidence locations are exercised. R8-F2 concerns Rust targets sharing source across roots. [Cargo fixtures](../../change-detection/lib/tests/l1/cargo_identity.rs), [dependency and route fixtures](../../change-detection/lib/tests/l1/analysis.rs), [unreadable manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs) |
| Rust declaration facets, roles, test identities, references, and explicit uncertainty | Level 1 public Rust and Cargo fixtures, captured syntax tests, and CLI output | Facets, recovered ranges, mixed roles, file-local effects and the existing uncertainty tests pass. The direct probes disclose the re-export and placement gaps in R8-F1–F3. [Declarations and limits](../../change-detection/lib/tests/l1/analysis.rs), [roles and identities](../../change-detection/lib/tests/l1/test_identities.rs), [captured extraction](../../tree-hugger/lib/tests/l1/captured_rust.rs) |
| Side-local documentation metadata and unchanged Sniff interpretation | Level 1 public captured documents, native path interpretation, and Sniff parity fixtures | The tests cover matching an unchanged document, manifest inputs, deletions, removed declarations, malformed siblings, and relocated context. [Documentation matching](../../change-detection/lib/tests/l1/analysis.rs#L859), [comparison identity](../../change-detection/lib/tests/l1/root_interpretation.rs) |
| Advisory test-input evidence and unchanged planner selection | Level 1 public fact binding, source-input fixtures, and read-only command tests | Captured identity binding, coverage, supplied readers, declarations and prompt exclusions pass. The planner and evidence producers are outside the library call and have no changes in this repair. The recorded savings study ended with zero usable plans and zero usable reports, the accepted `insufficient-data` outcome. [Fact binding](../../change-detection/lib/src/impact.rs#L197), [read-only capture](../../change-detection/lib/tests/l1/capture.rs#L1423), [savings study](implementation-log.md#potential-savings-study-task-measure-potential-savings) |
| Deterministic schema-versioned reports and CLI presentation | Level 1 schema validation, identity tests, and stdout/stderr assertions | The fixtures exercise JSON, plain output, settled limits, partial/failed reports, and stable ordering. The CLI has no keyboard, focus, or terminal-emulator interaction requirement. [Schema](../../change-detection/docs/change-report-v1.schema.json), [CLI tests](../../change-detection/cli/tests/l1/cli.rs) |

## Input Robustness Matrix

The default for invalid loader input is a diagnostic with the file and the
available text location. When a region cannot establish facts, the report
preserves that uncertainty and includes independently supported results.
Analysis runs no repository code and publishes no evidence.

- **TOML, JSON and YAML documents.** Public fixtures check duplicate keys
  and invalid trailing content in each loader. YAML fixtures cover the two
  file suffixes, aliases, unsupported tags and key shapes, empty values and
  extra documents. JSON and YAML retain explicit null and empty values as
  data. TOML has no null literal. Equal parsed values leave the file change
  visible. Cargo manifests and lockfiles share the TOML parse with the
  structural comparison. [Public loader cases](../../change-detection/lib/tests/l1/robustness.rs),
  [parse-count controls](../../change-detection/lib/tests/l1/parse_sharing.rs)
- **Cargo fields and lists.** The shared table, string, boolean, collection
  and element validators distinguish omitted defaults, empty lists, bad
  whole fields, and mixed or all-bad elements. Unreadable dependency and
  lock regions preserve uncertainty in old/new pairing. An omitted
  lockfile source stays local. Explicit and automatic target tests exercise
  known siblings alongside rejected discovery values. The declared-input
  checks continue from string shape through path eligibility, candidate
  projection and the combined output bound. [Cargo field shapes](../../change-detection/lib/src/cargo/shape.rs),
  [manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs),
  [target discovery](../../change-detection/lib/tests/l1/target_discovery.rs),
  [CLI wiring](../../change-detection/cli/tests/l1/loaders.rs)
- **Markdown frontmatter.** The separate fence and payload loader has
  public controls for missing metadata, duplicate keys, a second document,
  malformed syntax and offsets. An absent `blast_radius` has no declaration,
  an empty list has zero targets, and null, wrong whole-field types, empty
  strings and bad list elements get located diagnostics. Valid siblings
  still match and `kind` only classifies. [Frontmatter reader](../../change-detection/lib/src/documentation/frontmatter.rs),
  [public matrix](../../change-detection/lib/tests/l1/robustness.rs)

I checked `#[serde(default)]`, optional values, `filter_map`,
`unwrap_or_default()`, and `.ok()` at the loader and decision
boundaries. The declared-input validators preserve the shape and path
outcomes described in the previous-finding table.

## Unblocked Findings

### R8-F1 (high): Rust re-exports lose their evidence in the report

**Authority — plan and spec.** Plan rule 10 says “Project reexports with
their evidence and confidence.” The spec names re-exports under source and
public interface and requires effects to carry an origin. Renaming
`pub use engine::run as start;` to `pub use engine::run as launch;` changes
the name a downstream caller imports. The report contains changed lines
without identifying the re-export, and the plain command presents an empty
effects list for that edit. [Plan rule 10](plan.md#necessary-rules),
[spec on source and public interface](spec.md#source-and-public-interface)

The defect class is discarding extracted re-export facts before comparing
source or forming effects. Tree Hugger requests re-export analysis on the
captured tree, but Change Detection projects declarations, occurrences and
syntax limits without reading that result. The existing schema can carry an
effect's re-export marker, location and confidence.
[Captured capabilities in Tree Hugger](../../tree-hugger/lib/src/file/captured.rs#L25),
[captured fact projection in Change Detection](../../change-detection/lib/src/source/facts.rs#L126),
[report evidence](../../change-detection/lib/src/report.rs#L1165)

I staged one edit at a time in copies of Tree Hugger's Rust re-export
fixtures and in a self-contained library with a same-file `engine` module.
Tree Hugger's 35 passing Rust re-export tests check the source facts before
they reach Change Detection.
[Rust re-export fixtures](../../tree-hugger/lib/tests/fixtures/reexports/rust),
[extraction tests](../../tree-hugger/lib/tests/l1/symbols_reexports_rust.rs)

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R8-F1.1 | Named re-export projection | Change the named member in `pub use engine::run;` | JSON keeps the old and new unassigned ranges and has no forwarding evidence. | Identify the old and new forwards with their source locations and supported confidence. |
| R8-F1.2 | Aliases, nested scopes and restricted visibility | Rename a public alias, change a nested forwarded name, and change a `pub(crate) use` member | No re-export evidence in any report. A changed enclosing module can still appear as a declaration change. | Identify the forwarding names and their scope with old/new locations. Treat restricted visibility as written. |
| R8-F1.3 | Grouped and `self` imports | Rename one grouped alias or the alias on `self` | Only the changed source line represents the forward. | Use the extracted leaf location to show the affected forward without claiming an unchanged sibling changed. |
| R8-F1.4 | Wildcard and namespace forwarding | Narrow `pub use engine::*;` to a named export and rename a `pub extern crate` alias | The change is unassigned text with no forwarding evidence. | Preserve the old wildcard or namespace syntax as a located observation. Keep a wildcard's expanded membership uncertain. |
| R8-F1.5 | Conditional evidence and limits | Change a forwarding item from `#[cfg(unix)]` to `#[cfg(not(unix))]` | JSON records unassigned ranges and no conditional limit or forwarding evidence for the edit. | Preserve the conditional boundary and the side-local forwarding evidence. |
| R8-F1.6 | Downstream effects of a changed declaration | Edit the body of the same-file `engine::run` alongside an unchanged public alias and an ordinary call | The call produces the existing occurrence effects. Neither side has an effect for the forwarding site. | Carry the alias as an effect when the captured evidence supports the link. Keep unresolved source targets advisory. |
| R8-F1.7 | JSON and human output | The alias rename from .2 through `--json` and `--plain` | JSON has no re-export evidence and plain displays “No possible effects were found.” | Expose the produced evidence in JSON and describe the resulting possible effect in the existing human summary. |
| R8-F1.8 | Negative and uncertainty controls | Change a private import, a function-local use, a macro body with forwarding tokens, and a malformed use | Clean. Private and local uses gain no forwarding claim. The macro edit gets a macro limit and malformed syntax retains the recovered range. | Keep ordinary imports private and preserve the existing limits when expansion or parsing cannot establish the forward. |

Use the existing captured re-export facts and report fields. Retain the
written forwarding names and locations, connect them to a declaration only
at the confidence the available evidence supports, and keep the limit for
a conditional or unresolved target. Use the written syntax as the boundary
for wildcard and macro observations. Add public Level 1
cases for forwarding edits and an unchanged re-export of a changed
declaration, plus the alias CLI control.
[Effect assembly](../../change-detection/lib/src/source/compare.rs#L849),
[plain and terminal effect renderer](../../change-detection/cli/src/render.rs#L258)

### R8-F2 (high): Rust module walks omit statically resolved placements

**Authority — plan and spec.** Plan rule 11 says to associate changed tests
“with all known targets” and to use module paths established by literal Rust
module declarations, including `#[path]`. The spec requires both production
and test roles when present. This repository shares test helpers through
literal paths across packages, and the CI planner's build script imports
Rust source the same way. Dropping those routes loses the test target or
the fact that an edit also affects a build script.
[Plan rule 11](plan.md#necessary-rules),
[spec on tests](spec.md#tests-and-coverage),
[Biscuit File test helper import](../../biscuit-file/lib/tests/l1/path_lookup_guard.rs#L6),
[CI Planner build script import](../../ci-planner/lib/build.rs#L8)

The defect class is excluding a statically resolved module route before
projecting roles, test candidates and limits. Change Detection marks every
path attribute on an enclosing inline module as unsupported, looks up
standard target walks through the source's nearest package manifest, and
checks build-script context only at the root file.
[Module projection](../../change-detection/lib/src/source/facts.rs#L182),
[Cargo target walk](../../change-detection/lib/src/cargo/targets.rs#L263),
[Cargo context lookup](../../change-detection/lib/src/cargo.rs#L353)

I reused the public gated helper fixture with a changed ordinary helper and
an attributed test. Each staged probe varied the route to the file. For the
module-path cases, a separate `rustc --test` compilation and test listing
established the actual path independently of the advisory report.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R8-F2.1 | Tree Hugger capture to module walk | `#[cfg(test)] #[path = "custom"] mod tests { mod support; }` in `src/lib.rs`, with `src/custom/support.rs` | Tree Hugger captures the literal ancestor path. The JSON test has a known lib target and null module path. The helper is production-only and plain output shows unknown paths. The fixture lists `tests::support::check`. | Keep the resolved path, test role and conditional limit for the child. |
| R8-F2.2 | Directory base and child path composition | Literal inline override under a flat external file, a `mod.rs` parent, an explicitly routed parent, two inline overrides, and an inline override with a direct child `#[path]` | The compiled fixtures list the expected full names. The command reports null module paths and production-only helpers in all cases. | Resolve each captured literal with the directory base of its route and retain the full module chain. |
| R8-F2.3 | Roles, limits and candidate projection with a surviving route | Import the child on an unconditional path in addition to the test-gated inline override | JSON retains only the production alias and role, with the unknown-path limit on the parent. The compiled fixture lists both tests. | Keep both module identities and both roles. Put the conditional limit on the reached source. |
| R8-F2.4 | Pairing identities across sides | Rename only the inline alias from `tests` to `smoke` while editing the helper file | One modified candidate with null module path replaces the two established side-local identities. | Report the removed old candidate and added new candidate with their respective module paths. |
| R8-F2.5 | Target walks across a package boundary | `app/tests/check.rs` loads `engine/src/support.rs` with a literal relative path, beside `engine`'s own normal module | The source owner is correctly `engine`. Only its library candidate appears and the helper loses the test role. The app test target independently lists `support::check`. | Keep file ownership and also report the test's placement in `app`, with both roles on the shared helper. |
| R8-F2.6 | Root entry and file without an owning package | A named explicit test root points into another package, or an app test reaches a shared source file below a virtual workspace root | An explicit cross-package test root is omitted beside the library. At a virtual workspace root the report omits the package and targets even though the app import is literal. | Use the proper consuming package and root or module path for each proven placement. |
| R8-F2.7 | Cargo build-script route and source limit | Default `build.rs` loads an adjacent module, and an explicit build script uses `#[path]` to load its helper | Editing either helper emits no build-script limit. The default probe instead reports an unknown ordinary target for its test candidate. | Mark the reached file as build-script source. Preserve its unresolved ordinary test identity where no ordinary target is known. |
| R8-F2.8 | Build script and ordinary test sharing a descendant | An explicit test shares the build-script root, and only its child module changes | The test target and module are known. Its ordinary helper is test-only and no build-script limit is present. The same root compiled in build mode also calls the helper. | Keep the known test identity, both roles and the build-script limit. |
| R8-F2.9 | Conventional and direct literal controls | Ungated and gated conventional roots, normal inline ancestors, direct plain/raw paths, a child literal under a conventional inline ancestor, and the shared build-script root | Clean. The exact prior roles, module paths and limits survive, including the known test at the shared build-script root. | Preserve those paths while adding the missing routes. |
| R8-F2.10 | Unavailable and uncertain path controls | A conditional path on an inline ancestor, a conditional direct path, an escaped attribute value outside the current captured literal subset, and the prior ambiguous or circular module cases | Clean as uncertainty controls. The report keeps limits for the unresolved routes. The escaped value is currently outside Tree Hugger's supported path forms. | Preserve uncertainty outside the supported literal forms and keep independent established placements. |

Carry the captured inline path attributes into the existing module walk so
it can resolve its directory at each step. Make the package walk account
for captured roots and imports that reach a file outside their own
manifest directory. Keep the file owner separate from the packages of its
test placements. Carry build-script participation through the same literal
routes and retain the existing build limit. Reuse the request-scoped parse
cache and side-local module results when wiring the additional routes.
The report already represents the individual test placements, roles and
limits. [Captured inline path metadata](../../tree-hugger/lib/src/file/captured.rs#L118),
[test placement projection and pairing](../../change-detection/lib/src/source/compare.rs#L664),
[Rust limit projection](../../change-detection/lib/src/source/compare.rs#L773)

### R8-F3 (medium): Raw identifier spelling can change a Rust test identity

**Authority — spec and plan.** The spec identifies candidates by package,
target, module path and declaration name on each side. Plan rule 11 pairs
declarations by full containment chain, kind and in-file qualified name.
An edit that changes `mod r#support` to `mod support` can make the report
remove and add `support::check` even though the actual module name and test
are stable. A raw identifier uses a prefix to allow words that Rust
otherwise reserves, such as `r#async`.
[Spec test identities](spec.md#tests-and-coverage),
[plan rule 11](plan.md#necessary-rules)

The defect class is mixing written identifier spelling and module file
lookup spelling in the decisions that compare candidate identities. The
walker removes the prefix on an out-of-line module for file lookup and
then uses that same spelling in its identity. Inline module names and
function names come from captured declarations with the prefix intact.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R8-F3.1 | Direct conventional and explicit module paths | `mod r#async;` with `async.rs`, and the same alias using a direct `#[path]` | The right file is reached, but the reported module path is `["async"]`. The inline equivalent reports `["r#async"]`. | Keep file lookup independent of the representation used consistently across module identities. |
| R8-F3.2 | Enclosing inline paths and local test containers | A raw inline ancestor of an external module, and an inline test module inside a raw external module | Inline portions retain the prefix, while the external portion omits it. The compiled names confirm the two module segments reached. | Apply the same identifier identity rule to inherited and same-file module segments. |
| R8-F3.3 | Candidate comparison across sides | Remove the optional raw prefix from an inline module or the test function itself | The command produces an addition and removal. The fixture lists the same test name with either spelling. | Preserve a stable test identity across spelling-only edits. Keep the source text change where observed. |
| R8-F3.4 | Ordinary names and explicit test names | Remove the optional prefix from an external module alias, and change the body of a test named `r#async` in a plain module | The external alias pairs as stable. The raw function body edit gives one modified test. | Retain those outcomes across the spelling and placement cases above. |

Choose one source identifier representation for matching at every Rust test
identity input. Keep the written spelling available for declaration
reporting and the unescaped lookup spelling for repository filenames.
[Cargo file lookup and module path](../../change-detection/lib/src/cargo/targets.rs#L319),
[declaration pairing](../../change-detection/lib/src/source/compare.rs#L424),
[test candidate construction](../../change-detection/lib/src/source/compare.rs#L666)

## Blocked Findings

None. Existing report fields and captured source facts support the repairs,
and the advisory delivery decision still applies.

## Recurrence

- **R8-F1** is a newly found sibling of the lost source observations in
  **R1-F1**. That sweep checked a changed `pub use` as an unassigned range.
  It missed the separate forwarding evidence between Tree Hugger's
  extraction, Change Detection's effect collector, and the JSON and
  human reports. The unassigned-range control still passes.
  [Review 1 source span finding](review-1.md#r1-f1-high-incomplete-rust-spans-hide-declaration-and-implementation-changes)
- **R8-F2** is a newly found sibling of **R7-F2**, which followed
  **R6-F4**. Those checks covered route qualifiers, direct literal imports,
  placements from the file owner's ordinary Cargo targets, and coincident
  build-script and test roots. The sweep missed an enclosing literal
  directory override, captured targets and imports outside the source
  owner's package, and descendants of build-script roots. The additional
  checks stay within captured literal routes.
  [Review 7 placement finding](review-7.md#r7-f2-high-rust-reports-lose-test-roles-and-target-identities-established-by-module-placement),
  [review 6 identity finding](review-6.md#r6-f4-high-rust-test-identities-can-disappear-or-be-attributed-to-the-wrong-side)
- **R8-F3** is another new sibling of **R6-F4**. The original identity
  sweep checked actual module moves, target changes and unknown contexts.
  It missed the two identifier producers and their consumers when the
  written form changes and the Rust name stays the same.
  [Review 6 identity finding](review-6.md#r6-f4-high-rust-test-identities-can-disappear-or-be-attributed-to-the-wrong-side)

## Implementation-record correction

I narrowed the review 7 ledger and completion summary to the literal routes
and shared build-script roots that were verified. A dated note records the
staged probes and the compiled module-path control.
[Review 7 repair log correction](log.md#record-correction-2026-11-29-review-8)
