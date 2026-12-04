---
$schema: feature-review.yaml
ready: false
findings:
  - "R12-F1 (high): Rust package lookup silently chooses one of two mounts of a shared module"
  - "R12-F2 (high): CLI help describes outdated reference scope and evidence"
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
reviewed_by: codex/gpt-6.2-sol
recurrence: true
created: "2026-11-28T16:51:48-08:00"
spec: 2026-11-26-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-11-26-blast-radius/spec.md`"
feature: 2026-11-26-blast-radius/review-12.md
previous: 2026-11-26-blast-radius/review-11.md
next: 2026-11-26-blast-radius/review-13.md
log: /home/build/wt/rusty-biscuit/feat-symbol-blast-radius/tree-hugger/features/2026-11-26-blast-radius/log.md
implemented_by: codex/gpt-6.2-sol
---

# Blast Radius Review 12

**Production readiness is false.** Review 11's Cargo target-selection
repair passes all 24 required checks. Two new findings remain. Rust
dependency proof can change when two module declarations are reordered,
and the shipped help describes obsolete reference behavior.

## Previous Finding Verification

The required instances use the child IDs from the Review 11 repair ledger.
I checked the assertions in the public library and CLI tests, ran the full
Level 1 suite, and replayed the authored-module route in a scratch package
that passed offline Cargo checking. Earlier verification tables close the
findings they carried. The earlier reviews contain no author rulings.
[Review 11](review-11.md) · [Repair ledger](log.md#implementation-of-review-findings-11)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| **R11-F1** Rust dependency reports use crate roots that Cargo does not select | All 24 ledger rows | **verified fixed** | The running tests establish the selected targets, exact live and historical evidence, and independent file-local output. | R12-F1 is a new sibling involving multiple authored module routes to a selected source. |
| R11-F1.1 | Binary name claim, flat and directory roots, and default package binary | verified fixed | Both replaced layouts stay limited. The custom caller and relay resolve. The package-name case also limits the replaced `src/main.rs`. [Kind matrix](../../lib/tests/l1/resolution_rust.rs#L1183) · [Package-name case](../../lib/tests/l1/resolution_rust.rs#L1307) | — |
| R11-F1.2 | Example name and path selection | verified fixed | Both conventional example layouts are limited by the explicit selection, and only the custom caller advances to its relay. [Example case](../../lib/tests/l1/resolution_rust.rs#L1255) | — |
| R11-F1.3 | Integration-test name and path selection | verified fixed | Both conventional integration-test layouts are limited by the explicit selection, and only the custom caller advances to its relay. [Integration-test case](../../lib/tests/l1/resolution_rust.rs#L1260) | — |
| R11-F1.4 | Benchmark name and path selection | verified fixed | Both conventional benchmark layouts are limited by the explicit selection, and only the custom caller advances to its relay. [Benchmark case](../../lib/tests/l1/resolution_rust.rs#L1265) | — |
| R11-F1.5 | Edition defaults and explicit discovery flags for all four kinds | verified fixed | The shared assertions exercise omitted and true flags under Rust 2015, and false under Rust 2021. The distinct automatic target retains proof when its discovery is enabled. [Kind matrix](../../lib/tests/l1/resolution_rust.rs#L1183) · [Edition control](../../lib/tests/l1/resolution_rust.rs#L1027) | — |
| R11-F1.6 | Distinct name, distinct kind, normalized same path, and shared edition mounts | verified fixed | The tests preserve independent names and target kinds, apply the authored edition to a claimed path, and keep a binding limited when distinct crate mounts disagree. [Kind matrix](../../lib/tests/l1/resolution_rust.rs#L1183) · [Cross-kind control](../../lib/tests/l1/resolution_rust.rs#L1339) · [Shared source](../../lib/tests/l1/resolution_rust.rs#L1084) | — |
| R11-F1.7 | Authored library path and `autolib = false` | verified fixed | Only the custom library is reachable in the first case. The disabled convention gives the caller `module_not_in_tree`. [Library case](../../lib/tests/l1/resolution_rust.rs#L1352) | — |
| R11-F1.8 | Explicit target outside the captured sources | verified fixed | The target in `tools/fixtures` still claims its name. The conventional candidate has no proof or relay. [Unavailable root](../../lib/tests/l1/resolution_rust.rs#L1307) | — |
| R11-F1.9 | Competing conventional filenames, pathless tables, and package-name collision | verified fixed | All four kinds limit flat and directory competitors, including pathless declarations. Main and package-name binary competitors are limited. A unique authored path still proves its call. [Kind matrix](../../lib/tests/l1/resolution_rust.rs#L1183) · [Package-name case](../../lib/tests/l1/resolution_rust.rs#L1307) | — |
| R11-F1.10 | One authored module route into a suppressed conventional root | verified fixed | The test asserts the exact `crate::pick` site. A separate Cargo-checked replay resolves the caller through its custom binary and reaches both depth-two callers. [Authored module control](../../lib/tests/l1/resolution_rust.rs#L1368) | R12-F1 covers multiple authored routes, which this instance did not require. |
| R11-F1.11 | Conventional, enabled, disabled and custom build scripts, live and pinned | verified fixed | Exact helper sites distinguish all four settings and changes between settings. A dangling site requires the selected script on both sides. [Build-script cases](../../lib/tests/l1/resolution_rust.rs#L1517) | — |
| R11-F1.12 | Invalid build values and unsupported arrays | verified fixed | The public loader distinguishes wrong scalars, tables, paths and array elements. Valid unsupported arrays give a located limit. The CLI and pinned tests withhold package proof. [Manifest matrix](../../lib/tests/l1/manifest_loaders.rs#L111) · [CLI cases](../../cli/tests/changed/blast_radius.rs#L1624) · [Pinned cases](../../lib/tests/l1/resolution_rust.rs#L1557) | — |
| R11-F1.13 | Incoming, callers, outgoing, cache states, and depth | verified fixed | The selected target has the only incoming and outgoing package proof. Exact reports with cache disabled, cold, and warm include its relay and exclude the conventional relay. [Refs case](../../cli/tests/symbols/refs.rs#L5441) · [Blast-radius case](../../cli/tests/changed/blast_radius.rs#L1583) | — |
| R11-F1.14 | All four combinations of pinned and current target selection | verified fixed | Exact dangling sites and relays occur only for a caller selected in both snapshots. An override added or removed with the symbol leaves the affected caller limited. [Historical placement](../../lib/tests/l1/resolution_rust.rs#L1381) | — |
| R11-F1.15 | Declaration selection and file-local occurrence projection | verified fixed | The complete index keeps the conventional declaration and its written qualifier without a package ID. The outgoing report adds an ID for the selected binary only. [CLI indexes and refs](../../cli/tests/symbols/refs.rs#L5441) | — |
| R11-F1.16 | Empty target arrays in Rust 2015 | verified fixed | Each of the four empty arrays disables discovery for its own kind. The control with arrays omitted keeps all four automatic targets. [Empty-array case](../../lib/tests/l1/resolution_rust.rs#L1270) | — |
| R11-F1.17 | Hidden flat and directory candidates | verified fixed | The exact results cover eight hidden paths, two per kind, with no proven target. [Hidden inputs](../../lib/tests/l1/resolution_rust.rs#L1292) | — |
| R11-F1.18 | Duplicate authored names after path inference | verified fixed | The tests distinguish duplicate selected declarations from uninferable entries and verify that an explicit path claim cannot make a competing pathless declaration unique. [Duplicate targets](../../lib/tests/l1/resolution_rust.rs#L1408) · [Kind matrix](../../lib/tests/l1/resolution_rust.rs#L1183) | — |
| R11-F1.19 | Unmounted impl and macro alternatives | verified fixed | An unmounted source supplies no competing member or macro proof. The authored-mount control restores the corresponding limits. [Alternative index cases](../../lib/tests/l1/resolution_rust.rs#L1486) | — |
| R11-F1.20 | Unavailable conventional competitor | verified fixed | The candidate remains a selection competitor and is reported inaccessible. Removing it restores the unique route. [Unreadable competitor](../../lib/tests/l1/resolution_rust.rs#L1464) | — |
| R11-F1.21 | Rust 2015 library, binary and benchmark fallback paths | verified fixed | The legacy paths give exact proof under 2015, with 2021 controls for the same files. [Fallback cases](../../lib/tests/l1/resolution_rust.rs#L1440) | — |
| R11-F1.22 | Located build configuration limits and independent lexical evidence | verified fixed | The CLI asserts the current pointer, line, column and no package proof, with `helper::pick` still in the file-local index. The pinned test asserts a located base limit and no dangling proof. [Current](../../cli/tests/changed/blast_radius.rs#L1624) · [Pinned](../../lib/tests/l1/resolution_rust.rs#L1557) | — |
| R11-F1.23 | Conditional or opaque authored routes that may supply a replacement | verified fixed | `cfg_attr(path)` and `include!` preserve uncertainty over a possible dereference replacement. The ordinary route supplies a true-miss control. [Conditional and opaque routes](../../lib/tests/l1/resolution_rust.rs#L1574) | — |
| R11-F1.24 | Ignored conventional competition on the current and pinned sides | verified fixed | An ignored path affects selection in each snapshot without supplying a new analysis row. The one-root live and historical cases restore the exact caller and relay. [Ignored competitor](../../lib/tests/l1/resolution_rust.rs#L1605) | — |

## Unblocked Findings

### R12-F1 (high) — Rust package lookup silently chooses one of two mounts of a shared module

**Authority — spec, Import resolution and Dependents.** Rust must keep
module namespaces distinct and give a limitation when a binding is
ambiguous. A proven edge requires a unique binding, and depth follows only
proven edges. The defect class is dropping an authored module placement
before checking which declaration a shared source site refers to.
[Import resolution](spec.md#import-resolution) · [Dependents](spec.md#dependents)

The Tree Hugger library's [crate module graph](../../lib/src/package/references/rust/crates.rs#L334)
visits an external source file only once per crate. The second visit limits
the incoming module edge but leaves the first placement as the only
context for the file's own references. The library's
[package lookup](../../lib/src/package/references/rust.rs#L526) compares only
the placements that made it into the graph. With two parents, a written
`super::` path can take a different meaning in each parent. The report
can prove one target, discard the other, and follow a relay based on the
arbitrary choice.

The reproduction extends the single `#[path]` module pattern already used
by the previous repair. In a package with Rust edition 2021, use these files.
Both module orders pass `cargo check --offline`.

```rust
// src/lib.rs
pub mod right;
pub mod left;

// src/right.rs
#[path = "shared.rs"]
pub mod child;
pub fn pick() -> u8 { 9 }

// src/left.rs
#[path = "shared.rs"]
pub mod child;
pub fn pick() -> u8 { 8 }

// src/shared.rs
pub fn run() -> u8 { super::pick() }
pub fn relay() -> u8 { run() }
```

Pin that state and change the left function's return value. Run
`hug blast-radius --json --no-cache --depth 2 --file src/left.rs pick`.
It lists `run` as resolved at distance one and `relay` at distance two.
Swapping the two `mod` declarations removes both rows. The call site
should have an ambiguous-route limitation because its two module
contexts disagree. Its relay therefore has no proven path from this change.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R12-F1.1 | Live package occurrence and traversal | Edit the left `pick` in the fixture. Swap the root's two `mod` lines, leaving caller bytes intact. | One order resolves `super::pick` and follows `relay`. The other excludes the site entirely. | Keep one limited site for each competing declaration the spelling can name and withhold depth-two proof. |
| R12-F1.2 | Named imports, globs and re-export lookup | Replace the qualifier with `use super::pick`, `use super::*`, or call `super::alias()` after both parents author `pub use pick as alias`. | Each edit changes the proven caller and relay when the module declarations are swapped. | No alias, import or glob provides a unique target across the two contexts. Apply the existing rules for whether an unresolved alias appears as a suggestion. |
| R12-F1.3 | Macro argument occurrence | Wrap `super::pick()` in a local expression passthrough macro. | The same order change flips the package proof and its relay. The site is correctly recorded as a usage. | Keep the usage and its written path. Withhold the proven edge. |
| R12-F1.4 | Typed member lookup and positive impl clauses | Give the two parents their own `Value` and `Shape`. In the shared file read `input.pick_field` and call `input.pick_method()` with `input: super::Value`. Use `impl super::Shape for Child`. | Changing the selected parent's declaration yields resolved field, method and implements evidence from the shared file. The field and method also advance to `relay`. | Each route-dependent site remains limited, with its role preserved. The concrete same-file field read in the changed parent's own impl still establishes its binding. |
| R12-F1.5 | Incoming refs, callers, callees and complete indexes | Run `hug refs --json 'src/left.rs#pick'` with and without `--callers`, and `hug refs --json --callees run`. Compare both module orders and `hug symbols --json-full --file src/shared.rs`. | The incoming reports list a resolved row for only the arbitrarily retained parent. The outgoing occurrence changes target ID. The complete index consistently preserves `super::pick` without a package target ID. | Withhold the package proof in all three refs projections and preserve the independently valid file-local occurrence. |
| R12-F1.6 | Historical settlement and depth | Pin the two-parent fixture, remove `left::pick`, and gate the left parent off in the working tree. The right parent and shared source survive. Both snapshots pass offline Cargo checking. | The retained left placement produces a resolved dangling row and follows its relay, though the surviving use still binds in the right module. | A missing target in one retained context cannot establish historical uniqueness or current absence. Keep the site limited and the relay off this path. |
| R12-F1.7 | Cache and source-order independence | Run the same comparison with the left placement retained and use no cache, a fresh isolated database, and a second read of that database. | All three reproduce the same false resolved rows. The file-local occurrence lacks the false ID. | Make the package decision from the captured placements in each run. Keep cache parity without adding package state to the occurrence cache. |
| R12-F1.8 | Single mount, agreeing anchor, and different crates | Use one authored mount, spell `crate::left::pick()` in both contexts, or mount the shared source once in a library and once in its build-script crate with different `super::pick` bindings. | The single mount and the crate-anchored path resolve. Distinct crate mounts already give `ambiguous_module_route` for the disagreeing relative path. | Preserve the unique-path controls and the existing cross-crate ambiguity decision. |
| R12-F1.9 | Path lookup into the shared source | Add `src/entry.rs` and have separate functions call `crate::left::child::run()` and `crate::right::child::run()`. Pin and edit `run`. Both orders pass Cargo checking. | One caller resolves and the other has an ambiguous-route limit. Reordering the hosts swaps those results. | Apply the same proof policy to both explicitly written routes. Both name the same authored declaration. If a placement stays unmodeled, carry its limit consistently. |
| R12-F1.10 | Member indexing from the shared source | Define a separate `Value` in each parent and `impl super::Value { pub fn app_member(&self) { … } }` in the shared file. Edit that method and call it through each explicitly typed value in `src/entry.rs`. | The two calls compile. Only one appears as a resolved dependency, and its identity switches with host order. | Index the member for both written types when both placements can be established. A discarded route must leave uncertainty and cannot exclude the caller as unrelated. |
| R12-F1.11 | Surviving member alternative in the current snapshot | Replace the shared impl with `impl core::ops::Deref for super::Value` pointing to a shared type with `pick_method`. Pin with a right-parent inherent `pick_method`, then remove it. The unchanged typed caller still compiles through dereference. | When the right placement is discarded, the report calls the right method use dangling. Swapping the parents preserves a limited result. | A surviving candidate prevents dangling proof in either declaration order. |

Use the existing module-route limit and lookup agreement rule. Distinguish
a repeated source under a second parent from a source that recurs along
its own ancestry. Keep traversal bounded and carry any unmodeled placement
into lookups from that file and into decisions about its declarations and
member alternatives. The existing report limit and authored declaration ID
can represent the result.
[Member indexing](../../lib/src/package/references/rust.rs#L243) ·
[Historical settlement](../../lib/src/package/references/search.rs#L500)

### R12-F2 (high) — CLI help describes outdated reference scope and evidence

**Authority — defect.** The shipped commands tell a developer that a
cross-file lookup never runs and omit the cross-file proof tier from the
blast-radius explanation. The two commands actually return that proof in
normal use. The defect class is command help describing an earlier resolver
instead of the shipped package behavior. [Tree Hugger CLI help declarations](../../cli/src/main.rs#L626) ·
[Current CLI reference](../../docs/cli.md#refs)

Use the one-parent control from R12-F1. The named call resolves across
files in incoming and outgoing refs, and a change to its target produces
a resolved dependent in blast radius. Compare those outputs with the
command help.

| Instance | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R12-F2.1 | Root listing and short refs help | `hug --help` and `hug refs -h`. | Both describe refs as confined to its own file. | Introduce package-level proof while keeping the focus on one selected declaration. |
| R12-F2.2 | Long refs help and help subcommand | `hug refs --help` and `hug help refs`. | Both explicitly say a caller in another file is never listed, although the control lists one. | Explain the declaration's own file and supported package resolution, including resolved callers and outgoing targets. |
| R12-F2.3 | Blast-radius tier explanation | `hug blast-radius --help` and the same fixture via `hug blast-radius --json`. | Help lists only `established` and `name_only`. The command emits `resolved`, and the historical control covered by the suite emits `dangling`. | Explain all evidence tiers and the dangling marker in the help. |
| R12-F2.4 | Neighboring command summaries and canonical guide | Read short blast-radius help and both changed-selection flags in declaration help. Compare with the canonical refs and blast-radius examples. | The blast-radius summary names package scope. The declaration flags distinguish changed symbols from changed files. The canonical guide already shows package proof and dangling. | Keep these accurate parts and use their distinctions in the changed help text. |

Update the two command descriptions and pin their public help output with
a focused Level 1 check. The existing report fixtures already establish the
behavior the revised help should describe.

## Blocked Findings

None.

## Recurrence

**R12-F1** is a newly found sibling of the target and module selection
class in Review 11's **R11-F1**, which recurred from Review 10's **R10-F3.10**.
Those checks exercised competing conventional targets, a suppressed root
with one authored module route, and distinct crates that mount the same
source. The sweep missed two authored parents in the same crate, where
the graph discards a route before the agreement check can see it. There
is no remaining failure in the earlier 24 required instances. This report
bounds the repair to visible authored placements and their existing lookup
consumers. **R12-F2** is a distinct help-output defect.
[Review 11 sweep](review-11.md#r11-f1-high--rust-dependency-reports-use-crate-roots-that-cargo-does-not-select) ·
[Review 10 target checks](review-10.md#r10-f3-high--rust-reference-lookup-applies-newer-edition-rules-to-older-crates)

## Verification

| User-visible requirement | Strongest relevant evidence |
| --- | --- |
| Base selection, ownership and source reads | Level 1 scratch-repository cases cover all four bases, divergent branches, absent refs, unborn and linked checkouts, exact and edited moves, restored staged edits, and no output after a Git failure. Counters check zero historical reads for file-only selection and base inventory only for a searched removal. [CLI baselines](../../cli/tests/changed/bases.rs) · [Ownership](../../cli/tests/changed/ownership.rs) · [Sniff pinned trees](../../../sniff/lib/tests/l1/committed_tree.rs) · [Read counters](../../lib/tests/l1/blast_radius_reads.rs) |
| Symbol matching, change classes and attribution | Level 1 covers conditional twins, separate trait implementations, member signature edits, independent and combined classes, formatting, literal and indentation changes, and refusal of recovered parses. [Comparison](../../lib/tests/l1/change_compare.rs) · [Blast-radius tests](../../cli/tests/changed/blast_radius.rs) |
| CLI selection, results and status | Level 1 covers explicit locals and nested items, parent context, incompatible flags, complete indexes, JSON, JSON Lines, counts, sort order, empty output and partial errors. Direct CLI help checks found R12-F2. [Declaration selections](../../cli/tests/changed/selection.rs) · [Blast-radius tests](../../cli/tests/changed/blast_radius.rs) |
| Reference confidence, historical lookup and depth | Level 1 fixtures cover the supported first- and second-pass import and receiver forms, aliases, shadows, removed sources and forwarders, replacements, new modules, the five- and six-file threshold, test callers outside the seed filter, and shortest traversal through a cycle. Compiler-checked and CLI fixtures reproduced the shared-module ambiguity in R12-F1. [Rust](../../lib/tests/l1/resolution_rust.rs) · [ECMAScript](../../lib/tests/l1/resolution_ecma.rs) · [Python](../../lib/tests/l1/resolution_python.rs) · [Depth](../../lib/tests/l1/blast_depth.rs) · [Language support](../../docs/references/language-support.md) |
| SQLite parity, reuse and maintenance | Level 1 covers disabled, cold, warm, unavailable and foreign-version stores, fresh caller inventories, configuration changes with unchanged source, concurrent writes, path and ID rebinding, section narrowing and widening, repair, collection and old JSON isolation. [Store suite](../../lib/tests/l1/cache_store.rs) · [Projection repair](../../lib/tests/l1/cache_index_repair.rs) · [Selective reads](../../lib/tests/l1/cache_read_set.rs) |
| Styled blast-radius and refs reports | Level 2 captures assert rows, links, tiers, coverage and styling using the registered tmux, Kitty and WezTerm paths. The run required tmux and executed both views in background panes. The other backend entries used their availability gates. The commands have no physical-input behavior requiring Level 3. [Terminal scenarios](../../cli/tests/level2_declarations.rs#L1014) |

- `just test` in `tree-hugger/` ran 7,057 Level 1 tests on Linux, with
  zero failures, zero skips and zero at or above five seconds. The longest
  took 1.827 seconds.
- `just test sniff` ran 3,879 Level 1 tests, with zero failures and zero at
  or above five seconds. The tier filter excluded 33 entries.
- `just lint` passed for both Tree Hugger packages.
  `just check-tier-coverage tree-hugger` reported zero stranded tests.
- The focus-safe `just test-l2` run selected 37 entries and recorded 12
  actual tmux executions with zero failures. This review uses the
  repository's usual CI scope for cross-OS verification.
- The Windows timings in the repair log describe five tests that took
  5.102–6.126 seconds under load. All five measured 2.965–3.416 seconds
  when rerun with one worker. The reported processor queue was 20 on 12
  logical CPUs. These timings meet the loaded-host allowance.
  [Repair timings](log.md#implementation-of-review-findings-11)

## Input Robustness Matrix

The repair expands the existing Cargo TOML loader and its consumers.
Invalid shapes default to a located error or configuration limit before
they can provide package proof. The matrix uses public loader results to
test field decisions and small CLI fixtures to test location and output.
TOML has no explicit null value.

| Loader or validator | Controls and exceptions |
| --- | --- |
| Cargo TOML document | A representative manifest and unrelated valid TOML sections are accepted. Public tests reject duplicate keys, trailing garbage, invalid UTF-8 and attempted null syntax. [Document cases](../../lib/tests/l1/manifest_loaders.rs#L281) |
| Package, name and target shapes | The package may be absent with a workspace, and an empty package table still defines a boundary. Missing optional names remain absent, while explicit target entries require a name. The shared target-list reader retains empty versus absent arrays and rejects an invalid whole value, one invalid element, and all-invalid elements. The other kinds exercise its wiring. [Cargo control and target cases](../../lib/tests/l1/manifest_loaders.rs#L142) |
| Automatic discovery and edition | Omitted flags take the per-kind defaults, including the 2015 exception for an authored list. Explicit booleans retain their value. An omitted package edition defaults to 2015, an omitted target edition inherits the package edition, and an authored workspace edition needs a valid captured provider. The tests cover valid values, incorrect shapes and inheritance on each snapshot. [Field matrix](../../lib/tests/l1/manifest_loaders.rs#L111) · [Edition and provider tests](../../lib/tests/l1/resolution_rust_self_types.rs#L4281) |
| Target and build paths | Absent target paths use the applicable convention. Authored relative paths must stay inside the package. The tests cover valid paths and reject wrong types, empty values and out-of-scope paths. [Path cases](../../lib/tests/l1/manifest_loaders.rs#L274) |
| Build-script selection | Missing and true select the convention, false disables it, and a valid in-scope path selects an authored script. An empty array and a well-formed nonempty array both produce a located unsupported-configuration limit. A scalar of the wrong type, a table, an empty path, mixed or all-invalid arrays, and an empty element fail validation. CLI tests assert an empty stdout and a located rejection for a wrong scalar. They assert limited coverage and preserved lexical evidence for the unsupported array. Pinned tests require a location and no dangling proof. [Build field cases](../../lib/tests/l1/manifest_loaders.rs#L184) · [CLI wiring](../../cli/tests/changed/blast_radius.rs#L1624) · [Pinned wiring](../../lib/tests/l1/resolution_rust.rs#L1557) |

The existing Node JSON, TypeScript and JavaScript configuration, Go and
Swift manifest, and SQLite damage cases passed in the Tree Hugger Level 1
run. Those validators and loaders retain their earlier matrices.
[Earlier loader matrix](review-2.md#verification-and-input-robustness) ·
[Earlier storage matrix](review-5.md#verification-and-input-robustness)
