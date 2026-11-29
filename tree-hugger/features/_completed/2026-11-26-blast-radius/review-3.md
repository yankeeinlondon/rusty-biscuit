---
$schema: feature-review.yaml
ready: false
findings:
  - "R3-F1 (high): Swift packages are missing from package scope detection"
  - "R3-F2 (high): Partial source models still supply outgoing and historical reference proofs"
  - "R3-F3 (high): Proven base-clause references lose their kind and owner"
  - "R3-F4 (high): Blast radius puts trait evidence on tokens that do not name the trait"
  - "R3-F5 (high): Files that double as manifests bypass source read reuse"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-27T16:35:34-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-3.md
previous: 2026-11-26-blast-radius/review-2.md
next: 2026-11-26-blast-radius/review-4.md
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: claude/opus
---

# Blast Radius Review 3

**Production readiness is false.** The six prior findings' required
reproductions pass. Five additional defects affect package scope, reference
evidence, and source capture. All have repairs within the existing design.

## Previous Finding Verification

I checked the repair ledger against the source, the assertions of the linked
tests, and a fresh run of both Linux L1 suites. I also repeated the related
CLI paths in scratch repositories. Review 2 had closed all 15 findings from
Review 1. Neither earlier review contains a human ruling. The table includes
the additional child rows entered during the second repair.
[Review 1](review-1.md) · [Review 2](review-2.md) · [Repair ledger](log.md#finding-ledger-1)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R2-F1** Exact moves bypass line-ending and syntax handling | R2-F1.1–R2-F1.7 | **verified fixed** | Both Git conversion settings pair before either path filter. JSON, JSONL, listing, count and changes-only retain one move. The declaration selector stays empty and the file selector still lists declarations. Byte-identical and converted damaged moves report errors on both sides. Same-path CRLF, raw CRLF with conversion disabled, and ordinary syntax-error controls passed. [Move pairing and validation](../../lib/src/change/compare.rs#L287) · [Library cases](../../lib/tests/l1/change_compare.rs) · [CLI cases](../../cli/tests/changed/blast_radius.rs#L763) · [Declaration cases](../../cli/tests/changed/declarations.rs) | — |
| **R2-F2** An incomplete lookup can still prove a binding through a recovered file | R2-F2.1–R2-F2.9 | **verified fixed** | The damaged forwarder tests pass for JS, TS and Python calls, a TS relation, a Rust field, the historical TS route, and both refs directions. The unreadable and deleted forwarder controls still differ, and intact routes away from the damaged files retain proof where isolated. The Scala grammar-gap case and Rust member family fallback pass. [Damaged-route cases](../../lib/tests/l1/resolution_damaged_route.rs) · [Scala cases](../../lib/tests/l1/resolution_scala.rs) · [CLI forwarder case](../../cli/tests/symbols/refs.rs#L622) | R3-F2 covers newly found damage outside forwarding syntax and two consumers that never record it. |
| **R2-F3** Incoming refs drop proven same-file method calls | R2-F3.1–R2-F3.7 | **verified fixed** | The five language rows check JSON, plain/default text and outgoing targets. Blast establishes the same calls. Lexical, field and cross-file controls preserve their filters. The same-file Python relation, qualified paths, constructed targets and updated same-file cases pass. The detached Rust trait case keeps the actual written site in refs. The real tmux refs scenario also ran. [Incoming merger](../../cli/src/refs.rs#L779) · [CLI refs cases](../../cli/tests/symbols/refs.rs) · [Blast cases](../../cli/tests/changed/blast_radius.rs) | R3-F3 loses ownership earlier, during collection of base-clause evidence. R3-F4 is the sibling of the detached-trait case in the shared blast-radius result. |
| **R2-F4** Malformed Go and Swift manifests still supply resolution proofs | R2-F4.1–R2-F4.9 | **verified fixed** | Go module and workspace loaders reject the recorded repeats, malformed versions and require shapes. Both refs directions and the base case use the same validation. Valid versions and the workspace controls pass. The Swift control resolves, the unclosed manifest carries a located limit through the CLI, the revised fixture parses, and parser setup failure explicitly constructs a limit. [Go reader cases](../../../sniff/lib/src/filesystem/repo/go.rs#L974) · [Go report cases](../../lib/tests/l1/resolution_go.rs) · [Swift parser](../../lib/src/package/references/swift.rs#L164) · [Swift report cases](../../lib/tests/l1/resolution_swift.rs) | R3-F1 is a scope-marker defect. The Swift syntax repair works when the manifest is supplied to the resolver. |
| **R2-F5** Type annotations and defaults hide literal require aliases | R2-F5.1–R2-F5.11 | **verified fixed** | The library and CLI cases cover annotated bindings, both directions for proven aliases, renamed and nested defaults, the wrapper forms, dynamic destructuring and callbacks, fallbacks, computed keys, annotated namespaces and the warm index. Ordinary member and namespace lookups still resolve. Shadowed or reassigned locals and defaults retain their limits. [Loader facts](../../lib/src/package/references/ecma/facts.rs) · [Library cases](../../lib/tests/l1/resolution_ecma.rs) · [CLI cases](../../cli/tests/changed/blast_radius.rs) | R3-F3 concerns type clauses, which have a separate candidate rule from ordinary loader uses. |
| **R2-F6** Reference search rereads sources already captured for comparison | R2-F6.1–R2-F6.7 | **verified fixed** | The public counters pass for staged/restored, comment-only, filtered, failed and kept comparison sides, plus ordinary inventory-only files, skipped search and a recognized nested boundary. Compared base blobs are reused. Boundary object errors still propagate and the CLI failure case keeps stdout empty. [Capture tests](../../lib/tests/l1/blast_radius_reads.rs) · [Scope and reads](../../lib/src/package/capture.rs) · [Boundary CLI case](../../cli/tests/changed/blast_radius.rs#L882) | R3-F5 covers the parallel readers for files that serve as both source and manifest. R3-F1 covers an unrecognized Swift boundary. |

## Unblocked Findings

### R3-F1 (high): Swift packages are missing from package scope detection

**Authority — spec, Package scope and Import resolution.** Blast radius uses
“the invocation directory's nearest package,” excludes nested packages,
and provides the second-pass Swift resolver. The defect class is omitting
a supported package marker from decisions that admit source. A normal
Swift package is recognized by the resolver only when its `Package.swift`
happens to be at the already-selected scope root. Tree Hugger's shared
manifest list omits that filename, so package discovery, change capture and
both inventories disagree with the Swift resolver about what a package is.
[Tree Hugger manifest list](../../lib/src/package/tree_package.rs#L190) ·
[Swift resolver's manifest input](../../lib/src/package/references/swift.rs#L41)

Commit a conventional `Package.swift` declaring target `Geo`, with
`Sources/Geo/Api.swift` defining `area()` and
`Sources/Geo/Caller.swift` defining `run() { area() }`. Edit the body of
`area`. For the nested variant, put that package under a directory with
`package.json`. For the inventory test, place a nested example package
under `Sources/Geo/Example` with its own `area()`, then remove the outer
`area()`.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R3-F1.1 | Current scope discovery and blast CLI | Run `hug blast-radius --json area` at the Swift root and from `Sources/Geo` | Root is labeled directory with a resolved call. Source directory is a narrower directory scope, with `module_not_in_tree` | Same Swift package scope and proven caller from both directories |
| R3-F1.2 | Scope of the selected declaration in refs | Run incoming callers and outgoing callees for the root fixture and the fixture under a Node package | Root falls back to directory scope. In the nested fixture the selected Swift declaration is assigned to the Node package and the caller proof disappears | Both directions search the selected declaration's Swift package |
| R3-F1.3 | Changed-source admission, current and pinned base | From the Node package edit a file under the nested Swift root, then repeat with that entire nested package deleted | Parent reports the edit and reports the historical `area` removal | Parent excludes both sides of the inner package, including when only its base marker remains |
| R3-F1.4 | Current and historical dependent inventories | Remove outer `area`. Keep the nested Swift example unchanged, then repeat with its directory removed | Current inventory accepts the nested replacement and hides the dangling use. With the example deleted, the base inventory still includes it and reports ambiguity | Exclude the nested target on both sides so the caller is dangling to the outer declaration |
| R3-F1.5 | Other package markers and file-only selection | Substitute Go, Cargo, Node or Python marker in the nested inventory fixture. Run `functions --changed-files --count` after editing an inner Swift source | All four markers exclude the inner candidate from both inventories and preserve the outer dangling proof. File-only selection counts the edited source's current function | Clean. Preserve these distinctions |

Add `Package.swift` to the shared boundary marker list. Let the Swift
resolver's existing configuration check decide whether the manifest can
supply proof. The base boundary probe should still use the tree entry and
avoid opening the marker blob merely to detect the package. Test both
invocation locations and the nested removal control with the same fixture.
[Current inventory boundary](../../lib/src/package/references/inventory.rs#L102) ·
[Historical boundary probe](../../lib/src/package/capture.rs#L168) ·
[Historical inventory](../../lib/src/package/references/inventory.rs#L236) ·
[Refs scope selection](../../cli/src/refs.rs#L560)

### R3-F2 (high): Partial source models still supply outgoing and historical reference proofs

**Authority — spec, Dependents and Import resolution.** A dangling reference
requires a unique base binding, and “whatever a resolver cannot prove
degrades to `name_only` with a coverage reason.” The defect class is
accepting a unique answer from a partial model when the consumer skipped
the check that records source damage. The Tree Hugger shared gate knows
about damaged forwarding syntax while building a model. Its incoming
search also checks the candidate's complete reference coverage before
settling any results. The outgoing search runs the full query and skips
that coverage check. The base builds only the forwarding model, which
also misses damage to a declaration or a caller's scope outside an import.
[Tree Hugger model and trust gate](../../lib/src/package/references/search.rs#L132) ·
[Incoming candidate pass](../../lib/src/package/references/search.rs#L372) ·
[Outgoing target pass](../../lib/src/package/references/search.rs#L1005)

Start with the clean JS/TS fixture importing `gone` into `run`. Add
`const gone =` inside `run` immediately after `return gone();` and leave
the closing brace in place. This is a plausible edit during local
refactoring. The complete local declaration shadows the import throughout
that block. Recovery from the unfinished declaration can hide the shadow.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R3-F2.1 | Outgoing CLI and public target query | JS and TS with the incomplete local declaration, then complete it as `const gone = () => 0;` | `refs run --callees --json` gives the imported API as `resolved_target` during the incomplete edit and drops the target when the declaration is completed. During recovery it omits a limited-file diagnostic | Withhold the package proof during recovery and report why. Keep the completed-shadow exclusion |
| R3-F2.2 | Incoming occurrence and dependent search, including depth | Same caller, with the API edited so blast selects it, then clean the caller | Both incoming refs modes and blast already withhold the bad caller. Blast reports the changed file error. Their search records damage before settling the level, so this caller also cannot become a depth frontier | Clean. Reuse this coverage decision in outgoing search |
| R3-F2.3 | Same outgoing path for other resolver families | Add an unfinished declaration after an otherwise valid call in the Python, Go and Rust fixtures | Outgoing refs still reports a package target and omits the limited file. Incoming paths share the check from the previous row | Record the caller's recovery consistently before granting a package target |
| R3-F2.4 | Historical lookup shared by occurrences, relations and fields | Append `function writing(` to the JS/TS caller in the base. Delete the API and fix the caller in the working tree | Blast reports a base syntax error on the caller and still publishes a proven dangling edge through its historical module. The three collectors use the same historical trust gate | Allow dangling only when the base model establishes the relevant route. Carry a limitation when the historical parse could not establish it |
| R3-F2.5 | Outgoing target model | Append an unfinished duplicate `export function gone() {` to the JS/TS API, leaving the original complete definition | Incoming declaration selection finds two declarations. Outgoing refs claims a single package target. Blast rejects the changed API before seeding it | A recovered competing declaration cannot supply a unique package target |
| R3-F2.6 | Forwarding, clean-route and unreadable controls | Repeat R2-F2 with the damaged re-export, then leave intact caller, target and forwarding files while putting the damage in an unrelated file | Damaged hop and unreadable routes withhold proof, and the separately reported off-route damage preserves an independently established call. JS/TS, Python, Rust field, TS relation and Scala grammar-gap cases pass | Clean. Preserve file-local evidence and off-route proof when the model can isolate it |

Share the incoming coverage decision with outgoing target lookup. Retain
enough syntax reliability in the existing model to recognize a recovered
caller, target, or relevant base route before the shared gate treats an
answer as unique. A conservative limit for those files suffices. Keep
the existing independent off-route control and avoid running a new full
occurrence pass over the entire base. [Base trust call](../../lib/src/package/references/search.rs#L484) ·
[Public outgoing report](../../lib/src/package/references/mod.rs#L357)

### R3-F3 (high): Proven base-clause references lose their kind and owner

**Authority — spec, Dependents.** The report must keep the “source span
and written reference as evidence, including for a type relation,” follow
aliases with different spellings, and traverse proven edges through the
owning declaration. The defect class is losing the relation before
attributing an otherwise proven binding. In the Tree Hugger shared
collector, ordinary occurrences can match local aliases that the relation
candidate check skips. Scala and Swift also leave relation lookup to the
default unsupported form even when their ordinary resolver proves the
written relation token. In the tested files the resulting usage has no
owner. Depth search stops at that file instead of reaching the users of
the child declaration. [Tree Hugger relation and occurrence collection](../../lib/src/package/references/search.rs#L498) ·
[Default relation lookup](../../lib/src/package/references/resolver.rs#L185)

Use the existing TypeScript relation fixture. Change the import to
`import { Shape as GeoShape } from "./api";` and the base clause to
`class Kid extends GeoShape {}`. Change the API declaration, and add
a third file whose exported `build` constructs `Kid`. For the
`implements` variant, import an interface and implement it instead.
Compare `hug blast-radius --depth 2 --json Shape` and
`hug refs Shape --json`. Only the kind in blast radius and ownership in
both reports are at issue when the ordinary occurrence still resolves.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R3-F3.1 | ECMAScript `extends` candidates and ownership | JS and TS named alias, and a renamed barrel export imported under a second alias | One resolved `usage` at `GeoShape` with null owner. `build` disappears at depth two | One resolved `extends` site owned by `Kid`, with `build` at distance two |
| R3-F3.2 | TypeScript `implements` and historical binding | Named interface alias, then remove the interface while leaving its user | Cold, warm and no-cache give ownerless `usage`. The removed variant is dangling but still lacks the relation and its owner | Same written site and `Kid` owner in both comparisons, with `implements` and the existing dangling decision |
| R3-F3.3 | Qualified ECMAScript base clause | JS/TS namespace import and `extends Geo.Shape`, plus TS `implements Geo.Shape` | Extends yields no edge, and implements reports `unsupported_form` even though the namespace comes from a supported import | Use the proven namespace member when its binding is unique. Otherwise keep clause evidence with its limitation |
| R3-F3.4 | Scala and Swift relation lookup | Scala `class Kid extends Root with GeoShape` with a named alias. Swift `struct Kid: Shape` where a protocol in the same module is declared in another file | Resolved usage at the written token with null owner | Retain the conformance site owned by `Kid` when the occurrence proves the declaration |
| R3-F3.5 | Shared incoming projection and call filter | Run refs and callers for the above fixtures | Refs carries an ownerless usage when there is a row. Callers correctly excludes heritage sites | Refs keeps `Kid` on the usage. Preserve the call-only filter |
| R3-F3.6 | Direct-name and other adapter controls | Original JS/TS name, Python and PHP aliased bases, C# interface and struct alias, Java direct base, C++ qualified base, Rust written supertrait control | These cases have a relation with its owner. Direct JS/TS reaches `build`. C# cases whose first class base remains unclassified are a distinct record contract. The detached Rust trait path is covered in R3-F4 | Clean for classified, written clauses. Preserve the existing unclassified record contract and one row per written site |

Include the same eligible aliases in relation candidate selection as in
ordinary occurrence selection. For a relation with a written occurrence
that the adapter can already bind, reuse that binding with the relation's
kind and owner. Keep the existing kind and qualifier checks where they
disqualify a candidate. Pin the direct and renamed cases at depth two so
a correct-looking first row cannot hide a truncated result.
[ECMAScript relation lookup](../../lib/src/package/references/ecma.rs#L681) ·
[Depth expansion](../../lib/src/package/references/mod.rs#L410)

### R3-F4 (high): Blast radius puts trait evidence on tokens that do not name the trait

**Authority — spec, Dependents.** “Keep the source span and written
reference as evidence” and “count a relation and an occurrence at the
same reference site once.” The defect class is substituting a declaration's
name for the location of a reference written elsewhere. Tree Hugger
records Rust trait metadata on a type and on its implementation members.
When the trait is outside their declaration headers, the shared search
assigns those relations to the type or member name. The CLI's refs
projection now filters these synthetic sites, while the blast-radius
report still publishes them as extra proven edges. [Tree Hugger span fallback](../../lib/src/package/references/search.rs#L775) ·
[Refs guard](../../cli/src/refs.rs#L719)

Commit the trait `Shape` in `src/api.rs`. In `src/child.rs`, import
it, declare `pub struct Kid;`, and write
`impl Shape for Kid { fn area(&self) -> u32 { 1 } }`.
Add documentation to the trait to select it. Repeat with
`use crate::api::Shape as GeoShape;` and `impl GeoShape for Kid`.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R3-F4.1 | Rust relation on the self type | Separate impl, direct and aliased | Proven `implements` at the `Kid` token in the struct declaration | A trait reference must point to the written trait in the impl header |
| R3-F4.2 | Rust relation attached to an impl method | Same fixture, method `area` | Second proven `implements` at the `area` token, plus real usage at the trait token | Keep one piece of evidence for the written trait. Member-level metadata can remain on the declaration record |
| R3-F4.3 | Grouping, depth and machine/plain projections | Same fixture with `pub fn build() -> Kid { Kid }` and `--depth 2` | JSONL and plain use three spans for the one written trait. The synthetic `Kid` row becomes a depth frontier and reaches `build` | Traverse owners from real evidence sites and render the same site set in every projection |
| R3-F4.4 | Refs incoming and call-direction filters | `hug refs Shape --json` and `--callers` on the same fixture | Refs reports only the actual trait token. Callers excludes it | Clean. Share the real-span rule before report projection |
| R3-F4.5 | Real header and detached Swift controls | Rust supertrait relation, written C++ and TS bases, and `struct Kid {}` followed by `extension Kid: Shape {}` in the Swift target file | Written headers retain evidence at their written targets. Swift reports one `implements` site at the actual token in the extension, owned by `Kid` | Clean. Preserve supplied clause spans even when they fall outside the owner's header |

Use the clause's actual span when the analyzer has it. For metadata with
no trustworthy clause location, keep the independently observed written
occurrence and skip a synthetic evidence site. The repair need only
locate detached clauses already modeled by the language adapter to retain
the owner. The record's declaration-level relation metadata and the cache
format can remain usable as before.
[Rust implementation relation lookup](../../lib/src/package/references/rust.rs#L401) ·
[Relation metadata rules](../../docs/type-relations.md#rust-impls)

### R3-F5 (high): Files that double as manifests bypass source read reuse

**Authority — spec, Choosing the base.** “The disk side reads each eligible
source once and reuses those bytes for the comparison and its reference
evidence.” The defect class is parallel readers acquiring separate snapshots
of a file that serves two roles. Tree Hugger's live inventory reuses
comparison bytes for source analysis, then `PackageConfig::read_live`
opens `Package.swift` again as configuration. Package discovery also
reads `setup.py` as a manifest, even though its presence is all the
boundary classifier uses. In either case the other stage can see a
different version of the same file. [Tree Hugger live inventory](../../lib/src/package/references/inventory.rs#L182) ·
[Live configuration reads](../../lib/src/package/references/config.rs#L47) ·
[Boundary classification](../../lib/src/package/manifest.rs#L129)

Commit the conventional Swift manifest with a short source function
`api`. Edit the function and add a comment to `Package.swift`. Compare
`hug blast-radius --no-cache --json` and
`hug blast-radius --no-cache --count` under Linux
`strace -f -yy -e trace=openat,read`. Repeat with the marker unchanged
and with a Python checkout using `setup.py`. The counts below are
Tree Hugger content reads. In the unchanged controls Git's status worker
can account for another read, identified by the thread and the count-only
control.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R3-F5.1 | Current Swift comparison, inventory reuse and resolver config | Edit `Package.swift` alongside the API | Two content reads on the main thread in searched JSON. Count reads it once | Share one snapshot between comparison, inventory and config |
| R3-F5.2 | Current Swift inventory-only input | Leave `Package.swift` unchanged and edit the API | Inventory worker and live-config reader each read the manifest. Count skips both | Read once when search needs it |
| R3-F5.3 | Python boundary discovery and source capture | A `setup.py` package with the marker edited, then with it unchanged | Edited marker has two reads even in count. For the unchanged marker, searched JSON reads it in both discovery and inventory. The boundary classification uses no bytes | A presence-only marker needs no content read for discovery |
| R3-F5.4 | Shared refs inventory | Select an API in those fixtures and run incoming refs and callees | Scope discovery or config capture repeats the read of these two-purpose files. Refs also has a separate declaration selection pass, which retains only the selected source | Reuse within the shared inventory and boundary discovery. The blast-radius single-read requirement concerns its comparison/reference pipeline |
| R3-F5.5 | Historical inventory and ordinary current caller controls | Swift manifest in a base inventory, and the TypeScript read-counter fixtures from Review 2 | The base loop uses one blob for source and config. The TS fixtures pass for unchanged, changed, filtered, failed and skipped reads without a second source read | Clean. Use the same single-snapshot rule for the live two-purpose path |

Use the already-captured source outcome for live configuration when the
inventory admits that path. Preserve the raw bytes or read failure so a
non-UTF-8 manifest still reaches the existing configuration diagnostic.
Keep a single configuration read when source selection excludes the
file. Detect presence-only markers by metadata. Extend the public
counters to cover the reader that supplies the shared bytes so a test
would catch a reintroduced configuration read. [Historical config/source handoff](../../lib/src/package/references/inventory.rs#L285) ·
[Existing read-count cases](../../lib/tests/l1/blast_radius_reads.rs)

## Blocked Findings

None.

## Recurrence

- **R3-F1** is a sibling of Review 1's **R1-F14**, which fixed a historical
  boundary probe that silently widened scope, and **R1-F2**, which checked
  scope admission around move pairing. The marker inventory in live
  discovery, live and base capture, and base inventory also needed the
  Swift adapter's package marker. The previous failure-on-unreadable-tree
  case still passes.
- **R3-F2** is a sibling of Review 2's **R2-F2** and Review 1's **R1-F1**.
  The earlier fixes handled absence and damaged forwarding hops. Their
  sweep missed ordinary scope and declaration recovery before outgoing
  and historical lookup. The repaired forwarder and unavailable-source
  cases still pass.
- **R3-F3** is a sibling of Review 2's **R2-F5** and Review 1's
  **R1-F13** in candidate selection. The earlier alias and qualifier
  sweeps checked ordinary use resolution, loader facts and limited
  qualifiers. They missed the base-clause candidate check and the
  ownership and depth decisions that consume it. Review 2's **R2-F3**
  repaired the later refs projection, which still receives the wrong
  owner here.
- **R3-F4** is a sibling of Review 2's **R2-F3**, child **R2-F3.6**.
  That repair filtered the invented spans in refs. The shared evidence
  collector, blast grouping and traversal still consume them.
- **R3-F5** is a sibling of Review 2's **R2-F6**. The handoff now owns all
  ordinary comparison outcomes. Its sweep missed the additional live
  readers for configuration and package boundary detection. The base
  inventory already shares the blob when it has both roles.

## Verification and Input Robustness

| User-visible requirement | Verification level and result |
| --- | --- |
| Base selection, Git failures, ownership and line endings | L1 Sniff and shipped CLI fixtures cover the four bases, unborn and missing refs, linked worktrees, invalid index and fatal object reads, native paths and EOL conversion. Exact moves and file-only selection pass their controls. The Swift scope probes expose R3-F1. |
| Matching, change attribution, selectors and report formats | L1 public and CLI cases cover retained and added declarations, same-name twins, member edits, docs and formatting, removed declarations, local selectors, context rows, argument conflicts, count and error outputs. The converted and malformed move cases pass. |
| Reference proof, ownership, dangling uses and depth | L1 public resolver fixtures exercise the supported language adapters, forwarding and shadowing, written receivers, the removal and replacement cases, scope and depth. CLI probes reproduce R3-F1–R3-F4 through the normal commands. The failures are in the reports' shared data. |
| Store correctness and read reuse | L1 cases cover cold/warm and disabled-cache parity, broken storage fallback, linked identity rebinding, section selection, damaged projection repair, concurrent writes and collection. The independent read trace exposes R3-F5 outside the existing TypeScript counter fixture. |
| Styled output | L2 `just test-l2` ran the blast-radius and refs captures in tmux. The shared assertions check displayed owners and evidence, distances, dangling labels, wrapping and styled links. Kitty and WezTerm are declared in the same suite and use its backend gates. The views take no interactive keyboard input, so L3 is unnecessary. [L2 scenarios](../../cli/tests/level2_declarations.rs#L1014) |

The Linux L1 commands passed **6,606 Tree Hugger tests and 3,879 Sniff
tests**, with 33 Sniff cases skipped by the tier filter and zero tests at
or above five seconds. Both tier coverage checks found zero stranded
tests. The L2 recipe reported 37 passing entries, which include
unavailable-backend checks. The tmux blast-radius and refs captures
executed. Cross-OS execution remains part of CI.

The default for malformed resolver input is a located failure or
configuration limit, with proof based on that input withheld. Storage
damage uses independent recomputation when possible. The following checks
cover the loader boundaries and the exceptions relevant to this review.

- **Cargo TOML and Node JSON.** L1 public loader cases cover absent and
  empty fields, wrong containers and elements, invalid and trailing
  content, and duplicate keys. Strict JSON forbids comments and trailing
  commas, and Node `exports: null` blocks the export explicitly. Cargo
  applies the workspace-only and auto-target defaults. Neither loader
  silently filters an invalid collection member.
  [Manifest cases](../../lib/tests/l1/manifest_loaders.rs)
- **TS and JS JSONC.** One ranged loader covers both. Comments and trailing
  commas are accepted. Duplicate keys, trailing documents and invalid
  field shapes are rejected. Missing options and empty options give no
  overrides. The located invalid alias-map cases pass through both refs
  directions and blast JSON/JSONL.
  [JSONC cases](../../lib/tests/l1/tsconfig_loader.rs) ·
  [CLI refs cases](../../cli/tests/symbols/refs.rs#L3696)
- **Go module and workspace files.** The shared reader distinguishes
  missing and duplicate singletons, wrong token counts, invalid version
  tokens, invalid blocks and valid quoted paths and comments. The
  module directive is required in a present module file. The valid
  workspace redirection remains a resolution limitation. The Go
  mutations introduced for R2-F4 passed at the public loader and report
  boundaries. [Go loader cases](../../../sniff/lib/src/filesystem/repo/go.rs#L771) ·
  [Go resolver cases](../../lib/tests/l1/resolution_go.rs)
- **Swift package manifest.** The syntax gate distinguishes conventional
  layouts, custom labels with whitespace or comments, local dependency
  paths, invalid UTF-8 and recovered syntax. An unclosed target list
  carries the expected config limit when captured. Both current and
  historical scope must first identify the package that owns this input
  (R3-F1). The resolver models conventional paths without executing the
  manifest. [Swift cases](../../lib/tests/l1/resolution_swift.rs#L146)
- **Git and SQLite.** Existing L1 controls distinguish absent, empty
  and damaged inputs, invalid attributes and EOL settings, malformed
  index, database layouts, missing or corrupt sections, conflicting
  links and projections, invalid spans and trailing encoded content.
  I checked the load-bearing reader paths for defaulting a failed parse
  to empty, collapsing absent and null in the config, and dropping
  malformed members. [Git EOL cases](../../../sniff/lib/src/filesystem/git/eol_reader_tests.rs) ·
  [Git index cases](../../../sniff/lib/src/filesystem/git/index_reads_tests.rs) ·
  [Cache store cases](../../lib/tests/l1/cache_store.rs)

The repair record now describes the outgoing and historical recovery
coverage that was actually measured and the extra reads for two-purpose
manifest files. [Dated record correction](log.md#2026-11-27-review-3-corrections)
