---
$schema: feature-review.yaml
ready: false
findings:
  - "R2-F1 (high): Exact moves bypass line-ending and syntax handling"
  - "R2-F2 (high): An incomplete lookup can still prove a binding through a recovered file"
  - "R2-F3 (high): Incoming refs drop proven same-file method calls"
  - "R2-F4 (high): Malformed Go and Swift manifests still supply resolution proofs"
  - "R2-F5 (high): Type annotations and defaults hide literal require aliases"
  - "R2-F6 (high): Reference search rereads sources already captured for comparison"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-27T14:15:23-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: claude/opus
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-2.md
previous: 2026-11-26-blast-radius/review-1.md
next: 2026-11-26-blast-radius/review-3.md
---

# Blast Radius Review 2

**Production readiness is false.** The six findings below have repairs within
the existing design. No author decision is needed.

## Previous Finding Verification

I checked the repair ledger's child rows against the current source and the
named tests from the Linux runs. I repeated the affected report paths in
scratch repositories and checked the Windows timing rows against the saved
runner output. The required instances below use the IDs from the first review.
[Review 1](review-1.md) · [Repair ledger](log.md#finding-ledger)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R1-F1** Unavailable source can produce a proven dangling dependency | .1–.13 | **verified fixed** | The unreadable-source cases across the language adapters and the recovered JS/TS forwarder case all withhold dangling when current lookup finds nothing. The new-file, valid replacement, and deleted-route controls still distinguish the three outcomes. The occurrences, relations, and field collectors share that decision. [Resolver decision](../../lib/src/package/references/search.rs#L406) · [JS and TS tests](../../lib/tests/l1/resolution_ecma.rs) | R2-F2 is a sibling on the positive lookup path, including historical proof. |
| **R1-F2** File and package selection change the identity of exact moves | .1–.8 | **verified fixed** | The byte-identical LF move stays a move under either path and across JSON, JSONL, count, and listing. Both parent/nested directions and the nested syntax-error control pass. `--changed` omits the move and `--changed-files` keeps whole-file selection. [Blast-radius CLI tests](../../cli/tests/changed/blast_radius.rs) · [Declaration CLI tests](../../cli/tests/changed/declarations.rs) | R2-F1 covers normalization and syntax validation, outside the first review's selector cases. |
| **R1-F3** Historical Rust tests are classified using live manifests | .1–.6 | **verified fixed** | Removed manifests preserve the historical test flag and both filter directions. Added manifests leave the base record ordinary. Kept-manifest and modified-file controls, pinned base inventory, shared-cache, and Go/Python/JS/TS no-manifest-probe cases passed. [Historical test classification cases](../../lib/tests/l1/historical_test_files.rs) | — |
| **R1-F4** Rust field uses are missing from occurrences and same-file refs | .1–.5 | **verified fixed** | Reads, writes, literals, and patterns reach complete occurrences and package evidence with their roles. Same-file field refs and cache round-trip pass. Caller and callee controls still omit non-call fields. [Occurrence tests](../../lib/tests/l1/symbols_occurrences.rs) · [Refs tests](../../cli/tests/symbols/refs.rs) | R2-F3 is a sibling for same-file method calls. |
| **R1-F5** Go and Swift resolution trust unusable package configuration | .1–.9 | **verified fixed** | Valid Go module and replacement controls, incomplete inline/block shape rejection, workspace redirection on both sides, and the module directive matrix passed. Swift target labels with spacing or comments limit proof and local dependency paths stay supported. [Go cases](../../lib/tests/l1/resolution_go.rs) · [Swift cases](../../lib/tests/l1/resolution_swift.rs) | R2-F4 covers malformed document shapes beyond those repair rows. |
| **R1-F6** Outgoing references omit package coverage diagnostics | .1–.5 | **verified fixed** | The alias-map controls and invalid located `/compilerOptions/paths` coverage passed in both languages and report directions. Outgoing JSON and text carry the inaccessible and limited-file diagnostics. Blast JSON and JSONL keep configuration limits and count skips package search. [Refs coverage](../../cli/tests/symbols/refs.rs) · [Blast-radius coverage](../../cli/tests/changed/blast_radius.rs) | — |
| **R1-F7** Warm lookups leave missing cache indexes unrepaired | .1–.6 | **verified fixed** | The five index projections each rebuild after missing, changed, stale, or wrong-count markers. Tests compare the first repaired result with uncached output and verify that the next lookup trusts the repair. Cold, computed-empty, damage, and widening controls passed. [Index repair cases](../../lib/tests/l1/cache_index_repair.rs) · [Store cases](../../lib/tests/l1/cache_store.rs) | — |
| **R1-F8** Windows L1 tests exceed the time budget | .1–.92 | **verified fixed** | The Windows repair logs contain all 85 unchanged test names and the split replacements for .1–.4 and .73–.75. The JavaScript and TypeScript groups peaked at 1.892 s and 1.969 s. Split import cases peaked at 0.948 s. The 85 unchanged names peaked at 4.080 s. The complete recorded Windows runs had zero tests at or above 5 s, and the independent Linux run also had zero. [Repair timing record](log.md#completion-report) | — |
| **R1-F9** Blast-radius verbose output hides database fallback | .1–.5 | **verified fixed** | JSON, JSONL, count, listing and changes-only emit one fallback line in the unusable-database cases. The declaration modes, deletion-only case, refs, and locked/foreign-layout reason paths remain covered. [Blast CLI tests](../../cli/tests/changed/blast_radius.rs) · [Declaration CLI tests](../../cli/tests/changed/declarations.rs) · [Cache store tests](../../lib/tests/l1/cache_store.rs) | — |
| **R1-F10** Narrow cache reads always load bundled metadata and imports | .1–.5 | **verified fixed** | Missing or damaged Docs/Metrics and missing Imports still allow a declaration-only warm hit. The consumers that request them repair or refuse their sections. Item/member and local identities are checked separately. Occurrences, comparison and diagnostics remain capability-gated, and the dump includes available sections. [Cache read-set tests](../../lib/tests/l1/cache_read_set.rs) · [Section selection](../../lib/src/cache/symbol_cache.rs#L753) · [Cache CLI tests](../../cli/tests/symbols/cache_command.rs) | — |
| **R1-F11** Default comparison accepts a direct origin HEAD ref | .1–.5 | **verified fixed** | All three default selectors reject the direct ref with empty stdout and explicit-ref guidance. Missing, dangling, valid symbolic, and explicit local-ref controls passed in the CLI and Sniff. [CLI base tests](../../cli/tests/changed/bases.rs) · [Sniff base tests](../../../sniff/lib/src/filesystem/git/observe_changed_paths_tests.rs) | — |
| **R1-F12** The formatting class selects file-level changes | .1–.4 | **verified fixed** | Comment-only file-level entries appear with formatting enabled alone and disappear under each class/change filter. A formatted declaration still matches `--class formatting`. [Blast-radius library cases](../../lib/tests/l1/blast_radius.rs) · [CLI cases](../../cli/tests/changed/blast_radius.rs) | — |
| **R1-F13** Qualified-name filtering discards a PHP alias limitation | .1–.5 | **verified fixed** | The differently spelled PHP qualifier retains its limit. Same-name limitation, proven import alias, and other-target exclusion controls passed. The changed occurrence and relation guard preserves limits, including the C++ alias base case. Field evidence uses its separate lookup and refs retains its proven-only rule. [PHP cases](../../lib/tests/l1/resolution_php.rs) · [C++ cases](../../lib/tests/l1/resolution_cpp.rs) · [Candidate collection](../../lib/src/package/references/search.rs#L437) | — |
| **R1-F14** A failed historical boundary read silently widens the scope | .1–.5 | **verified fixed** | A healthy marker and a marker with a missing blob both exclude the nested package. A missing tree fails across JSON, JSONL, count, listing and changes-only. All marker probes use tree entries, and base source and inventory readers propagate object-read failures. [Base entry probe](../../lib/src/package/capture.rs#L136) · [CLI coverage](../../cli/tests/changed/blast_radius.rs) · [Sniff committed-tree tests](../../../sniff/lib/tests/l1/committed_tree.rs) | — |
| **R1-F15** Literal require loses calls through local member aliases | .1–.6 | **verified fixed** | Untyped shorthand, renamed/destructured and direct dot/string member bindings resolve, as does the namespace-variable control. A shadowed loader stays limited. Warm candidate discovery and both refs directions passed for the repaired forms. [ECMAScript cases](../../lib/tests/l1/resolution_ecma.rs) · [CLI refs cases](../../cli/tests/symbols/refs.rs) | R2-F5 covers additional forms of the same binding. |

## Unblocked Findings

### R2-F1 (high): Exact moves bypass line-ending and syntax handling

**Authority — spec, Changed symbols, Matching, and Attribution.** “Apply
the same conversion to the on-disk bytes before comparing,” report an exact
move once, and treat “a recovered syntax error on either side” as
unanalyzable. The defect class is a comparison shortcut running before
the common input checks. In a checkout with `*.rs text eol=crlf` or
`core.autocrlf=true`, moving a source without editing it creates a false
removal and addition. Separately, a file with an incomplete declaration
can be moved byte for byte and reported as a successful comparison.
[Tree Hugger move pairing](../../lib/src/change/compare.rs#L299) · [Input preparation](../../lib/src/change/compare.rs#L365) · [Move fast path](../../lib/src/change/compare.rs#L530)

Commit `old.rs` with a short Rust function containing a multiline string,
then rename it to `new.rs` using the same working-tree bytes. For the CRLF
rows, stage the source with the named conversion enabled so Git stores LF.
For the syntax row, replace the function with `pub fn f(` before committing
and move the unchanged file. The shared comparison feeds all the symbol
report consumers.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F1.1 | Added-side move key, comparison, and scope selector | CRLF copy with `text eol=crlf` or `core.autocrlf=true` | Added and removed symbol entries. A one-path filter can select only one | One file-level move under either path |
| R2-F1.2 | Listing, JSON, JSONL and count | Same converted move | Shared bogus symbol entries flow to the renderers. Count prints `2` and JSONL emits two symbol lines | One entry in every projection |
| R2-F1.3 | Declaration-level `functions --changed` | Filter the new path in the same checkout | Lists the function as added | Empty declaration selection |
| R2-F1.4 | Exact-move preparation and both report callers | Move an incomplete declaration with identical bytes. Run blast radius normally, with one path, and with `--no-dependents`. Run `functions --changed` | Blast reports a move and declarations report empty. All exit `0` | Side/path file error and exit `1` |
| R2-F1.5 | Unpaired comparison and byte-exact controls | Existing CRLF same-path case, raw CRLF move with `-text` or conversion disabled, and same-path syntax edit | Same-path EOL comparison and syntax error cases pass. Raw CRLF moves remain a single entry | Clean |
| R2-F1.6 | File-only selector | `functions --changed-files --file new.rs` after the same CRLF move | Lists the renamed file's declarations | Clean. Whole-file selection still follows Git |

Use the existing Git EOL reader for added move candidates before grouping.
Retain the raw bytes for report spans and resolver work. Run the common
syntax reliability check on a paired move before emitting its entry,
reusing analysis when the two sides share extraction inputs. Extend the
existing rename and EOL CLI fixtures to cover their intersection.
[Existing CLI controls](../../cli/tests/changed/declarations.rs#L233)

### R2-F2 (high): An incomplete lookup can still prove a binding through a recovered file

**Authority — spec, Dependents and Import resolution.** A dangling
reference requires a uniquely identified historical binding, and
“whatever a resolver cannot prove degrades to `name_only` with a
coverage reason.” The defect class is treating a surviving answer from a
partial model as unique. The shared lookup gate limits missing answers
from recovered models and still accepts positive answers through a damaged
hop. A recovery tree can omit the competing declaration the developer is
currently editing. A historical positive answer from the same gate can
turn into a proven dangling edge.
[Tree Hugger trust gate](../../lib/src/package/references/search.rs#L78) · [Current and historical binding decisions](../../lib/src/package/references/search.rs#L406)

Start with the JS/TS re-export fixture from Review 1. Keep `api` and the
valid line in `entry` that re-exports `gone`. Append an incomplete
competing `export { gone } from` to `entry`, then edit `api`'s function.
For the historical case, put the damaged forwarder in the base and delete
both it and the API file.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F2.1 | Current occurrence lookup and both incoming refs modes | JS and TS `use` calls `gone` through the recovered re-export | Blast produces a resolved edge and a file error. Incoming refs and callers list a resolved call even while reporting the forwarder as limited | Limited edge with no proven incoming row |
| R2-F2.2 | Python module lookup | Append `from .replacement import (gone,` in the otherwise valid forwarder | Blast exits `1` and gives a resolved call through that forwarder | Limited edge |
| R2-F2.3 | Relation lookup | Change `Shape`'s signature while its TS forwarder has recovered export syntax and `Kid extends Shape` imports through it | Proven relation in blast and a resolved usage in incoming refs | Limited relation |
| R2-F2.4 | Written field receiver lookup | Use Rust `p.x` where `P` arrives through a forwarding file. Append `pub use crate::replacement::{P,` to that file and edit `x`'s type | Blast exits `1`, reports the file as limited, and resolves `p.x` | Withhold proof when damaged forwarding syntax can change the type route |
| R2-F2.5 | Historical uniqueness and dangling classification | Put the broken TS forwarder with the `Shape` route in the base. Delete it and the target file | Base file error and `resolved / dangling: true` through the recovered base | Limited historical route, no dangling proof |
| R2-F2.6 | Outgoing refs lookup | Select `run` with `--callees` in the same JS and TS fixtures | `resolved_target` names the API through the recovered forwarder | Keep the coverage diagnostic and withhold the target |
| R2-F2.7 | Availability and unaffected-route controls | Completely delete the forwarder, make it unreadable, or move the parse error to a separate unrelated JS/TS file | Actual deletion still proves dangling. Unreadable files withhold positive cross-file proof. A valid route remains resolvable alongside separately reported recovery | Preserve these controls where the route is independently established |

Carry damaged-route information into the shared trust decision. The
affected paths include the caller, target and forwarding hops. Retain
the current conservative family fallback when the resolver cannot isolate
the damage. This gate serves all adapters and the occurrence, relation,
field, base and callee decisions. A targeted damaged-route check is
sufficient. Each language need not grow its own error recovery model.
[Package model construction](../../lib/src/package/references/search.rs#L132) · [Outgoing lookup](../../lib/src/package/references/search.rs#L977)

### R2-F3 (high): Incoming refs drop proven same-file method calls

**Authority — spec, Member access and Import resolution.** “The same
layer serves methods and is shared with `hug refs`.” The defect class is
discarding a proof when projecting the same reference into a report.
The CLI displays the proven field sites from the package resolver in the
declaration's own file and drops all its other proven sites there.
A typed receiver can therefore be established in blast radius and have
a resolved target under `--callees`, while `refs --callers` shows no
proven caller.
[Tree Hugger CLI incoming projection](../../cli/src/refs.rs#L626) · [Own-file merge](../../cli/src/refs.rs#L754)

In the typed receiver fixture, keep the type, method and caller together.
For Rust, use `pub struct P;`, `impl P { pub fn norm(&self) -> u32 { 1 } }`
and `pub fn run(p: P) -> u32 { p.norm() }` in `src/lib.rs`. Edit the
method body, then compare blast radius, incoming refs, callers and callees.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F3.1 | Incoming JSON refs and callers | Same-file typed calls in Rust, Go, Python, TS and C++ | Both modes omit the proven row and leave a name-only suggestion | Report the proven call once and remove its name-only duplicate |
| R2-F3.2 | Incoming text and styled output | Same incoming report in the CLI | Shared report construction drops the row before either renderer | Render the same proven row |
| R2-F3.3 | Blast and outgoing refs controls | Same calls and method edit in all five fixtures | Established in blast and identified by `resolved_target` in outgoing JSON | Clean |
| R2-F3.4 | Ordinary own-file and resolved field controls | Lexically bound function call, Rust `p.x` field read, cross-file callers | Lexical rows already appear once. Same-file field proof and cross-file calls pass their repair fixtures. Callers excludes the non-call field | Preserve existing ownership and call filters |
| R2-F3.5 | Other resolver-backed own-file evidence | Shared projection for proved type relations and written qualified paths | The same field-only condition drops any such proven row when file-local scoping has no row. The own-file merge already has a span deduplication rule | Admit proofs by evidence kind and direction, deduplicating a site already listed |

Use the existing own-file merge for resolver-proven calls and usages that
scoping did not already establish. Exercise a typed method through both
incoming modes and retain the call-only and cross-file controls.

### R2-F4 (high): Malformed Go and Swift manifests still supply resolution proofs

**Authority — plan, Input Robustness Matrix and remaining language
resolution.** “Resolver config errors become located coverage limitations
that disable all proof derived from the affected language configuration
on that side.” The defect class is deriving a package route from a
document whose recognized syntax is invalid. Sniff's shared Go reader
checks the number of tokens and tracks a duplicate `module`, but
does not track duplicate `go` or `toolchain` directives. Tree Hugger's
Swift layout detector can accept an unclosed target list as a conventional
manifest.
[Sniff Go document reader](../../../sniff/lib/src/filesystem/repo/go.rs#L359) · [Tree Hugger Go resolver](../../lib/src/package/references/go.rs#L51) · [Swift layout detection](../../lib/src/package/references/swift.rs#L110)

Use the Go fixture with `module example.com/app`, a `lib.Serve` function
and a caller importing `example.com/app/lib`. Edit the function and vary
only one configuration input. For Swift, use a manifest with the
conventional `.target(name: "Geo")` entry and two files under
`Sources/Geo`. Remove the closing `])` from the manifest.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F4.1 | Go module loader and module-route decision | Duplicate `go 1.23`, duplicate `toolchain`, or replace the `go` value with `sometime` or the toolchain with `stable` | `resolved` with no configuration diagnostic | Located limitation for the invalid directive and no module-derived proof |
| R2-F4.2 | Go module entry validators | Add `require example.com/dep banana` inline or as a block entry | `resolved` with no configuration diagnostic. Missing arguments still yield a located error | A malformed version token must withhold proof. Keep the missing-argument behavior |
| R2-F4.3 | Shared Go workspace loader | Repeat the duplicate and invalid singleton variations with `use .` present | `resolved` with no workspace diagnostic | The same located validation on the workspace input |
| R2-F4.4 | Current report directions and historical config read | Repeat the duplicate `go` case in both refs directions, then commit it in the base, repair it on disk and remove the function while leaving its package file | Both refs directions publish proof. Blast reports `resolved / dangling: true` with no base config limit | Shared loader rejection reaches both refs directions and the pinned base |
| R2-F4.5 | Go control and document shapes | Valid no-workspace and `use .` controls. Compare empty/duplicate `module`, incomplete `require`, `replace` and `use`, and the valid `go.work` redirection | Valid routes resolve. Rejected entry shapes carry locations. The valid redirection withholds proof in both commands. Quoted names, comments and block spelling are covered in the passing L1 suite | Clean for these shapes. Null has no meaning in these directives |
| R2-F4.6 | Swift manifest and conventional module lookup | Unclosed target list with no custom label | Blast exits `1` for `Package.swift` syntax and still reports a resolved call with no config limit | Located manifest coverage limit and no layout-derived proof |
| R2-F4.7 | Swift controls | Conventional manifest, spaced custom `path :`, and local `.package(path: …)` dependency | Conventional and local-dependency cases resolve. Custom path limits proof | Clean. The custom-label detector should keep these distinctions |

Add bounded checks for singleton repetition and invalid token shapes in
Sniff, and use the existing Swift syntax parser to reject recovered manifest
syntax before applying conventional layout. The layer needs a located
limitation. Dependency loading, version selection, and executing a Swift
manifest are outside the repair. Keep one public report mutation per
validator and the existing CLI direction checks.

### R2-F5 (high): Type annotations and defaults hide literal require aliases

**Authority — spec, Import resolution and Dependents.** JS and TS resolve
a `require()` with a literal, follow aliases whose written name differs
from the declaration, and give a reason for a binding they cannot prove.
The defect class is losing the exported name before alias candidate
selection. Tree Hugger skips an entire annotated declarator in the
package fact collector. For renamed destructuring with a default, it
records the local spelling as both the local and the exported member.
The caller then disappears entirely, even though the written member in
the package import is still `read`.
[Tree Hugger required-member capture](../../lib/src/package/references/ecma/facts.rs#L410) · [Declarator gate](../../lib/src/package/references/ecma/facts.rs#L531) · [Alias candidate collection](../../lib/src/package/references/search.rs#L437)

Use the CommonJS alias repair fixture with `module.exports = { read }` and
`run() { return parse(); }`. Keep the literal `"./api"` and edit only the
binding syntax in the caller. Change the body of `read` to select it.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F5.1 | TS annotated declarator, incoming and outgoing consumers | `const { read: parse }: { read: () => number } = require("./api")` | Blast finds no dependent in the caller. Incoming refs and outgoing refs supply no proof | Resolve the written literal and member, or retain a located evidence limit if a type form prevents proof |
| R2-F5.2 | JS and TS renamed object default | `const { read: parse = () => 0 } = require("./api")` | Blast omits `parse()` entirely. The same-name default `{ read = () => 0 }` produces a limited site | Keep `parse()` as limited evidence for the exported `read`, as in the shorthand control |
| R2-F5.3 | Plain destructuring, alias, dot/string member, and namespace forms | Existing unchanged bindings and warm renamed alias | Correct proof, including warm use-name discovery for the ordinary alias | Clean. Keep the original member name in both fresh and warm searches |
| R2-F5.4 | Unknown binding guards and proven-only reports | Shadowed loader, reassigned local, same-name fallback | These controls do not produce a proven package target. Refs publishes only proven bindings | Clean. Preserve the guards and report limits through the supported coverage paths |

Collect literal loader facts independently of a declarator's type annotation.
Keep the outer member key for a renamed default and preserve the existing
conservative default decision. Pin the TS annotated case in the public
report and shipped CLI, and the JS/TS renamed default in the existing
warm/uncached fixture.

### R2-F6 (high): Reference search rereads sources already captured for comparison

**Authority — spec, Choosing the base.** “The disk side reads each
eligible source once and reuses those bytes for the comparison and its
reference evidence.” The defect class is tying ownership of captured input
to whether a reportable result survived. Tree Hugger passes the sources
from successful file comparison rows into the package inventory. A file
dropped by pairing/selection, by an empty comparison, or by a comparison
failure loses its first read. Inventory can then analyze a second set of
bytes for the same file.
[Tree Hugger comparison capture](../../lib/src/package/capture.rs#L241) · [Comparison result](../../lib/src/change/compare.rs#L530) · [Blast-radius handoff](../../lib/src/blast_radius/mod.rs#L147) · [Inventory reads](../../lib/src/package/references/inventory.rs#L156)

Commit a TS API and three callers. Edit the API, stage an edit to one
caller and restore its disk bytes, add an ordinary file-level comment to
a second, and make a significant edit to the third. On Linux,
`strace -f -yy -e trace=openat,read` shows the comparison thread and
the later inventory workers opening and reading the same paths. The
counts here exclude Git's own status reads, isolated by thread and the
changes-only control.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R2-F6.1 | Empty comparison handoff | Staged-only caller restored on disk | Comparison and inventory both read it | Reuse the comparison bytes |
| R2-F6.2 | Formatting filter handoff | Comment-only caller with default options | Both stages read it. Enabling formatting keeps the comparison row and the caller is read once | One read with either setting |
| R2-F6.3 | File-selection handoff | Significant caller edit plus `--file api.ts` | The caller is read for potential move pairing, then read again by inventory. Without the filter it is reused | Dependents outside the seed filter use the captured bytes |
| R2-F6.4 | Failed comparison and deleted source | A selected source with recovered syntax or base-side failure, and a deleted source | A failed comparison returns only an error and loses any readable current bytes. A deletion supplies no current bytes and inventory has no file to open | Retain the captured snapshot or read failure for an admitted current file. Deletion is clean |
| R2-F6.5 | Kept result, ordinary inventory and skipped-work controls | Selected significant change, unchanged package file outside comparison, `--no-dependents` and count | Kept file is reused. Unchanged inventory-only paths need their one analysis read. Skipped modes do not enter inventory | Clean. Preserve the skipped-work boundary |
| R2-F6.6 | Scope admission before source capture | Add `nested/package.json` and edit `nested/child.ts` while running the parent report | The comparison reads the nested source, then excludes it. The inventory skips it. The topic page says the nested source is never read | Skip the comparison source read after identifying the nested boundary |

Carry captured current sources and read outcomes to the package inventory
independently of whether they produce a selected change. Keep the
comparison's raw on-disk bytes for references even when it uses Git's
converted bytes for fingerprints. A small read-count seam around the
existing source capture can verify each lifecycle with L1 fixtures.
Apply scope eligibility before the comparison's source reads, preserving
the fatal error for a historical tree failure encountered while checking
that eligibility. [Documented scope rule](../../docs/blast-radius.md#L236)

## Blocked Findings

None.

## Recurrence

- **R2-F1** is a sibling of Review 1's **R1-F2**, which corrected the
  stages for package and file selection around move pairing. The repair
  should also have swept the inputs that determine move identity and the
  validation paths the move fast path skips. The direct selector cases
  remain fixed.
- **R2-F2** is a sibling of Review 1's **R1-F1**, which fixed the original
  missing-current-target cases. The remaining positive-result paths
  include the current binder, historical binder, and outgoing binder.
  They still accept a unique-looking answer through recovered syntax.
- **R2-F3** is a sibling of Review 1's **R1-F4**, which repaired field
  occurrence capture and same-file field projection. The incoming refs
  repair should also have swept calls and other same-file evidence that
  only the package resolver proves.
- **R2-F4** is a sibling of Review 1's **R1-F5**, which fixed the tested
  incomplete entries, workspace redirection and Swift label spellings.
  The loader sweep missed singleton duplication and malformed tokens in
  both Go documents and ordinary syntax recovery in a Swift manifest.
- **R2-F5** is a sibling of Review 1's **R1-F15**, which repaired the
  ordinary literal CommonJS bindings. The declarator and pattern sweep
  missed type annotations and renamed defaults.
- **R2-F6** is a source-capture defect. Review 1's **R1-F2** moved scope
  selection before pairing, and its sweep missed the earlier read stage.
  The expanded capture adds a filtered-caller reread to the preexisting
  rereads for sources that produced no comparison row.

## Verification and input robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Base selection, index failures, checkout ownership, EOLs and changed-file selection | L1 Sniff and CLI fixtures cover the four bases, unborn and missing refs, linked worktrees, native Git paths, and failure before output. Direct L1-size scratch probes expose R2-F1. |
| Declaration matching, attribution and selectors | L1 library and CLI fixtures assert change classes, local/nested attribution, member ranges, parent context, selectors and exact-move controls. R2-F1 exposes missing move-path validation. |
| Reference evidence, scope, depth and package support | L1 public library fixtures across language adapters and shipped CLI checks cover proven and limited evidence, dangling/replacement controls, name limits, depth, scope and caller/callee wiring. Direct scratch probes expose R2-F2–R2-F6. |
| Machine output, count, listing errors and argument conflicts | L1 consolidated CLI targets check JSON/JSONL, empty and partial reports, argument conflicts and count. The reported defects affect shared result construction, before rendering. |
| Styled blast-radius listing and refs | L2 captures assert visible changes, owners, evidence, wrapping, styling, link locations, dangling markers and distance. Shared scenarios are registered for tmux, WezTerm and Kitty. The independent tmux run executed 12 backend scenarios, including both views. Neither view reads OS keyboard events. |
| Cache correctness, repair, maintenance and reuse | L1 public-result tests cover cold/warm and no-cache parity, unavailable-store fallback, projection repair, narrowing/widening, shared identities, overlapping writes and collection. The cache damage matrix exercises native SQLite framing and malformed encoded sections. |

The loaders' default is a located error before unusable config yields
proof. Cache damage uses an independent recomputation when possible.
The following are the field/document boundaries checked for this review.

- **Cargo TOML and strict Node JSON.** The public loader fixtures distinguish
  absent and empty fields, wrong containers, wrong elements, malformed and
  duplicate keys, and trailing content. Node rejects JSON extensions and
  keeps `exports: null` as an explicit block. Cargo uses the documented
  workspace-only, absent target array, and auto-target defaults. TOML has
  no null literal. [Manifest matrix](../../lib/tests/l1/manifest_loaders.rs)
- **TS and JS JSONC.** A shared range-aware loader admits comments and
  trailing commas, refuses duplicate keys and trailing content, and
  validates compiler options, paths, base URL and reference shapes. The
  incoming/outgoing CLI cases preserve the located limits in both
  directions. [JSONC matrix](../../lib/tests/l1/tsconfig_loader.rs) · [CLI refs cases](../../cli/tests/symbols/refs.rs)
- **Go and Swift.** R2-F4 lists the controls, loader and report consumers
  for the malformed-document cases. The inspection covered known Go
  directives, shared entry arity, module presence and quoting, and both
  workspace captures. Swift uses presence/layout detection on a source
  document. The prior whitespace-label cases pass.
- **Git config, attributes and index.** The existing Sniff tests distinguish
  malformed config, valid/empty/absent index, and EOL configuration with
  attributes. The Git failure controls still stop before publishing a
  report. R2-F1 is at the move consumer of those inputs.
  [Git EOL test cases](../../../sniff/lib/src/filesystem/git/eol_reader_tests.rs) · [Index input cases](../../../sniff/lib/src/filesystem/git/index_reads_tests.rs)
- **SQLite and stored sections.** The loader tests cover bogus headers and
  layouts, absent sections and computed-empty coverage, row types,
  version/length/checksum, invalid spans and relationships, and truncated
  or trailing data. The narrower read set and repair tests passed. Optional
  fields and defaults inspected in manifest and cache code follow the
  loader's explicit presence checks. [Cache store cases](../../lib/tests/l1/cache_store.rs) · [Read-set cases](../../lib/tests/l1/cache_read_set.rs)

Independent Linux execution ran 6,515 Tree Hugger and 3,876 Sniff L1 cases
with zero tests at or above five seconds. Nextest listed 33 skipped Sniff
cases. Tier coverage checks found zero stranded tests in either area. The terminal recipe reported 37 passing test
entries, and the backend report verifies actual tmux execution separately
from the unavailable backend checks. The saved Windows runs verify timing for the repair's tested source
snapshot. General cross-OS evidence remains with CI.
