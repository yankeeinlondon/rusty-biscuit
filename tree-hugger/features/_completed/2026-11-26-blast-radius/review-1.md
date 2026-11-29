---
$schema: feature-review.yaml
ready: false
findings:
  - "R1-F1 (high): Unavailable source can produce a proven dangling dependency"
  - "R1-F2 (high): File and package selection change the identity of exact moves"
  - "R1-F3 (high): Historical Rust tests are classified using live manifests"
  - "R1-F4 (high): Rust field uses are missing from occurrences and same-file refs"
  - "R1-F5 (high): Go and Swift resolution trust unusable package configuration"
  - "R1-F6 (high): Outgoing references omit package coverage diagnostics"
  - "R1-F7 (high): Warm lookups leave missing cache indexes unrepaired"
  - "R1-F8 (high): Windows L1 tests exceed the time budget"
  - "R1-F9 (high): Blast-radius verbose output hides database fallback"
  - "R1-F10 (high): Narrow cache reads always load bundled metadata and imports"
  - "R1-F14 (high): A failed historical boundary read silently widens the scope"
  - "R1-F15 (high): Literal require loses calls through local member aliases"
  - "R1-F11 (medium): Default comparison accepts a direct origin HEAD ref"
  - "R1-F12 (medium): The formatting class selects file-level changes"
  - "R1-F13 (medium): Qualified-name filtering discards a PHP alias limitation"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: false
created: "2026-11-27T08:50:10-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
implemented_by: "claude/opus"
log: "/home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md"
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-1.md
next: 2026-11-26-blast-radius/review-2.md
---

# Blast Radius Review 1

**Production readiness: false.** In scratch checkouts, the shipped CLI
reported proven dangling dependencies through unreadable modules, lost
changes at package boundaries, and read live configuration to classify
historical Rust declarations. All findings have repairs within the existing
design. No finding needs an author ruling, and no decision merits a
separate post-cycle interruption.

## Findings

### R1-F1 (high): Unavailable source can produce a proven dangling dependency

**Authority — spec, Dependents.** A surviving use is dangling only when its
historical binding is unique and the resolver “proves the current lookup
has no target.” The defect class is using an incomplete model as proof that
a binding disappeared. A developer can see a conclusive removal warning
while a forwarding module still exists and is temporarily unreadable or
has a syntax error.

Start from the removed re-export case. Commit a function, a module that
forwards it, and a caller through the forwarding module. Delete the
function's file, then vary the forwarding module. Run
`hug blast-radius --no-cache --json` and inspect both the evidence and the
file coverage. The search builds its package model before checking
candidate-file parse coverage. The same proof decision is used for written
uses, declared type relations, and separately captured members.
[Package capture](../../lib/src/package/references/inventory.rs) ·
[Resolver inputs and evidence decisions](../../lib/src/package/references/search.rs#L88)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Current module capture and ECMAScript import/forwarding lookup | `caller.ts` imports from `entry.ts`. Keep `entry.ts` with invalid UTF-8 | Exit 1 with a file error and `resolved / dangling=true` on the caller | File error and limited evidence for the route |
| R1-F1.2 | Package model and ECMAScript recovery path | Leave the forwarding line in `entry.ts` and append an incomplete function declaration | Exit 1 with a syntax error and `resolved / dangling=true` | Coverage limit with no dangling proof |
| R1-F1.3 | Python relative module and forwarding lookup | The same invalid UTF-8 edit to `pkg/entry.py` in a regular package | Exit 1 and `resolved / dangling=true` | File error and limited evidence |
| R1-F1.4 | Rust module-path lookup | The same unreadable replacement for `src/entry.rs` reached by `crate::entry::gone()` | `name_only`, no dangling flag | Clean for this route. Missing module placement withholds proof |
| R1-F1.5 | Historical lookup | Keep a caller in a module absent from the base | The shared lookup returns `module_not_in_tree` before asking an adapter | Clean. Current spelling alone supplies no historical binding |
| R1-F1.6 | Shared decision for occurrences, relations and member sites | Adapter presents a limited current result, or a uniquely identified current replacement | `settle_lookup` withholds dangling in both cases. A valid TS replacement was also exercised through the CLI | Clean once the adapter preserves uncertainty |
| R1-F1.7 | Shared decision when a route really is absent | Delete `entry.ts` as well as the API file | The caller is resolved and dangling | Clean. Preserve the positive removal case |
| R1-F1.8 | JavaScript module probe | Repeat the TypeScript forwarding fixture in `.js` with unreadable `entry.js` | Exit 1 and resolved dangling call | Limited route |
| R1-F1.9 | C and C++ recursive include lookup | Keep a header which includes the deleted API header, but make the intermediate header unreadable | Both C's bare call and C++'s qualified call are resolved and dangling | Limited include routes |
| R1-F1.10 | Bash and Zsh source lookup | Keep the script sourcing the deleted API script, but make the intermediate script unreadable | Each adapter reports a resolved dangling function call | Limited source routes |
| R1-F1.11 | Lua and Perl forwarding lookup | Make the Lua returned-module forwarder or Perl exported-subroutine forwarder unreadable | Each adapter reports a resolved dangling call through the forwarder | Limited forwarding route |
| R1-F1.12 | Go, Swift and Scala package lookup | Delete the declaration, then make a second source in the same package/module/namespace unreadable | Each adapter reports a resolved dangling call with no way to reject a replacement in the unreadable file | Limited lookup in the affected scope |
| R1-F1.13 | Java, C# and PHP namespace lookup | Delete the declaration, then make a second file in the same namespace/package unreadable | The Java and C# member uses and the PHP function call are resolved and dangling | Limited lookup in the affected scope |

Carry unavailable and unreliable sources into the package model as unknown
routes. A targeted conservative fallback for unresolved lookups in a
family with incomplete source coverage is sufficient if identifying each
uncertain route would require extensive new machinery. Keep file-level
diagnostics and add L1 cases that distinguish deleted, unreadable, recovered
and valid replacement modules in the shared decision. Certainty must also
be preserved when selecting a current cross-file target from a partial
model. The current first-pass dangling fixtures use TypeScript extensions
for every ECMAScript case. Exercise the declaration removal, file deletion,
file move and removed-forwarder controls with JavaScript importers too,
so the separate JS module probe receives the required L1 coverage.

### R1-F2 (high): File and package selection change the identity of exact moves

**Authority — spec, Matching, Package scope, and `hug blast-radius`.**
Pair an exact move within the active scope, exclude nested packages, and
match the resulting file-level entry on either path. The defect class is
applying eligibility and result filtering at the wrong stage. Tree
Hugger's comparison pairs moves after applying the user's filename filter.
The blast-radius layer removes nested-package rows and retains their errors
after that pairing and analysis. Moving a file between two packages can
therefore suppress the addition or removal the user came to see.
[Source selection](../../lib/src/package/capture.rs#L141) ·
[Move pairing](../../lib/src/change/compare.rs#L223) ·
[Scope and change selection](../../lib/src/blast_radius/mod.rs#L138)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Rename detection control | Move `src/old.rs` to `src/new.rs` with identical bytes | One file-level move with both paths | Clean |
| R1-F2.2 | Current-side file selector | Repeat the move with `--file src/new.rs` | One added function, including with `--no-dependents` | The same file-level move |
| R1-F2.3 | Base-side file selector | Repeat the move with `--file src/old.rs` | One removed function | The same file-level move |
| R1-F2.4 | Nested package to parent package | Move byte-identical `nested/src/lib.rs` into the invocation package | A file-level move names the excluded package | One added function |
| R1-F2.5 | Parent package to nested package | Reverse that move | Zero entries | One removed function |
| R1-F2.6 | Scope and error reporting | Break the syntax of only the nested package's file | Exit 1 and a nested-file error | Exit 0 and an empty report for the parent |
| R1-F2.7 | Count, JSON Lines and text projections | Select one exact-move path in the earlier fixture | Shared report already holds an added/removed symbol. Count printed `1` for the wrong entry, and the text and JSON Lines writers consume the same entries | Preserve the move before presentation |
| R1-F2.8 | Declaration commands | `--changed-files` uses current-path selection, while `--changed` consumes only added or modified records | The whole-file selector never consumes a move identity. A filtered exact move also appeared as an addition in `functions --changed`. The unfiltered run omitted it | Keep whole-file behavior. The declaration-level selector should omit unchanged declarations in an exact move under the same comparison rule |

Apply checkout and package eligibility before pairing, with the base
manifest for base paths and live scope for current paths. Apply the user's
file selector to each paired result, checking both paths for a file-level
move. Keep the package inventory skip for count and changes-only modes.
Add L1 probes for both move directions and an excluded syntax error.

### R1-F3 (high): Historical Rust tests are classified using live manifests

**Authority — spec, Changed symbols and Analysis is addressed by content.**
Use the base tree for historical path-dependent facts such as package
layout and test-file classification. The defect class is reading live
configuration to project a historical record. Tree Hugger's
`SourceFile::from_historical_bytes` supplies a base path, but the query
result classifies that path by asking whether a `Cargo.toml` exists on disk.
The resulting visibility flag is also the value read by the selectors.
[Historical source constructor](../../lib/src/file/source_file.rs#L115) ·
[File-wide classification and projection](../../lib/src/file/query.rs#L512) ·
[Rust test-directory detection](../../lib/src/file/extract/flags.rs#L174)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Base record and `--tests-only` | Commit `Cargo.toml` and `tests/old.rs`. Delete both | Removed `scenario` disappears from `--tests-only` | Include the historical integration test |
| R1-F3.2 | Base record and `--exclude-tests` | Same fixture | Removed `scenario` appears under `--exclude-tests` | Exclude the historical integration test |
| R1-F3.3 | False test assignment | Commit the source without a manifest. Delete the source and add `Cargo.toml` | `--tests-only` reports the removal | Treat the old declaration as ordinary code |
| R1-F3.4 | Control and current declarations | Delete the Rust test but leave `Cargo.toml`. Review the current record path and declaration-only change output | Correct test filtering in the control. Current records use current layout and removed records never appear in declaration commands | Clean |
| R1-F3.5 | Warm and uncached query results | Examine the shared completion step after each lookup | Both use live `is_test_file` and the filtered-result reuse check reads it again | Supply the same captured historical fact to both paths |
| R1-F3.6 | Other languages' file-wide test rules | Change only package markers around Go, Python and JS/TS files | Their tests are determined by the recorded filename, so the live-manifest mutation cannot alter their classification | Clean for this class |

Capture the historical classification from the pinned tree and carry it
into record projection, filtering and cache identity as specified. Use the
same explicit input for current files so a shared analysis cannot acquire
the wrong classification by reading a different checkout. An L1 test
should assert the raw record flag and both filter directions with and
without cache reuse.

### R1-F4 (high): Rust field uses are missing from occurrences and same-file refs

**Authority — spec, Member access.** Field reads, writes, literal
initializers and patterns become occurrences with the field and written
receiver. The defect class is a parallel evidence path visible to one
consumer only. In a Rust fixture with `Point { x: 1 }`, `p.x` and
`Point { x }`, blast radius reported three established field uses.
The complete source index omitted the field accesses, and `hug refs x
src/lib.rs --json` omitted the same-file field evidence. The standalone
`x` in the pattern's return expression was a use of the local binding.
[Package member capture](../../lib/src/package/references/rust.rs) ·
[Evidence merge](../../lib/src/package/references/search.rs#L450) ·
[Reference report](../../cli/src/refs.rs)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Tree Hugger complete index and file-local query | `p.x`, `Point { x: 1 }`, `Point { x }` | No field occurrence at the three tokens in `hug --json-full symbols` | One per field site, preserving the shorthand's separate local semantics |
| R1-F4.2 | Package blast-radius collector | Same source with the field type changed | Three established uses. The field collector has a single `Usage` role for these sites | Preserve the proven field entries and the declared read/write distinction in package evidence |
| R1-F4.3 | Incoming `hug refs` | Select the same-file field and inspect its JSON | No established field sites. The CLI adds only cross-file resolved package rows to file-local results | Show the same-file evidence and retain proven cross-file evidence |
| R1-F4.4 | `hug refs --callers` and `--callees` | Follow the call-only filters for the same non-call field uses | Contract excludes non-calls in both directions | Clean. Adding field occurrences must preserve call-only filtering |
| R1-F4.5 | Persistent occurrence storage and use-name index | Follow the existing occurrence encoder and projection | Neither receives the package-only member facts, so reading the warm source cannot surface them | Warm, cold and explicit no-cache results expose the same field sites |

Share the field representation across the occurrence query and package
resolution. Reuse occurrence ownership and storage validation, and keep the
package layer responsible for proving written types. Extend the existing
Rust L1 fixture to pin all four forms, same-file refs and warm occurrence
round-trip.

### R1-F5 (high): Go and Swift resolution trust unusable package configuration

**Authority — design, Input Robustness Matrix, Go `go.mod` row.** Invalid
documents produce a located limitation and no configuration-derived
proof. Replacements and workspace configuration limit affected routes. The
Swift resolver table also limits custom target layouts. The defect class is accepting configuration without establishing that it
supports the route. Sniff's `parse_go_mod` validates the module directive
and block structure but accepts an incomplete `replace` or `require`
line when it has one argument. Tree Hugger's runtime configuration list
omits `go.work` on both sides.
[Sniff Go reader](../../../sniff/lib/src/filesystem/repo/go.rs#L273) ·
[Tree Hugger Go resolver](../../lib/src/package/references/go.rs#L61) ·
[Captured configuration names](../../lib/src/package/references/config.rs#L14) ·
[Tree Hugger Swift layout reader](../../lib/src/package/references/swift.rs#L103)

Start with a module `example.com/app`, a declaration in `lib/lib.go`, and
`main.go` importing `example.com/app/lib`. Edit the declaration and change
one configuration input at a time. Use `hug blast-radius --no-cache
--json` to see whether the route is proven and where the error is reported.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F5.1 | Module identity control | Valid `module example.com/app` and `go 1.23` | `resolved` | Clean |
| R1-F5.2 | Replacement line | Replace the version line with incomplete `replace example.com/other` | `resolved`, empty config limits | Located invalid-document limitation and no config-derived proof |
| R1-F5.3 | Requirement line and document validity | Put incomplete `require example.com/b` on that line | Same silent proof | Same located limitation |
| R1-F5.4 | Workspace configuration | Add `go.work` with `use .` and `replace example.com/app/lib => ./other` | Same silent proof | A limit for routes the workspace can redirect |
| R1-F5.5 | Valid replacement | Valid `replace example.com/app/lib => ./another` in `go.mod` | The affected caller is `name_only` with an unsupported-config reason | Clean at the per-route decision |
| R1-F5.6 | Module validator and document controls | Duplicate module line. Review absent, empty, quoted, comment and trailing-token cases in the Go loader tests | Duplicate is rejected with line and column through the CLI. Existing tests pin the remaining directive shapes | Clean where the validator rejects the document. Add public coverage for the directive shapes above |
| R1-F5.7 | Historical capture and both report commands | Follow the same configuration through `capture_base`, `PackageConfig::read_live`, and the shared resolver build | The base and current readers use the same file list and Go parser. Incoming and outgoing proofs inherit the omissions | Enforce the boundary on both sides. Preserve the independent report diagnostics addressed in R1-F6 |
| R1-F5.8 | Swift custom target layout | Take the existing `Package.swift` fixture with `path: "Custom"`. Insert one space before the colon | `path:` reports a limit. `path :` emits no config warning and reports a resolved call from an assumed default source location | The target setting limits proof in either spelling |
| R1-F5.9 | Swift sibling argument and dependency exclusion | Use `sources : ["Custom.swift"]`, then a conventional target with a local `.package(path: …)` dependency | Both resolve with no config warning. The first repeats the whitespace defect and the second correctly exempts the dependency | Recognize both target labels with layout around the token, while retaining the dependency exemption |

Validate the structure of directives used for proof. For the workspace
case, a located unsupported-config limit when a recognizable workspace
can change the affected resolution is enough. The repair does not need to
implement Go module loading. Add fixtures for malformed inline and block
entries, a valid replacement, and workspace config changes on both sides.
In Swift, recognize an argument label and its following colon as separate
tokens so ordinary layout cannot enable default-path proofs.

### R1-F6 (high): Outgoing references omit package coverage diagnostics

**Authority — spec, Package scope and Import resolution.** Reports show
files and reference forms that could not be analyzed, and the boundary
notice covers language support even on empty reports. The defect class is
dropping a diagnostic when projecting the same package search into a
different report direction. `tree-hugger-cli` copies diagnostics from the
incoming report. The outgoing tool asks Tree Hugger's `package_targets`
for target rows alone, so the user sees the unresolved call without the
reason it cannot be checked.
[Incoming and outgoing projections](../../cli/src/refs.rs#L615) ·
[Public target lookup](../../lib/src/package/references/mod.rs#L313)

Use a TypeScript or JavaScript file that imports `serve` through a
configured alias. Start with a valid `paths` map, then change the map to
`null`. Compare `hug refs --callees caller caller.ts --json` against the
incoming report for `serve` and `hug blast-radius --json` after editing the
declaration.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F6.1 | Valid alias control | `paths` maps `@api` to the named source | Cross-file proof in both directions | Clean |
| R1-F6.2 | Complete and incoming-call `hug refs` | Null `paths` in `tsconfig.json` and then `jsconfig.json` | No proof and a located `/compilerOptions/paths` diagnostic in each mode | Clean |
| R1-F6.3 | Outgoing JSON | Same mutation in both configs | No proof, empty `config_limits` and no resolver config reason | Same located diagnostic as the incoming reports |
| R1-F6.4 | Outgoing plain/styled coverage, unreadable and parse-limited files | Follow the outgoing package result into the shared rendering code | It has no fields for the three diagnostic kinds supplied by incoming search. Both output paths consume the same empty coverage | Retain package diagnostic information even if no target was found |
| R1-F6.5 | Blast-radius JSON and count | Same mutation, with an edit to the declaration | JSON reports a located limit and name-only evidence. Count prints one change with no resolver work | Clean. Count intentionally skips dependency coverage |

This is a consumer failure after validation. The JSONC loader tests
already distinguish omitted and empty maps, null and wrong types, mixed
and wholly invalid target arrays, duplicate keys, invalid trailing
content, and valid comments and trailing commas. The two config names
share that loader, with a JavaScript wiring test. Pass the resulting
coverage through the outgoing search and add L1 controls for both output
directions, plus a located text diagnostic assertion.
[JSONC public-result tests](../../lib/tests/l1/tsconfig_loader.rs)

### R1-F7 (high): Warm lookups leave missing cache indexes unrepaired

**Authority — spec, Sections, not one entry, and Reuse and maintenance.**
“A missing index projection is a miss too. Rebuild it with the section it
describes before using it to exclude candidate files.” The defect class
is a damaged cache index that falls back indefinitely. A sound analysis
can be served while the associated search index remains invalid. The
first fallback gives the correct answer, but every subsequent search
repeats candidate work, including for databases left behind by an index
revision change.
[Name-index lookup](../../lib/src/cache/symbol_cache.rs#L513) ·
[Trusted marker checks](../../lib/src/cache/store/reader.rs#L169) ·
[Write coverage decision](../../lib/src/cache/store/writer.rs#L156)

Warm `hug blast-radius --json` against an isolated SQLite database with
a changed API and one caller. Remove the rows from `projection` while
leaving the sections intact. Run the same command twice. Both reports
still found the caller and the marker table stayed empty after both
runs. The unedited database had markers for all five index types.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F7.1 | Use-name lookup | Coverage marker removed from a complete section | Returns Unknown. The subsequent occurrence cache hit leaves the marker missing | Rebuild and trust the repaired index on subsequent runs |
| R1-F7.2 | Import-name lookup | Same mutation in the aliased-import index | Returns Unknown and remains unknown after the same report | Rebuild alongside the source import section |
| R1-F7.3 | Declared-name, export-name and implementation-member indexes | Same marker removal | Warm package model does not read or repair any of the three markers. The existing write path rebuilds only when an analysis is replaced | Rebuild the affected indexes through the common writer |
| R1-F7.4 | Markers invalidated by a row edit or old revision | Inspect the same reader path on marker invalidation, non-current revision or count mismatch | All take the same Unknown branch as a missing marker | Rebuild for each invalid state |
| R1-F7.5 | Corrupt section and deliberate coverage widening | Existing `a_changed_projection_loses_its_marker_and_the_next_publish_rebuilds_it` test forces each rewrite | Both already rebuild every marker | Clean. The extra rewrite currently masks the missing-index-only defect |
| R1-F7.6 | Cold or valid computed-empty lookup | Unedited fixture or cache with no rows yet | Normal cold publication and trusted markers for the indexes that coverage supplies | Clean. Missing coverage differs from a verified empty index |

Repair from the verified section or reanalyze that section once. Keep the
row and marker update atomic and guard it by the analysis generation. Add
one L1 test that damages only an index, checks report equality and asserts
that the next warm search can use it.
[Existing repair test](../../lib/tests/l1/cache_store.rs#L499)

### R1-F8 (high): Windows L1 tests exceed the time budget

**Authority — review acceptance, A Slow Test Is a Failing Test.** A test
at or above 10 seconds fails even on a loaded host. A test between five
and ten seconds in a loaded run has to finish at or below five seconds
on the same host in isolation. The defect class is multiplying work
inside individual L1 cases. The existing Windows feature checkout
matched 899 reviewed source, grammar and package-manifest files.
The canonical package run passed all 6,285 assertions and recorded 52
tests at or above five seconds. Three exceeded ten seconds. The two
lexical cache cases and the import statement/projection case were also
over five seconds when scheduled alone.

Windows reported 12 logical processors, 5% CPU at package-run start
and 93% during a package-run sample. Serial batch invocations used
`NEXTEST_TEST_THREADS=1` and began at 7% CPU. The earlier package column
uses the slowest saved duration for the same test in the recorded
implementation runs from the storage work through the last phase.
A dash means no matching saved timing for that column. Rows that now
run below the threshold show where the earlier result no longer
reproduces. Since the current package run has a measured load, an
under-ten-second package case can use the isolated result under the
review's allowance.
[Recorded Windows results](implementation-log.md#L1518) ·
[Lexical cache test cases](../../lib/tests/l1/symbols_cache_lexical.rs) ·
[Index corruption loop](../../cli/tests/changed/index_corruption.rs#L6) ·
[Cold and warm refs loop](../../cli/tests/symbols/refs.rs#L2784)

<details>
<summary>Individual Windows timings and repair rows</summary>

| Instance | Nextest site | Earlier Windows package run (slowest saved) | Review Windows package run | Review Windows isolated | Expected |
| --- | --- | ---: | ---: | ---: | --- |
| R1-F8.1 | `symbols_cache_lexical::lexical_inventory_js` | 12.887 s | 13.455 s | 10.435 s | Bring the case within budget |
| R1-F8.2 | `symbols_cache_lexical::lexical_inventory_ts` | 13.065 s | 12.934 s | 8.834 s | Bring the case within budget |
| R1-F8.3 | `symbols_cache_imports::stored_imports_actual_statement_boundaries_and_roles_survive_every_projection` | 10.021 s | 11.628 s | 6.870 s | Bring the case within budget |
| R1-F8.4 | `grouping_reports::stats_option_conflicts_remain_argument_errors` | 5.031 s | 5.073 s | 2.821 s | Within the loaded allowance with an isolated result |
| R1-F8.5 | `index_corruption::linked_0` | 7.918 s | 6.669 s | 4.407 s | Within the loaded allowance with an isolated result |
| R1-F8.6 | `index_corruption::linked_1` | 8.226 s | 6.635 s | 3.719 s | Within the loaded allowance with an isolated result |
| R1-F8.7 | `index_corruption::linked_103` | 8.180 s | 6.574 s | 3.764 s | Within the loaded allowance with an isolated result |
| R1-F8.8 | `index_corruption::linked_11` | 8.034 s | 6.502 s | 3.792 s | Within the loaded allowance with an isolated result |
| R1-F8.9 | `index_corruption::linked_12` | 8.053 s | 6.352 s | 3.760 s | Within the loaded allowance with an isolated result |
| R1-F8.10 | `index_corruption::linked_13` | 8.338 s | 6.714 s | 3.656 s | Within the loaded allowance with an isolated result |
| R1-F8.11 | `index_corruption::linked_16` | 8.034 s | 6.253 s | 3.751 s | Within the loaded allowance with an isolated result |
| R1-F8.12 | `index_corruption::linked_20` | 8.047 s | 6.553 s | 3.725 s | Within the loaded allowance with an isolated result |
| R1-F8.13 | `index_corruption::linked_31` | 8.091 s | 6.243 s | 3.677 s | Within the loaded allowance with an isolated result |
| R1-F8.14 | `index_corruption::linked_4` | 7.903 s | 6.544 s | 3.740 s | Within the loaded allowance with an isolated result |
| R1-F8.15 | `index_corruption::linked_8` | 7.412 s | 6.471 s | 3.609 s | Within the loaded allowance with an isolated result |
| R1-F8.16 | `index_corruption::linked_84` | 7.793 s | 6.167 s | 3.790 s | Within the loaded allowance with an isolated result |
| R1-F8.17 | `index_corruption::main_0` | 7.140 s | 5.828 s | 3.543 s | Within the loaded allowance with an isolated result |
| R1-F8.18 | `index_corruption::main_1` | 7.436 s | 5.679 s | 3.555 s | Within the loaded allowance with an isolated result |
| R1-F8.19 | `index_corruption::main_103` | 7.117 s | 5.944 s | 3.436 s | Within the loaded allowance with an isolated result |
| R1-F8.20 | `index_corruption::main_11` | 6.867 s | 5.646 s | 3.408 s | Within the loaded allowance with an isolated result |
| R1-F8.21 | `index_corruption::main_12` | 6.878 s | 5.738 s | 3.337 s | Within the loaded allowance with an isolated result |
| R1-F8.22 | `index_corruption::main_13` | 6.825 s | 5.737 s | 3.367 s | Within the loaded allowance with an isolated result |
| R1-F8.23 | `index_corruption::main_16` | 6.874 s | 5.800 s | 3.330 s | Within the loaded allowance with an isolated result |
| R1-F8.24 | `index_corruption::main_20` | 7.064 s | 5.894 s | 3.500 s | Within the loaded allowance with an isolated result |
| R1-F8.25 | `index_corruption::main_31` | 7.022 s | 5.800 s | 3.536 s | Within the loaded allowance with an isolated result |
| R1-F8.26 | `index_corruption::main_4` | 7.294 s | 6.011 s | 3.268 s | Within the loaded allowance with an isolated result |
| R1-F8.27 | `index_corruption::main_8` | 7.168 s | 6.127 s | 3.428 s | Within the loaded allowance with an isolated result |
| R1-F8.28 | `index_corruption::main_84` | 7.156 s | 6.110 s | 3.359 s | Within the loaded allowance with an isolated result |
| R1-F8.29 | `ownership::directory_alias_parent_committed::functions` | 5.053 s | 4.378 s | — | Clean in the review package run |
| R1-F8.30 | `ownership::directory_alias_parent_committed::types` | 5.052 s | 4.348 s | — | Clean in the review package run |
| R1-F8.31 | `ownership::directory_alias_parent_staged::functions` | 5.066 s | 4.005 s | — | Clean in the review package run |
| R1-F8.32 | `ownership::directory_alias_parent_staged::symbols` | 5.012 s | 4.155 s | — | Clean in the review package run |
| R1-F8.33 | `ownership::directory_alias_parent_untracked::symbols` | 5.114 s | 4.257 s | — | Clean in the review package run |
| R1-F8.34 | `ownership::dot_parent_committed::functions` | 5.046 s | 4.595 s | — | Clean in the review package run |
| R1-F8.35 | `ownership::dot_parent_committed::symbols` | 5.294 s | 4.489 s | — | Clean in the review package run |
| R1-F8.36 | `ownership::dot_parent_committed::types` | 5.314 s | 4.472 s | — | Clean in the review package run |
| R1-F8.37 | `ownership::dot_parent_untracked::functions` | 5.090 s | 4.250 s | — | Clean in the review package run |
| R1-F8.38 | `ownership::external_parent_committed::classes` | 5.026 s | 4.352 s | — | Clean in the review package run |
| R1-F8.39 | `ownership::external_parent_committed::functions` | 5.284 s | 4.704 s | — | Clean in the review package run |
| R1-F8.40 | `ownership::external_parent_committed::symbols` | 5.291 s | 4.442 s | — | Clean in the review package run |
| R1-F8.41 | `ownership::external_parent_committed::types` | 5.187 s | 4.292 s | — | Clean in the review package run |
| R1-F8.42 | `ownership::external_parent_staged::functions` | 5.126 s | 4.421 s | — | Clean in the review package run |
| R1-F8.43 | `ownership::external_staged_aliases_are_rejected_in_every_selector_and_report::symbols` | 5.302 s | 3.712 s | — | Clean in the review package run |
| R1-F8.44 | `ownership::nested_candidate_alias_cannot_return_changed_identity_to_outer_checkout::classes` | 6.303 s | 5.269 s | 3.119 s | Within the loaded allowance with an isolated result |
| R1-F8.45 | `ownership::nested_candidate_alias_cannot_return_changed_identity_to_outer_checkout::functions` | 6.848 s | 6.066 s | 3.444 s | Within the loaded allowance with an isolated result |
| R1-F8.46 | `ownership::nested_candidate_alias_cannot_return_changed_identity_to_outer_checkout::symbols` | 7.354 s | 5.895 s | 3.337 s | Within the loaded allowance with an isolated result |
| R1-F8.47 | `ownership::nested_candidate_alias_cannot_return_changed_identity_to_outer_checkout::types` | 6.924 s | 5.681 s | 3.291 s | Within the loaded allowance with an isolated result |
| R1-F8.48 | `ownership::nested_directory_parent_committed::functions` | 5.183 s | 4.540 s | — | Clean in the review package run |
| R1-F8.49 | `ownership::nested_directory_parent_committed::symbols` | 5.099 s | 4.631 s | — | Clean in the review package run |
| R1-F8.50 | `ownership::nested_directory_parent_committed::types` | 5.280 s | 4.688 s | — | Clean in the review package run |
| R1-F8.51 | `ownership::nested_directory_parent_staged::functions` | 5.078 s | 4.487 s | — | Clean in the review package run |
| R1-F8.52 | `ownership::nested_directory_parent_staged::symbols` | 5.069 s | 4.437 s | — | Clean in the review package run |
| R1-F8.53 | `ownership::nested_directory_parent_staged::types` | 5.017 s | 4.470 s | — | Clean in the review package run |
| R1-F8.54 | `ownership::nested_directory_staged_aliases_are_rejected_in_every_selector_and_report::symbols` | 5.032 s | 4.157 s | — | Clean in the review package run |
| R1-F8.55 | `ownership::nested_directory_untracked_aliases_are_rejected_in_every_selector_and_report::functions` | 5.046 s | 4.118 s | — | Clean in the review package run |
| R1-F8.56 | `ownership::nested_file_committed_aliases_are_rejected_in_every_selector_and_report::functions` | 5.005 s | 4.034 s | — | Clean in the review package run |
| R1-F8.57 | `ownership::nested_file_committed_aliases_are_rejected_in_every_selector_and_report::symbols` | 5.025 s | 4.093 s | — | Clean in the review package run |
| R1-F8.58 | `ownership::nested_file_parent_committed::functions` | 5.088 s | 4.292 s | — | Clean in the review package run |
| R1-F8.59 | `ownership::nested_file_parent_committed::symbols` | 5.196 s | 4.092 s | — | Clean in the review package run |
| R1-F8.60 | `ownership::nested_file_untracked_aliases_are_rejected_in_every_selector_and_report::types` | 5.042 s | 4.219 s | — | Clean in the review package run |
| R1-F8.61 | `ownership::recursive_file_alias_parent_committed::classes` | 5.128 s | 4.405 s | — | Clean in the review package run |
| R1-F8.62 | `ownership::recursive_file_alias_parent_committed::functions` | 5.691 s | 4.582 s | — | Clean in the review package run |
| R1-F8.63 | `ownership::recursive_file_alias_parent_committed::symbols` | 5.812 s | 4.558 s | — | Clean in the review package run |
| R1-F8.64 | `ownership::recursive_file_alias_parent_committed::types` | 5.996 s | 4.649 s | — | Clean in the review package run |
| R1-F8.65 | `ownership::recursive_file_alias_parent_staged::classes` | 5.259 s | 3.983 s | — | Clean in the review package run |
| R1-F8.66 | `ownership::recursive_file_alias_parent_staged::functions` | 5.482 s | 4.564 s | — | Clean in the review package run |
| R1-F8.67 | `ownership::recursive_file_alias_parent_staged::symbols` | 5.603 s | 4.172 s | — | Clean in the review package run |
| R1-F8.68 | `ownership::recursive_file_alias_parent_staged::types` | 5.540 s | 4.228 s | — | Clean in the review package run |
| R1-F8.69 | `ownership::recursive_file_alias_parent_untracked::classes` | 5.110 s | 3.782 s | — | Clean in the review package run |
| R1-F8.70 | `ownership::recursive_file_alias_parent_untracked::functions` | 5.361 s | 4.181 s | — | Clean in the review package run |
| R1-F8.71 | `ownership::recursive_file_alias_parent_untracked::symbols` | 5.524 s | 5.003 s | 2.211 s | Within the loaded allowance with an isolated result |
| R1-F8.72 | `ownership::recursive_file_alias_parent_untracked::types` | 5.508 s | 5.087 s | 2.275 s | Within the loaded allowance with an isolated result |
| R1-F8.73 | `refs::outgoing_import_and_local_provenance_keeps_cold_warm_reports_distinct` | 5.021 s | 4.794 s | 3.492 s | Clean in the review package run |
| R1-F8.74 | `reports::count_and_stats_apply_every_filter` | 6.980 s | 5.114 s | 3.180 s | Within the loaded allowance with an isolated result |
| R1-F8.75 | `reports::reports_consume_the_same_deferred_kind_records` | 6.499 s | 4.591 s | — | Clean in the review package run |
| R1-F8.76 | `symbols_cache_imports::java_commented_single_segment_on_demand_imports_keep_the_strict_stored_shape_matrix` | — | 5.276 s | 2.846 s | Within the loaded allowance with an isolated result |
| R1-F8.77 | `symbols_cache_imports::java_single_segment_on_demand_imports_keep_the_strict_stored_shape_matrix` | — | 5.368 s | 2.839 s | Within the loaded allowance with an isolated result |
| R1-F8.78 | `symbols_cache_imports::java_static_single_segment_on_demand_imports_keep_the_strict_stored_shape_matrix` | — | 5.303 s | 3.035 s | Within the loaded allowance with an isolated result |
| R1-F8.79 | `symbols_cache_imports::stored_imports_cs` | — | 5.499 s | 3.027 s | Within the loaded allowance with an isolated result |
| R1-F8.80 | `symbols_cache_imports::stored_imports_cs_generic` | — | 5.515 s | 2.948 s | Within the loaded allowance with an isolated result |
| R1-F8.81 | `symbols_cache_imports::stored_imports_go` | — | 5.320 s | 3.360 s | Within the loaded allowance with an isolated result |
| R1-F8.82 | `symbols_cache_imports::stored_imports_java` | — | 5.419 s | 3.039 s | Within the loaded allowance with an isolated result |
| R1-F8.83 | `symbols_cache_imports::stored_imports_java_shallow` | — | 5.408 s | 3.216 s | Within the loaded allowance with an isolated result |
| R1-F8.84 | `symbols_cache_imports::stored_imports_java_static` | — | 5.463 s | 3.115 s | Within the loaded allowance with an isolated result |
| R1-F8.85 | `symbols_cache_imports::stored_imports_js` | — | 5.084 s | 2.805 s | Within the loaded allowance with an isolated result |
| R1-F8.86 | `symbols_cache_imports::stored_imports_php` | — | 5.196 s | 2.975 s | Within the loaded allowance with an isolated result |
| R1-F8.87 | `symbols_cache_imports::stored_imports_php_group` | — | 5.174 s | 2.921 s | Within the loaded allowance with an isolated result |
| R1-F8.88 | `symbols_cache_imports::stored_imports_producer_inventory_witness_is_required_and_strict` | 6.614 s | 5.966 s | 3.782 s | Within the loaded allowance with an isolated result |
| R1-F8.89 | `symbols_cache_imports::stored_imports_py` | — | 5.160 s | 2.933 s | Within the loaded allowance with an isolated result |
| R1-F8.90 | `symbols_cache_imports::stored_imports_rust_group` | — | 5.120 s | 2.880 s | Within the loaded allowance with an isolated result |
| R1-F8.91 | `symbols_cache_imports::stored_imports_scala` | — | 5.035 s | 3.010 s | Within the loaded allowance with an isolated result |
| R1-F8.92 | `symbols_cache_imports::stored_imports_scala_group` | — | 5.059 s | 3.130 s | Within the loaded allowance with an isolated result |

</details>

Split independently useful cases so Nextest can schedule them
separately. The lexical and import tests repeat full analysis and
storage validation many times. Keep the individual assertions and
measure the slow stages before deciding whether to split by source,
load outcome or capability. For the process-heavy corruption and
reference fixtures, keep CLI checks for each independently implemented
decision and move repeated observations to in-process APIs where
the CLI wiring is already proven. The implementation record
distinguishes assertion success from the slow-test gate.

### R1-F9 (high): Blast-radius verbose output hides database fallback

**Authority — spec, One store, Fallback, and `hug blast-radius`.** Continue
in memory if the database cannot be used and explain the fallback under
`--verbose`. The defect class is discarding a storage diagnostic between
analysis and presentation. With a corrupt `TREE_HUGGER_DB`, the data is
correct, but a developer investigating slow repeated runs gets no
indication that nothing was cached.
[Blast-radius CLI entry point](../../cli/src/main.rs#L1545) ·
[Cache lookup results](../../lib/src/cache/symbol_cache.rs#L394)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F9.1 | Blast-radius JSON | Warm-capable TypeScript fixture with a file containing `not a database` as the cache | Exit 0 and correct caller. Empty stderr with `--verbose` | Correct result and one fallback reason on stderr |
| R1-F9.2 | Count and changes-only blast radius | Same corrupt database. Exercise `--count` and follow the shared changes-only comparison path | Count prints one change. The common path emits no fallback message | Same diagnostic when a cache lookup was attempted |
| R1-F9.3 | JSON Lines and listing | Same report construction feeds both writers | The fallback is already missing before either renders | Same one-time diagnostic, preserving stdout format |
| R1-F9.4 | Declaration modes and refs | Same fixture with `functions --changed`, `functions --changed-files` and `refs` | All three emit `cache: uncached fallback: corrupt database` | Clean |
| R1-F9.5 | Locked, corrupt and unknown-layout causes | Follow the shared unavailable-store result | All use the same cache result path. A database error does not become a Git or source error | Preserve fallback and the original reason |

Return the first cache-unavailable reason to the blast-radius command or
use the existing invocation-level diagnostic path. Keep normal output
and exit status intact and add one verbose L1 assertion.

### R1-F10 (high): Narrow cache reads always load bundled metadata and imports

**Authority — spec, Sections, not one entry.** An analysis has independent
sections and a command “reads only the sections it needs.” The table
reserves documentation and metrics for requests that ask for them, and
imports for their own consumers. The defect class is bundling and reading
optional data as mandatory cache input. The comparison's performance
design depends on warm narrow reads avoiding large payloads. In Tree
Hugger, documentation and metrics are encoded in the declaration rows.
Every query loads the imports section, even if it requested only
declarations.
[Section selection](../../lib/src/cache/symbol_cache.rs#L646) ·
[Stored record fields](../../lib/src/cache/storage/records.rs#L262) ·
[Section assembly](../../lib/src/cache/symbol_cache.rs#L808)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F10.1 | Item/member storage | Warm a full index for a documented callable, then run `hug functions --count --verbose` | The item row contains its docs and metrics, which the positional record decoder must read before projection | Skip optional metadata bytes for a declaration-only lookup |
| R1-F10.2 | Locals | A narrow query that selects locals after a wider stored query | The same record encoding includes docs and metrics in local rows | Decode metadata only when the query needs it |
| R1-F10.3 | Import rows | Remove only the Imports section after the successful warm count | The count stays correct but the CLI reports a missing section and reparses the file. `sections_for` always includes Imports and the assembler requires it | The declaration-only query should be usable without the imports section |
| R1-F10.4 | Occurrences, comparison and diagnostics | The same narrow query | Each is loaded by an explicit capability and a declaration-only read skips it | Clean |
| R1-F10.5 | Maintenance dump | Dump a full cached analysis of the same source | Maintenance intentionally exposes all available sections | Clean. Keep complete dump behavior |

Separate optional metadata at the storage boundary, and make import
validation depend on whether the query needs import evidence. Preserve
cross-section consistency when a wider query does request it. Establish
the read-set contract with L1 counters or section-local damage that a
narrow query can bypass. A count or timing threshold across machines is
unnecessary.

### R1-F14 (high): A failed historical boundary read silently widens the scope

**Authority — spec, Choosing the base and Package scope.** A Git object
read failure stops the run before report output, and nested packages
are excluded. The defect class is converting a failed tree read into an
absent boundary. The Tree Hugger base-path check reads each potential
historical manifest and counts both an absent entry and a Git error as
no boundary. A missing object can therefore turn a nested package's
removals into the parent package's results.
[Historical boundary check](../../lib/src/blast_radius/mod.rs#L264)

In a scratch Git repository, commit a parent Cargo package and a nested
Cargo package with `nested/src/lib.rs`. Remove the nested package from
disk. First run `hug blast-radius --no-dependents --no-cache --json` while
the base is intact. Then remove only the loose Git object for the
historical `nested/Cargo.toml`, leaving its tree entry and the source
blob. Run the same command again.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F14.1 | Base-side package boundary | Healthy manifest object | Exit 0, empty changes | Clean. The nested package is excluded |
| R1-F14.2 | Base-side package boundary | Tree names a manifest whose blob cannot be read | Exit 0, one removed function from the nested package, no error | Fatal Git error without stdout, or exclude by inspecting the manifest's tree entry without opening its blob |
| R1-F14.3 | Other manifest names and historical checkout markers | Inspect the same boundary predicate | Every marker uses the same lookup and drops errors | Apply the same rule to every marker |
| R1-F14.4 | Comparisons and historical dependency inventory | Inspect the neighboring source-blob and base inventory readers | Both propagate Git object-read errors. Historical inventory identifies marker presence in tree entries | Clean. Reuse the tree-entry approach for boundary checks and propagate traversal errors |
| R1-F14.5 | Exit handling across blast-radius formats | Follow the returned request result before creating the writer | No output mode receives an error from the current Boolean boundary check | All output modes stop on an actual Git read failure |

A boundary probe needs only the type and presence of an entry. Read that
from the pinned tree and propagate any read failure required to reach it.
Keep the errored shape distinct from an absent marker. Add a focused L1
test alongside the historical nested-package case.

### R1-F15 (high): Literal require loses calls through local member aliases

**Authority — spec, Dependents and Import resolution.** The ECMAScript
resolver supports literal `require()`, follows aliases even when their
names differ from the declaration, and reports uncertainty with a reason.
The defect class is discarding an import-derived local binding before
checking its origin. In both JavaScript and TypeScript, a call through
`const { read } = require("./api")` is silently missing from the changed
function's dependents. The outgoing report shows the local call without
the exported target.
[ECMAScript package lookup](../../lib/src/package/references/ecma.rs#L552) ·
[Occurrence candidate selection](../../lib/src/package/references/search.rs#L416)

Use `api.js` with `module.exports = { read }`, and edit the body of
`read`. Keep the import and caller fixed except for the local alias
binding. Run `hug blast-radius --no-cache --json` and `hug refs
--no-cache --callees run use.js --json`. Repeat with `use.ts`.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F15.1 | Same-name CommonJS import binding | `const { read } = require("./api")` followed by `read()` | Neither language reports the caller as a dependent. Outgoing retains only the local call | Resolved call to the exported declaration |
| R1-F15.2 | Renamed destructured binding | `const { read: parse } = require("./api")` followed by `parse()` | Same missing proof in both languages | Resolve using the original exported name |
| R1-F15.3 | Direct member binding | `const parse = require("./api").read` followed by `parse()` | Same missing proof in both languages | Resolve through the literal module and statically named member |
| R1-F15.4 | Namespace variable control | `const api = require("./api")` followed by `api.read()` | Both languages report the dependent and outgoing target | Clean |
| R1-F15.5 | Shadowing control | The enclosing function takes a parameter named `require` | No proof in either direction | Clean. A local callable cannot establish a CommonJS import |
| R1-F15.6 | Index candidates and incoming refs | Shared search receives the alias use and its import facts | A local-record binding can exit early, and renamed aliases also need discovery by the original export name. Incoming refs consumes the same proven package sites | Preserve both candidate discovery on warm runs and the binding proof in each report |

Recognize the statically named member forms in the existing literal
require path. Keep the original name with the local alias and check the
actual binding before rejecting it as an unrelated local. Add equivalent
L1 cases for JS and TS, with a warm-index control and a shadowed case.

### R1-F11 (medium): Default comparison accepts a direct origin HEAD ref

**Authority — spec, Choosing the base.** The default form uses the
symbolic ref `refs/remotes/origin/HEAD` and its target. The defect class
is accepting a fallback for a missing required ref shape. A direct ref
can point at an old commit without identifying a default tracking branch,
yet the report treats it as that branch's merge base.
[Sniff default-ref selection](../../../sniff/lib/src/filesystem/git/changed_paths.rs#L306)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F11.1 | `hug blast-radius --base default` | Use `git update-ref refs/remotes/origin/HEAD HEAD` in a scratch checkout | Exit 0 and `selected_ref: refs/remotes/origin/HEAD` | Exit 1 with guidance to supply an explicit ref and no report |
| R1-F11.2 | Declaration-level comparison | Same ref with `functions --changed=default` | Exit 0 | Same error, naming the declaration selector |
| R1-F11.3 | File-only selection | Same ref with `functions --changed-files=default` | Exit 0 | Same error, naming the file selector |
| R1-F11.4 | Missing, dangling and valid symbolic refs | Existing Sniff and CLI base fixtures use the same ref reader | Missing and dangling fail, and the valid symbolic ref chooses the merge base | Clean |
| R1-F11.5 | Explicit local refs | Shared dispatch routes explicit names directly to commit peeling | The explicit path does not call the default-ref reader | Clean. Preserve the explicit-ref escape hatch |

Require the symbolic shape in `default_branch_ref` and reuse existing
explicit-ref guidance. Add a direct-ref variant to the symbolic/missing
fixture. This reverses an explicitly logged choice and follows the
specification without a new design decision.

### R1-F12 (medium): The formatting class selects file-level changes

**Authority — spec, Attribution and the `--class` option.** A file-level
entry has no classes, and the option selects a matching class on a
modified symbol. The defect class is treating file-level formatting as a
symbol classification. Add an ordinary comment before an import, then run
`hug blast-radius --include formatting-changes --class formatting --json`.
The report contains one file-level entry and no symbol.
[File-level selection](../../lib/src/blast_radius/mod.rs#L192)

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F12.1 | Formatting class | Comment-only edit outside declarations, with explicit formatting class | One file-level entry | Empty result |
| R1-F12.2 | Formatting inclusion without a class | Same comment edit, with the include option alone | One file-level entry | Clean |
| R1-F12.3 | Other selectors | Same edit with `--class body` or `--change modified` | Empty result | Clean |
| R1-F12.4 | Modified declaration control | Existing CLI fixture formats a declaration | Formatting class selects it without a dependent search | Clean |

The smallest repair is to remove the file-level exception from
`--class formatting`. Preserve the option that includes formatting-only
file-level entries when no declaration selector applies.

### R1-F13 (medium): Qualified-name filtering discards a PHP alias limitation

**Authority — design, second-pass PHP support and limited forms.**
`class_alias` is a limited form. A use outside the supported forms
produces name-only or uncovered evidence with a concrete reason. The
defect class is treating a written qualifier difference as proof of a
different binding after the resolver has already found uncertainty. The
PHP resolver correctly withholds proof, then the shared name-only filter
silently drops that result when the alias has a different final name.
[PHP lookup](../../lib/src/package/references/php.rs) ·
[Shared qualifier exclusions](../../lib/src/package/references/search.rs#L350)

Commit a static method `App\Util\Helper::twice` and a caller that uses
`class_alias('App\Util\Helper', 'App\Aliased\Alias')` followed by
`Alias::twice(1)`. Change the method body and run
`hug blast-radius --no-cache --json`.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F13.1 | Occurrence resolver and qualifier filter | As written above | No dependent and no coverage reason for the use | Keep limited evidence or a coverage reason |
| R1-F13.2 | Same qualifier spelling | Use `App\Aliased\Helper` and `Helper::twice(1)` | `name_only` with `unsupported_form` | Clean |
| R1-F13.3 | Proven alias and different target controls | Use explicit `use App\Util\Helper as Alias` | Resolved despite the different qualifier. The shared settled lookup also excludes a proven different target before qualifier filtering | Clean |
| R1-F13.4 | Relation and member evidence filters | Follow `Lookup::Limited` to the other shared consumers | Relations use the same qualifier exclusion. Synthetic member sites do not apply that extra filter | Retain the known dynamic-alias limitation in the former, and preserve member behavior in the latter |
| R1-F13.5 | Incoming and outgoing `hug refs` | Follow the proven-only package projection | Limited cross-file sites do not become resolved rows. The outgoing coverage transport is covered by R1-F6 | Keep the proven-only policy |

Keep the smallest useful evidence or coverage record when PHP detects
this unsupported route. General alias inference is unnecessary. Preserve
exclusion for an explicit qualifier proven to identify a different type.

## Verification and input robustness

| User-visible requirement | Evidence and level |
| --- | --- |
| Git bases, staged-but-restored input, unborn and linked worktrees, index failure with no stdout, file-only selection | L1 in Sniff and Tree Hugger's changed-command suite. A direct default ref exposes R1-F11. |
| Changed declarations, matching and attribution | L1 comparison and CLI tests cover nested and local records, members and containers, multiple change classes, parse recovery, and warm/cold parity. Scratch CLI cases expose R1-F2, R1-F3, R1-F12 and R1-F14. |
| Reference evidence and resolution | L1 public report fixtures cover the first and second pass language adapters, scope exclusion, threshold counts, cycles, base-only work, and the caller and callee modes. Scratch CLI cases expose R1-F1, R1-F4, R1-F5, R1-F6, R1-F13 and R1-F15. |
| JSON, JSON Lines, count, empty output, argument conflicts, and partial file failures | L1 shipped-CLI tests in the consolidated `changed` and `symbols` binaries. Scratch CLI cases also exercise the fallback and invalid-config paths. |
| Styled changes, reference groups, wrapping, dangling label, and distance | L2 terminal captures for the new blast-radius view and updated refs and changed views. The shared test is registered for tmux, WezTerm and Kitty. This run proves 12 tmux scenarios, including blast radius and refs. The review claims terminal execution only for tmux. No feature behavior requires OS keyboard injection. |
| Persistent storage, coverage widening, fallback, and maintenance | L1 database and shipped-CLI tests exercise cold, warm, corrupt, held-lock and unknown-layout storage, old-file preservation, path rebinding, collection and concurrent writes. The isolated database mutation and narrow read-path review expose R1-F7, R1-F9 and R1-F10. |

The input matrix applies to manifests, resolver config, Git inputs and
persistent rows. Invalid boundary manifests fail before a broader scope
can be selected. Invalid resolver config should withhold affected proof
and surface its location. An unusable cache row may be replaced by
independently recomputed data.

- **Cargo TOML.** Root and target tables, string and bool fields, array
  containers and elements, duplicate keys and invalid trailing text use
  shared validators with fixture-based L1 coverage. Cargo permits absent
  optional targets and flags. An empty `[package]` bounds earlier
  fixtures, while a workspace-only manifest does not. TOML carries no
  explicit null field. [Cargo and Node loader cases](../../lib/tests/l1/manifest_loaders.rs)
- **Strict Node JSON.** Loader tests distinguish absent, null, wrong
  containers, mixed and wholly invalid arrays, and explicit empty
  collections. They cover duplicate decoded keys, invalid trailing
  content and rejection of JSON extensions. `exports: null` is an
  explicit block and an absent key permits the package's normal
  self-name lookup. [Cargo and Node loader cases](../../lib/tests/l1/manifest_loaders.rs)
- **TS/JS JSONC.** Shared configured-path validator tests cover a valid
  control, omitted and empty maps, wrong types and null, invalid array
  elements, duplicate keys and trailing content, plus allowed comments and
  trailing commas. CLI wiring preserves these distinctions in the incoming
  report and drops the diagnostic in the outgoing report, as recorded in
  R1-F6. [Config public-result cases](../../lib/tests/l1/tsconfig_loader.rs)
- **Go and Swift configuration.** Go's tests cover directive absence,
  empty value, duplicates, a trailing token, malformed lexical or block
  syntax, quoted paths, inline comments and a valid replacement. The
  untested directive and workspace shapes and the Swift label layout
  defect are in R1-F5. A conventional Swift package is a positive control,
  and the fixture already checks an ordinary custom path. [Go parser tests](../../../sniff/lib/src/filesystem/repo/go.rs#L463) · [Swift layout test](../../lib/tests/l1/resolution_swift.rs#L146)
- **Git config, attributes and index.** Sniff's L1 fixtures cover default
  and explicit line-ending controls, the effect of `text=auto` and
  `-text`, malformed configuration, and valid empty, absent and corrupt
  indexes. The separate direct-ref issue is R1-F11. [Git EOL cases](../../../sniff/lib/src/filesystem/git/eol_reader_tests.rs) · [Index cases](../../../sniff/lib/src/filesystem/git/index_reads_tests.rs)
- **SQLite and encoded sections.** The stored frame is positional.
  Tests exercise missing and computed-empty coverage, mistyped SQLite
  columns, length, checksum, wire version and generation, invalid
  links/spans, and trailing or truncated data. Missing projection markers
  stay invalid after successful warm reads, as recorded in R1-F7.
  [Store and decoder cases](../../lib/tests/l1/cache_store.rs)

Independent Linux verification used `just test` and `just lint` in
`tree-hugger/` and `sniff/`, `just check-tier-coverage tree-hugger`,
and focus-safe `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just test-l2`.
Tree Hugger ran 6,311 L1 and 37 L2 test cases. Sniff ran 3,868 L1 cases
with 33 skipped. Both L1 suites had zero cases at or above five seconds,
both lints passed, and tier coverage found no stranded tests. L2 backend
evidence identifies which cases executed against tmux. The recorded
Windows slow tests remain a separate readiness defect. General cross-OS
evidence belongs to CI.

## Implementation decisions (informational)

Two independent reads of the spec and implementation log covered every
`decisions_for_review` entry and related phase notes. The implementation
plan's unattended setting let work continue without an intervening
review. The spec allows conservative language limits, deterministic
matching for otherwise indistinguishable declarations, and content reuse
where extraction inputs agree. Discretionary departures that matter have
a repair already supplied by the spec or design. The choices below remain
part of the review record without asking the author to reaffirm them.
[Recorded decisions](implementation-log.md#L147)

- **Git source and base selection.** Keep a boolean merge-base marker beside
  the selected commit ID. Refuse Windows components shaped like 8.3 aliases,
  including rarely used matching literal names. Preserve configured filter
  behavior in the old file-only selector and disable driver execution for
  symbol comparison. Accept a unique reachable shallow merge base. Resolve
  the requested base before examining index status, so simultaneous
  failures report the base error first. Accepting a direct remote default
  ref is covered by R1-F11.
- **Line endings and comparison.** Detect Git line conversion using a
  pinned copy of attribute precedence behind a shared repository mutex.
  Strictly report unusable or valueless `core.eol` and accept all case
  variants of valid values. The conversion enum is open to future variants.
  Analyze normalized bytes under their own key and translate spans to raw
  offsets. Use a separate comparison capability and revision, omit the
  comparison section from complete-index requests, and reuse an all-kind
  definitions pass where available. A narrow query may run a second pass.
- **Persistent storage.** Reuse public unit enums in the positional encoding
  with wire-value tests. Make the cache fixture helper available to both
  separate integration test crates as an unstable, hidden API. Use the
  narrower request's coverage when replacing a bad analysis, refuse a
  failed union reanalysis, and report database unavailability through one
  verbose diagnostic. Replace old JSON corruption shapes with SQLite and
  encoded-frame cases. Decode locals only for a qualifying scope or
  reference request. Store docs and metrics within declaration rows,
  classify test files after lookup, and leave stale index markers unknown
  until the next analysis rewrite. The consequences of those choices
  are in R1-F3, R1-F7, R1-F9 and R1-F10.
- **Source attribution and output.** Comparison owns the outer language
  wrapper and attached attributes, and collapses excluded nested-member
  punctuation and layout. Go documentation can contribute a hash without
  an individually located range. Fields and variants keep their name
  token separate from their whole declaration span. Declarations sharing
  one statement also share that span and may all be selected when the
  statement changes. An equal-position order uses change kind and then ID.
  Unchanged class parents are dim context rows without their field lists
  or totals. Ordinary scanner recovery is retained. Exact-move capture
  and the formatting selector exception are addressed in R1-F2 and R1-F12.
- **Capture and scope.** Admit live inputs through one normal scanner
  walk. Drop ordinary symlinks, keep explicit aliases and regular-file
  replacements as side errors when their source cannot be used, and emit
  an explicit base-side error for unrepresentable Git names. Treat
  unreadable base ignore files as fatal and ignore inaccessible global
  excludes as the scanner does. A pinned base is optional for the
  file-only observation. Strict Cargo and Node validation distinguishes
  workspace-only files from malformed files. Node exports arrays and
  unknown conditions are limited, and Cargo manifests need a package
  or workspace table for boundary discovery.
- **Package evidence and reports.** Search only related language families
  and handle unreadable mention candidates as coverage. Withhold
  recovered dependent-file evidence as a unit. Use syntax to exclude
  incompatible name-only candidates, and index original import names to
  retain aliases. Treat a proven missing target as excluded or as a
  dangling candidate when base proof succeeds. Resolve current spellings
  from base module placement for removals. Keep ordinary file-local
  evidence and cross-file proven refs distinct, report related files
  under their qualifying paths, and give `refs` a separate verbose
  package count. Its manifest-less scope uses the checkout or scan root.
  Drop a callee's redundant text explanation once a target is present
  while preserving its JSON provenance. Share scope metadata between
  the commands. List classes together, group limits and JSON coverage,
  shorten commit IDs in terminal output, and send file errors to stderr
  outside the JSON envelope. Package-only Rust field capture and outgoing
  coverage are addressed in R1-F4 and R1-F6.
- **First-pass language policies.** Rust accepts a lone conditional
  declaration, treats standard or unknown crate roots as outside the
  package, treats unresolved restricted visibility as visible, omits
  a field visibility check, and handles `build.rs` as a distinct crate
  root. Missing Cargo placement or unusable config limits proof.
  The keyword glob fix lives in the query. ECMAScript uses JS config
  for JS importers, preserves relative proof with unusable alias config,
  gives a limit to tied probes, uses exact or explicit extension
  substitutions for package exports, conservatively treats require
  shadowing as file-wide, and leaves destructured require out (R1-F15). Python
  keeps its new binding facts in package analysis, uses `pyproject.toml`
  as a boundary, leaves stubs out, and limits dynamic imports, search-path
  edits, class mutation and external annotations. The documented choice
  to conflate an unreadable relative target with a missing one is
  addressed in R1-F1.
- **Second-pass language policies.** Share C and C++ resolution and share
  Bash and Zsh resolution to recognize real include and source routes.
  Treat a header prototype or extern backed by a separate definition
  as limited. Assign native evidence owners using the declarator and
  body ranges, and compare the last segment of qualified relations
  and containers. Allow statically bound Java fields and Swift stored
  fields on non-final types. Conservatively limit inherited Java/C#
  lookups, Perl default imports with uncertain alternatives, shell
  definitions or sources outside textual order, Lua fields written
  through an alias, and contextual Scala member lookups. Go forwards
  exported type aliases to the origin and scopes replacement limits to
  affected routes. The unread Go workspace, Swift target configuration,
  and PHP dynamic qualifier result are addressed in R1-F5 and R1-F13.
- **Sequencing and remaining limits.** Stage inventory and collection
  until a command consumes them. Stage declaration-level `--changed`
  until comparison is available. Stage strict manifests, historical
  boundaries and base inventories into the phases that could use them.
  Later phases closed those deferrals. Remove the resolver-unavailable
  reason after all languages gain an adapter. Publish the final support
  tables after the resolvers, with no planned-only revision. Keep
  `--stats` on Sniff because it groups several packages and the new
  inventory describes one. Leave PHP import projection normalization
  in the resolver to avoid a revision. Report the C conditional
  `extern "C"` wrapper and Perl dynamic `require` as grammar limits.
- **Verification choices.** Stage implementation work by independent
  ownership and wire the closely related command pieces serially.
  Fix the tmux marker capture, pin fixture line-ending behavior,
  and gate the platform-specific unused test import during implementation.
  Isolate CLI test databases and record the previous test-owned cleanup.
  No Tree Hugger caller skill source needed publishing. The
  implementation compile-checked Sniff reverse dependencies earlier
  and omitted a repeat for the additive parser API. It recorded the
  narrowed Darkmatter and test-toolkit checks. Patched-tree Windows
  runs did not publish observations. Defer macOS and WSL2 evidence
  after the reported SSH host-key failures, and count real terminal
  evidence only where a backend ran.
