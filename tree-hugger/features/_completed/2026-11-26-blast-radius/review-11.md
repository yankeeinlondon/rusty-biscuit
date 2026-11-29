---
$schema: feature-review.yaml
ready: false
findings:
  - "R11-F1 (high): Rust dependency reports use crate roots that Cargo does not select"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T16:03:06-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-11.md
previous: 2026-11-26-blast-radius/review-10.md
next: 2026-11-26-blast-radius/review-12.md
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 11

**Production readiness is false.** All 34 required checks from Review 10
are verified. One new high finding shows that Cargo target selection can
give `hug` false dependencies and hide real ones. The repair stays within
the existing resolver contract and needs no author decision.

## Previous Finding Verification

The child rows come from the Review 10 repair's finding ledger. I checked
the asserted source sites and outcomes, reran the affected package suites,
and replayed representative cases with the local compiler and shipped CLI.
The earlier verification tables close their carried findings. There are no
earlier human rulings. [Review 10](review-10.md) · [Repair ledger](log.md#implementation-of-review-findings-10)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R10-F1** Rust impl lookup treats omitted generic defaults as unconstrained | All 10 child rows | **verified fixed** | The compiler-checked type and const fixture and the public-result tests distinguish matching defaulted forms, distinct instantiations, and unsupported expressions. | — |
| R10-F1.1 | Impl placement, dot and qualified lookup, explicit and trailing defaults | verified fixed | The const fixture asserts exact tiers for defaulted and explicit calls. The compiled trailing-argument fixture proves the matching forms and limits the different type, const, and same-named caller type. [Const fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3934) · [Declaration-scope fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L4003) | — |
| R10-F1.2 | Typed locals, wrappers, chained fields, and literals | verified fixed | Matching wrapper and field callers resolve. Nondefault typed locals, boxes, fields, and explicit literals each contribute one limited site. [Receiver fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L3934) | — |
| R10-F1.3 | Ordinary and macro `Self`, file-local occurrence and package proof | verified fixed | Both wrong `Self` sites stay limited. The complete index withholds the wrong record ID and the macro evidence keeps its written path and usage kind. [CLI index and refs](../../cli/tests/symbols/refs.rs#L5242) · [Package assertions](../../lib/tests/l1/resolution_rust_self_types.rs#L3934) | — |
| R10-F1.4 | Constructor applicability, written or `Self` returns, downstream field reads | verified fixed | The incompatible initializer and its field are limited. The matching initializer, explicitly typed field, and both supported return forms keep proof. The false relay is absent. [Constructor fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L4048) | — |
| R10-F1.5 | Package trait default and standard trait competitors | verified fixed | The package `Codec` and standard `AsRef` alternatives apply to a different instantiation. The exact dot and qualified calls prove the inherent methods. [Trait fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L4096) | — |
| R10-F1.6 | Pinned removal, custom dereference, and depth | verified fixed | The removed default specialization dangles for matching written types. A surviving dereference limits both default spellings. The incompatible receiver has true method and field misses and reaches its distance-two relay. [Default removal](../../lib/tests/l1/resolution_rust_self_types.rs#L3934) · [Deref fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L4122) | — |
| R10-F1.7 | Incoming refs, callers, callees, no cache, cold cache, warm cache, and stored revision | verified fixed | The CLI checks exact owners and target IDs. All cache policies produce the independently expected rows and the warm occurrence read hits. Revision 66 is refused and both export goldens pass. [Refs directions](../../cli/tests/symbols/refs.rs#L5242) · [Revision 66 rejection](../../cli/tests/symbols/cache_upgrade.rs#L2669) | — |
| R10-F1.8 | Direct written field and authored trait relation controls | verified fixed | An explicitly typed nondefault receiver proves the nominal field. Two written impl clauses for one trait still give one `implements` site per clause. [Field fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L4048) · [Relation fixture](../../lib/tests/l1/resolution_relations.rs#L358) | — |
| R10-F1.9 | Bare expression inference and unmodeled defaults | verified fixed | An inferred literal and an unmodeled default expression stay limited. An explicit partial type argument list applies the trailing default and resolves in the compiler-checked control. [Unknown default](../../lib/tests/l1/resolution_rust_self_types.rs#L4188) · [Explicit partial list](../../lib/tests/l1/resolution_rust_self_types.rs#L4003) | — |
| R10-F1.10 | Each snapshot provides its own generic default | verified fixed | Changing the default to 32 and removing the method leaves the omitted caller limited by its surviving binding and the explicit `16` caller dangling. [Pinned default edit](../../lib/tests/l1/resolution_rust_self_types.rs#L4162) | — |
| **R10-F2** Rust macro argument bindings can prove dependencies on unrelated declarations | All 10 child rows | **verified fixed** | Both sides of the independent macro removal compile. The guarded and renamed guardless patterns stay limited, with no false relay. The saved occurrence and report checks pass. | — |
| R10-F2.1 | Contextual and ordinary pattern bindings, lets, closure parameters | verified fixed | Exact spans distinguish these binding tokens and their uses from eligible ordinary names. They carry limits without proven IDs. [Macro scope cases](../../lib/tests/l1/resolution_rust.rs#L739) · [Occurrence cases](../../lib/tests/l1/symbols_occurrences.rs#L8777) | — |
| R10-F2.2 | Local module and import qualifier shadows, explicit crate path | verified fixed | The nested module and renamed import limit `api::build`. The explicit crate path and the unshadowed qualifier retain proof. [Qualified heads](../../lib/tests/l1/resolution_rust.rs#L829) | — |
| R10-F2.3 | Complete and selective occurrence evidence | verified fixed | The file-local assertions check the exact binder and use tokens and require missing ID and import span on both views. The simple bare calls retain the appropriate local ID or import span. [Occurrence fixture](../../lib/tests/l1/symbols_occurrences.rs#L8777) | — |
| R10-F2.4 | Incoming refs, call filters, lexical and anchored controls | verified fixed | Incoming preserves real macro usages, callers and callees filter them as usages, and the mixed owner retains just its anchored proof. Ordinary match and nested macro controls preserve their previous bindings. [Refs fixture](../../cli/tests/symbols/refs.rs#L5315) · [Controls](../../lib/tests/l1/resolution_rust.rs#L739) | — |
| R10-F2.5 | Historical lookup, traversal, cache, and explicit dangling path | verified fixed | The compiled removal gives no dangling row or relay for macro-local sites. Exact test rows agree without caching and on cold and warm reads, including the true dangling explicit route. [Removal and cache cases](../../lib/tests/l1/resolution_rust.rs#L739) · [Pinned macro locals](../../lib/tests/l1/resolution_rust.rs#L908) | — |
| R10-F2.6 | Guardless patterns and authored macro renames preserve the scrutinee | verified fixed | Exact fixtures cover the default and direct and braced rename forms. The renamed macro compiles on both sides of removal and its pattern produces one limited site. [Alias and scrutinee assertions](../../lib/tests/l1/resolution_rust.rs#L739) | — |
| R10-F2.7 | Extern-crate alias and inner `self`, `super`, `Self`, and `self.` paths | verified fixed | Each is checked in the nested context that can change its target. The anchored package control retains its site. [Qualifier fixtures](../../lib/tests/l1/resolution_rust.rs#L829) | — |
| R10-F2.8 | Nested macro declaration and unexpanded template | verified fixed | The nested declaration and use withhold the outer macro ID. The scoped outer invocation retains it. The anchored token inside an unused nested template stays limited. [Occurrence fixture](../../lib/tests/l1/symbols_occurrences.rs#L8813) · [Package fixture](../../lib/tests/l1/resolution_rust.rs#L829) | — |
| R10-F2.9 | Independent namespaces, legacy spellings, and unaffected anchored and bare uses | verified fixed | A value-only binding leaves the type qualifier and macro name available. Legacy projection retains the qualifier and the expected written spellings. [Package controls](../../lib/tests/l1/resolution_rust.rs#L829) · [Namespace control](../../lib/tests/l1/symbols_occurrences.rs#L8813) · [Legacy projection](../../lib/tests/l1/symbols_occurrences.rs#L8770) | — |
| R10-F2.10 | Old cached occurrence proof and export provenance | verified fixed | The revision-67 payload is refused. The corrected occurrence analysis is reused on the next read. The JSON and JSON Lines goldens carry the current revision. [Revision 67 rejection](../../cli/tests/symbols/cache_upgrade.rs#L2705) · [JSON golden](../../cli/tests/fixtures/golden/symbols.json) · [JSON Lines golden](../../cli/tests/fixtures/golden/symbols.jsonl) | — |
| **R10-F3** Rust reference lookup applies newer edition rules to older crates | All 14 child rows | **verified fixed** | Recorded targets preserve edition-specific imports, preludes, and method fallback through both snapshots. Independent compiler and CLI checks agree on all four `TryInto` outcomes. | R11-F1 covers newly tested Cargo root selection cases. |
| R10-F3.1 | Implicit `TryInto` in four editions, three spellings, and depth | verified fixed | Both older editions fail with rustc E0599 after removal and give three dangling sites plus the relay. The newer editions compile and give three limited sites without traversal. [Edition tests](../../lib/tests/l1/resolution_rust_self_types.rs#L4281) | — |
| R10-F3.2 | Live Rust 2018 dot and qualified proof, refs and relay | verified fixed | The exact incoming, callers and outgoing target assertions retain the 2018 method. The depth test follows the dot caller on a true miss. [Refs fixture](../../cli/tests/symbols/refs.rs#L5369) · [Conversion fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L4230) | — |
| R10-F3.3 | `IntoFuture` and the five edition-bound prelude traits | verified fixed | Exact method sites distinguish 2021 from 2024. The ordinary trait-bound fixture distinguishes both boundaries in all four editions. [Future fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L4290) · [Trait and value fixture](../../lib/tests/l1/resolution_rust.rs#L1117) | — |
| R10-F3.4 | Authored prelude, `size_of`, and direct field controls | verified fixed | Explicit 2018, 2021, and 2024 preludes give the written edition's result. Ordinary `size_of` survives in each edition. Direct field proof remains independent. [Explicit prelude checks](../../lib/tests/l1/resolution_rust_self_types.rs#L4393) · [Value control](../../lib/tests/l1/resolution_rust.rs#L1117) · [Field control](../../lib/tests/l1/resolution_rust_self_types.rs#L4048) | — |
| R10-F3.5 | 2015 crate-root imports, leading and macro paths, pinned depth, modern and relative controls | verified fixed | Exact evidence includes the 2015 import, rooted path, macro usage and relay. The inline local route and 2018 lexical import keep their expected targets. [Root fixture](../../lib/tests/l1/resolution_rust.rs#L930) · [CLI refs](../../cli/tests/symbols/refs.rs#L5401) | — |
| R10-F3.6 | Manifest-only edition changes, refs, cache, and historical availability | verified fixed | Both edition swaps preserve caller bytes and select their respective conversion outcomes with cache disabled, cold, and warm. Missing pinned inheritance stays limited. Legacy refs retains the expected path. [Change matrix](../../lib/tests/l1/resolution_rust_self_types.rs#L4281) · [Pinned limit](../../lib/tests/l1/resolution_rust_self_types.rs#L4422) · [Refs](../../cli/tests/symbols/refs.rs#L5401) | — |
| R10-F3.7 | Named block imports, module and block globs, forwarding | verified fixed | Live and historical rows assert the 2015 root for all four forms and leave the 2018 local controls distinct. [Import fixture](../../lib/tests/l1/resolution_rust.rs#L930) | — |
| R10-F3.8 | Cargo edition and workspace manifest input shapes | verified fixed | The public loader distinguishes omitted, explicit and inherited values and supplies positions for malformed fields and documents. The CLI rejects a malformed edition with a location and empty stdout. See the robustness section for the matrix. [Manifest tests](../../lib/tests/l1/manifest_loaders.rs#L111) · [CLI wiring](../../cli/tests/changed/blast_radius.rs#L1568) | — |
| R10-F3.9 | Legacy root glob, braced alias, restricted visibility | verified fixed | Both permitted routes produce exact reference sites and the unauthorized sibling is excluded. [Visibility fixture](../../lib/tests/l1/resolution_rust.rs#L995) | — |
| R10-F3.10 | Explicit edition overrides, legacy auto-discovery and opt-in for distinct target names, extern aliases, shared roots | verified fixed | The fixture with `legacy`, `modern`, and `auto` verifies the edition overrides, alias, and both default and explicit discovery. Different-edition mounts of the same source remain ambiguous. Independent Cargo metadata confirms the discovery rule for distinct names. [Target fixture](../../lib/tests/l1/resolution_rust.rs#L1027) · [Shared root](../../lib/tests/l1/resolution_rust.rs#L1084) | R11-F1 covers the same name at a different path, unavailable explicit roots, and build scripts. |
| R10-F3.11 | Leading operator-root macro path in both projections and storage | verified fixed | The CLI and occurrence checks keep the leading `::` and the written path. Revision 68 is rejected before a successful warm hit. Both current export goldens passed. [Path and operator cases](../../lib/tests/l1/resolution_rust.rs#L930) · [Revision 68 rejection](../../cli/tests/symbols/cache_upgrade.rs#L2744) | — |
| R10-F3.12 | Borrowed and wrapped conversion fallback plus absolute authored preludes | verified fixed | The borrowed and boxed snapshots have exact live and pinned site assertions. Absolute authored 2018, 2021, and 2024 preludes work with implicit prelude lookup disabled. [Borrowed conversion](../../lib/tests/l1/resolution_rust_self_types.rs#L4364) · [Authored prelude](../../lib/tests/l1/resolution_rust_self_types.rs#L4393) | — |
| R10-F3.13 | Future blanket fallback and qualified inherent precedence | verified fixed | The newer edition retains a limited blanket replacement while the earlier edition produces a real miss. The qualified inherent call retains its original target in the live control. [Future fixture](../../lib/tests/l1/resolution_rust_self_types.rs#L4490) | — |
| R10-F3.14 | Explicit and nearest inherited provider, current and pinned missing values, nested boundary | verified fixed | Public fixtures assert provider choice, the missing-pinned location and the separate-checkout limit. [Provider captures](../../lib/tests/l1/resolution_rust_self_types.rs#L4328) · [Pinned absence](../../lib/tests/l1/resolution_rust_self_types.rs#L4422) · [Nested checkout](../../lib/tests/l1/resolution_rust_self_types.rs#L4463) | — |

## Unblocked Findings

### R11-F1 (high) — Rust dependency reports use crate roots that Cargo does not select

**Authority — spec, Import resolution and Dependents, and plan, rule 24.**
The spec requires the Rust resolver to identify distinct crate roots,
limit ambiguous target selection, and use the pinned package configuration
before giving a dangling result. The plan says to respect explicit target
paths and Cargo auto-discovery flags. The defect class is treating a
conventional filename as a selected crate root when the manifest overrides
it or cannot select a unique root. This can add nonexistent callers to a
report, follow their callers at the next depth, or make a real caller look
ambiguous. [Spec](spec.md#import-resolution) · [Dependents](spec.md#dependents) · [Plan](plan.md#necessary-rules)

In the Tree Hugger library, [`roots`](../../lib/src/package/references/rust/crates.rs#L106)
builds the list of crate entry files. Automatic discovery suppresses only
paths already added by explicit targets. Cargo also suppresses an automatic
target whose **name and kind** match an explicit target. This matters after
moving a target to another directory or keeping its old file as a module.
The same function always adds the conventional build script. The library's
[`load_cargo_manifest`](../../lib/src/package/manifest.rs#L277), which reads the
inputs to that decision, does not read the package's build-script setting.
[Cargo target discovery](https://doc.rust-lang.org/cargo/reference/cargo-targets.html#target-auto-discovery) ·
[Cargo build setting](https://doc.rust-lang.org/cargo/reference/manifest.html#the-build-field)

For the binary reproduction, put a public `pick() -> u8` in `src/lib.rs` of
a Rust 2021 package named `demo`. Write `src/bin/probe.rs` with
`pub fn conventional() -> u8 { demo::pick() }`, a relay that calls
`conventional()`, and an ordinary `main`. Give `tools/app.rs` the same
structure with functions named `explicit` and `alternate_relay`. Use this
table in the manifest.

```toml
[[bin]]
name = "probe"
path = "tools/app.rs"
edition = "2018"
```

`cargo metadata --offline --no-deps --format-version 1` selects only
`tools/app.rs` as a binary and `cargo check --all-targets --offline` succeeds.
Pin the fixture, edit `pick`'s body, and run
`hug blast-radius --json --no-cache --depth 2 pick`. Both callers appear
as resolved at distance one and both relays at distance two. The two caller
files have different contents and can be identified by their owners in the
report. Repeat the edit with the table name, conventional path, or flag
changed as shown below.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R11-F1.1 | Binary discovery | Explicit `probe` at `tools/app.rs`, with `src/bin/probe.rs` or `src/bin/probe/main.rs`. Also declare the package-name binary at the custom path while keeping `src/main.rs`. | Cargo selects the custom root in every case. `hug` proves calls from both roots. | Prove the custom caller. Leave an unmounted conventional file limited. |
| R11-F1.2 | Example discovery | Change the binary table to `[[example]]` and keep `examples/probe.rs` or `examples/probe/main.rs`. | Cargo omits the conventional example. Both calls are resolved. | Use the explicit example root. |
| R11-F1.3 | Integration-test discovery | Use `[[test]]` and keep `tests/probe.rs` or `tests/probe/main.rs`. | Cargo omits the conventional test. Both calls are resolved. | Use the explicit test root. |
| R11-F1.4 | Benchmark discovery | Use `[[bench]]` and keep `benches/probe.rs` or `benches/probe/main.rs`. | Cargo omits the conventional benchmark. Both calls are resolved. | Use the explicit benchmark root. |
| R11-F1.5 | Edition defaults and explicit discovery flags | Repeat the four target kinds under 2015, with `extern crate demo;`. Try the omitted `auto*` flag and explicit true. In 2021 also set explicit false. | The 2015 omitted flag and 2021 false correctly leave only the explicit proof. Explicit true in 2015 admits the same-name conventional root that Cargo still omits. | The flag enables discovery of other targets. A same-kind name collision remains suppressed. |
| R11-F1.6 | Distinct name, distinct kind, and same-path controls | Rename the explicit target to `other`, or give the binary and explicit example the same name. In a separate edit give a differently named target the conventional file's path and an explicit edition. Repeat the same-path case for all four kinds. | Both roots prove when they really coexist. The same-path cases give one root at the explicit path. Previous mixed-edition library and binary mounts still limit conflicting answers. | Preserve these results. Suppression stays within a target kind. |
| R11-F1.7 | Library root control | Move `[lib].path` to `tools/app.rs`, leave `src/lib.rs`, and call the real library via its crate name. Also run with `autolib = false` and no explicit library. | The explicit library receives the proof. The disabled conventional library receives no proof. | Preserve these results. |
| R11-F1.8 | Explicit target missing from the capture | Move the explicit binary to `tools/fixtures/app.rs`, which the scanner omits, and keep `src/bin/probe.rs`. | Cargo still selects the explicit path. `hug` gives the conventional caller a resolved row. | Apply the manifest's name claim before admitting discovered paths, even if the explicit source is excluded. |
| R11-F1.9 | Competing conventional roots and path inference | Keep both flat and directory entry files for `probe` in each of the four kinds. Try automatic discovery and an explicit `name` without a `path`. For the package-name binary also compare `src/main.rs` with `src/bin/demo.rs`. | Cargo rejects the duplicate automatic names and the ambiguous binary paths. With explicit example, test, or benchmark names and ambiguous paths, Cargo metadata omits those targets. `hug` mounts both files and proves both calls in each case. | Withhold proof when Cargo cannot select the root. A located configuration or ambiguous route limit is sufficient. |
| R11-F1.10 | Conventional file reused as a module | Mount `src/bin/probe.rs` with `#[path]` from the custom binary. Put `crate::pick()` in that module and declare `pick` in the custom root. | Cargo compiles successfully. The extra guessed root gives a false `ambiguous_module_route` for the module's call. | Keep the file in the inventory and resolve it through its one authored module route. |
| R11-F1.11 | Build-script root and module placement | Start with a conventional `build.rs` loading a local helper. Try omitted, true, false, and `build = "tools/build.rs"`, keeping the old files and giving the custom script its own helper. Edit or remove the helper functions. | Omitted and true agree with Cargo. False still gives the old helper proven and dangling evidence. The custom path gives old-root proof and leaves the actual custom-root caller limited. | Honor the disabled or explicit script before mounting a root. Preserve current and pinned helper proof through the selected script. |
| R11-F1.12 | Manifest validator and selected build root | Use the same build-script fixture with `build = 1`, `build = {}`, `build = ""`, or `build = []`. | Cargo rejects the first three and reports an unstable feature for the array. `hug` silently uses the conventional root in all four cases, even as historical proof. | Reject invalid stable configuration with a location and limit unsupported arrays. None can supply a default root. |
| R11-F1.13 | Live package proof, both refs directions and traversal | Edit the original `pick` and compare incoming refs, `--callers`, and both owners' `--callees`. Run depth two with caching disabled, cold, and warm. | Incoming and callers list both owners. Both outgoing reports have the library's resolved target ID. All cache modes traverse both relays. | Only the selected binary proves a package call and advances traversal. The unmounted caller can retain a limitation. |
| R11-F1.14 | Pinned inventory and removal settlement | Remove `pick` with the custom target selected in both snapshots. Repeat when the override is added or removed along with `pick`, leaving the conventional caller bytes intact. | Both roots dangle with the override on both sides. The conventional caller still dangles in both switch directions and its relay follows. | Historical proof needs the caller in the pinned graph and an eligible current module route. Retain the genuine dangling call when its target placement exists in both. Limit the conventional call on the side where Cargo omitted it. |
| R11-F1.15 | File-local occurrence and declaration projection | Inspect `demo::pick()` through `hug symbols --json-full` and compare with `hug refs --callees`. | The qualified occurrence retains its written path without a package target ID. The wrong target appears only after package lookup. | Keep file-local output and declaration eligibility independent of crate-target selection. |

Reuse the existing per-kind discovery loop and manifest readers. Retain the
declared names and normalized paths before testing file availability.
Suppress same-kind inferred roots claimed by name or path, and limit
competing inferred paths with no unique selection. For build scripts,
parse the stable bool and path forms and carry their selection through the
same live and pinned graph construction. This removes the wrong proofs
without running Cargo or any build scripts from `hug` and without adding
snapshot-dependent facts to the occurrence cache. Cover the shared
discovery decision once per relevant target shape, with exact live and
pinned public results and a CLI direction check.
[Root enumeration](../../lib/src/package/references/rust/crates.rs#L106) ·
[Current config capture](../../lib/src/package/references/config.rs#L54) ·
[Pinned inventory](../../lib/src/package/references/inventory.rs#L275) ·
[Historical settlement](../../lib/src/package/references/search.rs#L496)

## Blocked Findings

None.

## Recurrence

**R11-F1** is a newly found sibling of **R10-F3**, specifically its
crate-root and target identity check at **R10-F3.10**. Review 10 checked a
package with distinct binary names and genuinely shared roots. That sweep
missed the same-kind name override, the inferred path conflict, and the
build-script selection that also decide which module tree supplies a
binding. The checks for edition-specific lookup and legitimate shared
mounts remain fixed. This class has a concrete boundary in the captured
target options. The repair only needs to model the confirmed selections
or withhold their proof when the options are unsupported or ambiguous.
[Review 10 finding](review-10.md#r10-f3-high--rust-reference-lookup-applies-newer-edition-rules-to-older-crates) ·
[Review 10 repair ledger](log.md#implementation-of-review-findings-10)

## Verification

| User-visible requirement | Strongest relevant evidence |
| --- | --- |
| Git bases, candidate selection, and ownership | Level 1 scratch repositories cover all four bases, divergent history, missing refs, an unborn branch, linked worktrees, nested ownership, moves, staged restoration, and empty stdout on a Git failure. Read counters verify that file-only selection avoids historical source reads. [Bases](../../cli/tests/changed/bases.rs) · [Ownership](../../cli/tests/changed/ownership.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) |
| Declaration matching and attribution | Level 1 tests cover exact and edited moves, conditional twins, separate trait implementations, field and enum variant signatures, multiple classes, docs, comments, significant indentation and literals, and refusal of a recovered parse. [Comparison](../../lib/tests/l1/change_compare.rs) · [CLI selection](../../cli/tests/changed/selection.rs) |
| Command and structured output | Level 1 CLI tests cover argument conflicts, explicit local and nested selection, context parents, JSON and JSON Lines, counts, output order, empty and partial reports, complete index selection, and exit status. [CLI blast radius](../../cli/tests/changed/blast_radius.rs) · [Selection tests](../../cli/tests/changed/selection.rs) |
| Resolution, limited evidence, historical lookup, and depth | Level 1 first-pass language fixtures exercise direct and forwarded uses, shadowing, removals, moves, caller identity, surviving replacements, and wholly new modules. Second-pass suites cover the promised language-specific forms. Other fixtures cover Rust typed fields, literals, patterns, globs and macro paths, the five- and six-file thresholds, nested package exclusion, and shortest paths through a cycle. The new Cargo cases in R11-F1 produce incorrect package proofs despite the automated suite passing. [Rust cases](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript cases](../../lib/tests/l1/resolution_ecma.rs) · [Python cases](../../lib/tests/l1/resolution_python.rs) · [Library report](../../lib/tests/l1/blast_radius.rs) · [Depth](../../lib/tests/l1/blast_depth.rs) |
| SQLite replay, maintenance, and reuse | Level 1 covers disabled, cold, warm, locked, damaged, and incompatible stores, caller freshness, configuration-only edits, concurrent writes, path-free reuse, narrow and wide sections, projection rebuilds, controlled collection, and old JSON isolation. The iteration's three stale-revision tests and both export goldens passed. [Store fixtures](../../lib/tests/l1/cache_store.rs) · [Projection repair](../../lib/tests/l1/cache_index_repair.rs) · [Revision tests](../../cli/tests/symbols/cache_upgrade.rs) |
| Styled blast-radius and refs views | Level 2 tests on the registered tmux, WezTerm, and Kitty backends check captured text, styles, coverage, and links. This run exercised tmux in a focus-safe background session. GUI entries used their availability gates. The feature defines no physical keyboard input behavior requiring Level 3. [Terminal fixtures](../../cli/tests/level2_declarations.rs#L1014) |

`just test` in `tree-hugger/` passed 7,020 Level 1 tests on Linux with
zero skipped and zero at or above 5 seconds. The longest took 1.844 seconds.
`just lint` passed both packages, and
`just check-tier-coverage tree-hugger` found no stranded tests. The
focus-safe `just test-l2` run required tmux and passed its 12 actual
backend executions among 37 selected entries. I used the existing suite
evidence for unchanged Sniff behavior and left cross-OS verification to CI.

## Input Robustness Matrix

The recent repair extends the existing Cargo TOML loader. It does not add
a distinct syntax parser. Invalid input defaults to a located rejection
or a located configuration limit before it can supply package proof.
Valid source that can be analyzed independently remains available when
configuration prevents a package binding. TOML has no null value, so
attempted null syntax is a document error.

| Validation site | Controls and exceptions |
| --- | --- |
| Cargo TOML document | The authored manifest is accepted, including unrelated valid fields. Dedicated public loader cases reject duplicate keys, trailing text, and non-UTF-8 bytes. The malformed-edition CLI case reports the field's location and emits no report. [Manifest cases](../../lib/tests/l1/manifest_loaders.rs#L111) · [CLI case](../../cli/tests/changed/blast_radius.rs#L1568) |
| Edition strings and package inheritance | Missing package edition uses 2015. The valid edition strings use the shared validator. Empty, unknown, and wrong-type values are rejected. Omitted target edition takes the package edition. Library and binary override controls and invalid values exercise the same target reader used by example, test, and benchmark tables. Package inheritance accepts both authored table spellings. An empty table, false inheritance flag, and wrong-type inheritance flag are rejected. Provider workspace and target editions accept strings. [Edition matrix](../../lib/tests/l1/manifest_loaders.rs#L111) · [Public loader](../../lib/src/package/manifest.rs#L364) |
| Workspace provider and target options | An absent provider path uses the nearest captured workspace. A nonempty explicit path selects its provider. Missing or unusable providers produce limits, and the historical lookup cannot borrow the live value. Omitted auto flags follow the edition default, explicit false disables the category, and wrong types fail validation. Omitted target arrays allow discovery and empty arrays supply no explicit targets. The shared array validator rejects a wrong outer type or an invalid member, including mixed arrays. Optional paths use conventional discovery when absent and fail for empty, wrong-type, or escaping values. The target-root sweep identifies the remaining semantic conflict described in R11-F1. [Cargo shape tests](../../lib/tests/l1/manifest_loaders.rs#L111) · [Provider tests](../../lib/tests/l1/resolution_rust_self_types.rs#L4328) |
| Build-script choice | The same valid manifest with the setting omitted is the control. Explicit true selects the conventional script and false selects none. A nonempty relative path selects that captured source. Empty or wrong-type stable values and unsupported arrays must supply no target proof. The CLI currently treats every one of these edits as if the setting were absent. R11-F1 covers the resulting loader and consumer gaps. [Finding instances](#r11-f1-high--rust-dependency-reports-use-crate-roots-that-cargo-does-not-select) |

The existing Level 1 matrices for Node JSON, TypeScript JSONC, Go and Swift
manifests, and stored SQLite section data ran as part of the package suite.
Their format-specific cases and invalid-input defaults are recorded in
the earlier reviews. Storage validation refuses damaged data before it can
supply a projection and recomputes it when possible.
[Review 2 matrix](review-2.md#verification-and-input-robustness) ·
[Review 5 matrix](review-5.md#verification-and-input-robustness)
