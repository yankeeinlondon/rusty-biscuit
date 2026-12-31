---
$schema: feature-review.yaml
ready: false
findings:
  - 'R1-F1 (high): Incomplete Rust spans hide declaration and implementation changes'
  - 'R1-F2 (high): Attribute normalization erases meaningful literal changes'
  - 'R1-F3 (high): Rust module discovery bypasses the shared parse cache'
  - 'R1-F4 (medium): Cargo validation failures become authoritative empty or missing facts'
  - 'R1-F5 (low): Published caller-skill links do not resolve after installation'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-27T20:36:36-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-1.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
next: 2026-10-26-change-detection/review-2.md
---

# Review 1: Change Detection

The feature is **not production ready**. Ordinary Rust edits can be reported
as unchanged, and malformed Cargo inputs can produce misleading dependency
descriptions. There are also avoidable repeated parses and broken navigation
in the installed caller skill. All five findings can be repaired within the
agreed advisory scope; none waits on a human ruling.

This is the first implementation review, so there are no previous findings to
close or carry forward. The original exploration was read as background; the
spec's delivery contract and author decisions take precedence.

## Verification and scope

Reviewed the library, CLI, schema, topic pages, caller skill, implementation
log, and the shared Sniff and Tree Hugger additions. Two agents independently
extracted the implementation decisions and deferred work before the comparison
with the spec. No application code was changed during review.

Fresh verification:

- `just test` in `change-detection/`: **372 passed, zero skipped**, no test
  at or above 5 seconds. Nextest execution took 6.884 seconds; the recipe
  reported 31 seconds including preparation/build work.
- `just check-tier-coverage change-detection`: **zero stranded tests**.
- Additional `target/debug/change --json` runs used temporary, isolated Git
  repositories, fixed commit metadata, and one edited input per case. The
  reproductions below describe their source and document edits. Valid control
  cases were run alongside invalid ones. Fixture Git commands were confined
  to those temporary repositories.
- A small module-resolution fixture also compiled through `rustc`; the
  analyzer correctly followed a literal `#[path]` module's child directory.
- Inspected the already published `use-change-detection` skill and checked
  its local link destinations relative to the installed files.

The parse-cache finding uses a deterministic production call trace, not a
wall-clock estimate. An optional debugger probe timed out without producing
measurement evidence; no performance conclusion below relies on it. The
implementation's recorded Sniff/Tree Hugger gates were inspected but not
repeated. Cross-OS proof remains CI's responsibility and does not block this
review.

| Spec behavior | Strongest relevant verification inspected | Assessment |
|---|---|---|
| Worktree, staged, committed, unborn, conflicted, sparse, missing-object and changing-input capture | L1 public-API `capture` and `analyze` suites, schema validation, injected capture hooks | Appropriate level; package suite passed |
| Raw bytes, modes, symlinks, submodules, exact/ambiguous moves, dirty-checkout independence | L1 fixed Git-object and filesystem fixtures | Appropriate level; package suite passed |
| Rust declaration facets, tests, mixed roles, outside-declaration ranges and uncertainty | L1 `analysis` and `source` tests, plus shipped CLI probes | Missing cases exposed by R1-F1 and R1-F2 |
| Configuration and Cargo parsing, types, locations and redaction | L1 public-API robustness matrix plus CLI loader wiring | Loader coverage is present; downstream Cargo decisions fail R1-F4 |
| Side-local ownership, inheritance, reverse dependents, cycles and bound test-input facts | L1 `analysis`, `analyze`, Cargo and impact tests | Appropriate level; package suite passed |
| Documentation matching and unchanged Sniff projection | L1 documentation tests and public-API comparison with the legacy projection | Appropriate level; package suite passed |
| CLI arguments, JSON document/stream routing, exit codes, plain output and summary ordering | L1 CLI subprocess tests and rendering tests | Appropriate level for these requirements |
| Parse each distinct content once per report | Private cache unit test; production-path inspection | Public pipeline bypasses that cache: R1-F3 |
| Usable published caller skill | Publication success recorded by implementer; installed files inspected in review | Publication succeeds but navigation fails: R1-F5 |

The spec requires no keyboard, mouse, terminal-encoder, scrolling, or
particular rendered-color behavior. These requirements do not need Level 2
or Level 3 evidence. Both packages declare their consolidated L1 targets;
their module declarations and tier check select the tests reviewed here.

## Findings

### R1-F1 (high): Incomplete Rust spans hide declaration and implementation changes

**Authority — spec:** “Report added, removed, modified, and unchanged
declarations,” including supported signature/visibility/attribute facets;
“Retain unassigned changed ranges at file level; do not discard edits outside
extracted declarations.” The acceptance cases also require macro and
outside-declaration edits to retain observations and uncertainty.

**Defect class:** a source projection treats a captured name span as the
whole declaration, and the fallback range calculation treats any covered
portion of a line as covering the whole line.

In the `change-detection` package,
[`project_record`](../../change-detection/lib/src/source/facts.rs:189)
uses Tree Hugger's `source.declaration_span` directly. Tree Hugger's
[`ExtractedDefinition`](../../tree-hugger/lib/src/file/tree_file/definitions.rs:100)
documents that its anchor can be the name node when the query supplied no
context capture. Constants, macro definitions, fields, and enum variants
reach that case. The resulting declaration comparison sees only the
unchanged identifier. Its changed-declaration list then excludes the item,
so effect discovery and declaration-specific limits do not run.

The `change-detection` package's
[`unassigned`](../../change-detection/lib/src/source/compare.rs:382)
subtracts inclusive **line** ranges. An unchanged identifier elsewhere on
the edited line therefore also prevents the missing text from appearing as
an unassigned change. This affects implementation headers even when all
method bodies are unchanged.

Reproduction: use a normal package manifest and change this `src/lib.rs`:

```rust
pub const F: u32 = 1;
pub fn read() -> u32 { F }
```

Change only `1` to `2`, then run `change --json`. Both declarations are
`unchanged`; `F`'s span covers its one-character name. There are no unassigned
ranges, no source-analysis limit, and no relationship from `F` to `read`.
Only the file row reveals the edit.

The sweep used the same public CLI with each following source edit. “Clean”
means the stated observation was retained, not that every facet is a
compiler-verified compatibility result.

| Child ID | Site / shape tested | Observed result | Expected result |
|---|---|---|---|
| R1-F1.1 | Top-level constant: initializer `1 → 2`, type `u8 → u16`, and private → public, separately | Constant remains unchanged; same-line changes have no fallback range | Modified constant with applicable facets and retained change evidence |
| R1-F1.2 | Inherent associated constant: `impl S { pub const F: u8 = 1; }`, initializer edit | Associated constant unchanged; no fallback observation | Retain its modification or an explicit unsupported-region observation |
| R1-F1.3 | Trait associated constant with a changed default | Trait changes, constant remains unchanged | Constant's own change retained; trait uncertainty remains |
| R1-F1.4 | `macro_rules! m { () => { 1 } }`, expansion literal `1 → 2` | Macro unchanged; no unassigned range or macro limit | Modified macro/structural observation and macro uncertainty |
| R1-F1.5 | Multiline version of the same macro | Macro unchanged; edited body line survives as unassigned, but no macro limit | Retain macro change and its uncertainty |
| R1-F1.6 | Named struct field: type edit and visibility edit, separately; also multiline field layout | Parent changes, field remains unchanged | Field modification and supported signature/visibility facets |
| R1-F1.7 | Named union field: type edit | Parent changes, field remains unchanged | Field modification retained |
| R1-F1.8 | Enum variant: discriminant edit and tuple payload type edit, separately | Enum changes, variant remains unchanged | Variant modification retained |
| R1-F1.9 | `impl A for S { fn f() {} } → impl B for S { fn f() {} }`, with both traits declared | Every extracted declaration unchanged; no unassigned range or source limit | Preserve the changed implementation header and uncertainty |
| R1-F1.10 | Attached `#[inline] → #[inline(always)]` separated from its function by an ordinary explanatory comment | Function unchanged; attribute line becomes unassigned | Supported attribute change belongs to the function; comments must not detach it |
| R1-F1.11 | Functions, inherent methods, trait methods, associated types, static initializers, and type aliases | Clean: ordinary body/type/signature edits are modified | Preserve these results |
| R1-F1.12 | Struct/union/enum/trait/module parents and tuple structs | Clean: their changed bodies are retained | Preserve these results without hiding child changes |
| R1-F1.13 | Changed `pub use` with no extracted declaration | Clean: old/new lines are unassigned | Preserve this fallback |
| R1-F1.14 | Downstream changed-item classification, `effects`, and `side_limits`, using the constant-reader fixture | Item omitted from changed set, so effects and source limits disappear | Do not use an incomplete span to establish “unchanged” |

**Recommended repair:** expose full Rust declaration ranges through the
captured Tree Hugger interface and use those ranges for comparison. Attach
attributes/docs across intervening ordinary comments. Preserve changed text
outside those ranges before converting it to report line ranges, including
an implementation header sharing a line with a method. An explicit
file-level observation and limit is sufficient where extraction cannot
describe a construct; a new complete Rust semantic model is unnecessary.
Add public-API cases for every failing row above and review the affected
span/comment contracts in the same repair.

### R1-F2 (high): Attribute normalization erases meaningful literal changes

**Authority — spec:** declarations must report modifications with separate
attribute/documentation flags when supported. Plan rule 11 additionally
requires that “a change confined to other declaration text still marks it
modified.” The attributes are present in the captured facts in this case.

**Defect class:** whitespace normalization is applied inside source literals,
and normalized equality can override an actual declaration-text difference.

In the `change-detection` package,
[`describe`](../../change-detection/lib/src/source/compare.rs:336)
normalizes the entire attribute string with `split_whitespace`. For example,
change this valid documentation attribute:

```rust
#[doc = "first

second"]
pub fn f() {}
```

to `#[doc = "first second"]`. The report says the function is `unchanged`,
all facets are false, and there is no changed range. The documentation has
lost a paragraph break. This case has a full function span, so fixing
R1-F1 alone will not fix it.

| Child ID | Site / shape tested | Observed result | Expected result |
|---|---|---|---|
| R1-F2.1 | Function attribute: paragraph break inside `#[doc]` replaced by a space | Unchanged; attribute/documentation flags false | Modified with the supported attribute or documentation change |
| R1-F2.2 | Same edit on a `#[test]` function | Unchanged declaration; `test_changes` empty | Modified declaration and test candidate |
| R1-F2.3 | Downstream changed-item classification, ranges, and effects for that edit | Changed set is empty; no ranges or effects are considered | Attribute comparison must not erase the change before those decisions |
| R1-F2.4 | Ordinary `#[allow(dead_code)] → #[allow(unused)]` | Clean: attributes true, declaration modified | Preserve |
| R1-F2.5 | Equivalent paragraph edit using `///` documentation | Clean: documentation true, declaration modified | Preserve |
| R1-F2.6 | Function body string `"a  b" → "a b"` | Clean: body true | Preserve literal contents |
| R1-F2.7 | Header comparison: static string initializer whitespace; ordinary function type edit | Clean: modified via raw-header fallback or signature flag | Preserve the fallback while avoiding literal normalization |
| R1-F2.8 | Visibility comparison: private → public | Clean: visibility true | Preserve |

**Recommended repair:** compare attribute text without collapsing literal
contents. Keep a final raw-text fallback so a supported declaration whose
captured text differs cannot be declared unchanged merely because every
normalized facet compares equal. This needs no new tokenizer or escaping
layer. Test the production declaration and test-change results through
`analyze`, rather than only the normalization helper.

### R1-F3 (high): Rust module discovery bypasses the shared parse cache

**Authority — spec, Library/CLI boundaries:** “share captured repository
facts and parse each distinct content once per report.” This is a concrete
work-sharing requirement for normal source comparisons.

**Defect class:** a production reader calls extraction directly while the
comparison uses a separate request cache; the cache-sharing test exercises
a method compiled only for tests.

The `change-detection` package's
[`CargoSide::rust_context`](../../change-detection/lib/src/cargo.rs:288)
passes the free `source::module_declarations` function into the module walk.
That [`function`](../../change-detection/lib/src/source.rs:99) calls
`FileFacts::analyze` directly. The cached `RustCache::module_declarations`
method is behind `#[cfg(test)]`. Later, declaration comparison parses the
same contents through `RustCache::facts`.

For a package containing only `src/lib.rs`, a normal body edit supplies two
distinct texts. The production call trace performs four extractions: old
module discovery, new module discovery, then both texts again for declaration
comparison. With unchanged module files, each side's separate walk also
repeats extraction of identical content. A source shared by multiple targets
is revisited per target. The cached module-map avoids repeating a package's
whole walk for every changed file; it does not share the underlying parses.

| Child ID | Site / shape tested or invariant checked | Observed result | Expected result |
|---|---|---|---|
| R1-F3.1 | Old-side module walk for a changed library root | Direct uncached extraction | One shared parse per distinct text |
| R1-F3.2 | New-side walk of the other captured root text | Separate uncached extraction | Reuse its facts when comparing declarations |
| R1-F3.3 | Identical module contents on both sides; source shared by lib/integration targets | Walk invokes extraction again per side/target | Reuse content facts; keep target/module context separate |
| R1-F3.4 | Declaration comparison | Clean locally: uses request `RustCache`, but repeats the walks' work | Same cache must serve both readers |
| R1-F3.5 | `source_identical_bytes_are_parsed_once_and_output_is_stable` | Tests cached comparison and test-only module method; does not call production Cargo walk | Assert the public analysis pipeline's extraction count |
| R1-F3.6 | Configuration/Cargo parsing and documentation parsing | Clean by code invariant: join shares one `ParseCache`; documentation has one content-digest cache across sides | Preserve these sharing boundaries |

The reproduction was an ordinary body edit through the shipped CLI;
extraction multiplicity above follows the named call sites, not a profiler
sample. **Recommended repair:** make the cached module-fact reader available
to production and pass the existing request cache into Cargo context
discovery. Add a test-only extraction counter around the real public
pipeline. A new cache or parallel execution system is unnecessary.

### R1-F4 (medium): Cargo validation failures become authoritative empty or missing facts

**Authority — defect:** in the `change-detection` package,
[`features`](../../change-detection/lib/src/cargo/deps.rs:409) turns invalid
feature lists into `Vec::new()`, and
[`read_rows`](../../change-detection/lib/src/cargo/lock.rs:113) drops invalid
lock records before ordinary set comparison. For a malformed manifest or
lockfile being edited, the public report consequently hides a feature
change or claims that a package was removed. The spec requires explicit
incomplete-analysis reasons and dependency descriptions retaining feature
selection; its agreed input matrix forbids reading invalid collections as
empty. The unusual malformed-input condition makes this medium priority.

**Defect class:** validation diagnostics survive, but validation state is
discarded before later equality and absence decisions.

Two minimal reproductions through `change --json`:

1. Start with `serde = { version = "1", features = [] }`, then replace
   `[]` with `123` or `[123]`. The diagnostic is located correctly, but
   `dependency_changes` is empty. Replacing it with `["derive", 123]`
   publishes `["derive"]` as the effective feature list without expressing
   that it is incomplete.
2. Start with a valid version-4 `Cargo.lock` containing one `serde` package.
   Change its `version = "1.0.0"` to `version = 1`, or replace the package
   list with `package = [1]`. The report says `serde` was **removed**, with
   no `lock_resolution_unestablished` limit. Reversing the malformed and
   valid sides produces a false **addition**.

The control feature addition (`[] → ["derive"]`) produces the expected
dependency modification. The valid lock control remains unchanged; explicit
`package = []` correctly means removal. Invalidity must remain distinguishable
from those valid results even though a diagnostic is also present.

| Child ID | Site / shape tested | Observed result | Expected result |
|---|---|---|---|
| R1-F4.1 | Ordinary normal/dev/build dependencies and target-conditioned normal dependency: whole `features = 123` | Located diagnostic; invalid list equals empty; no dependency change | Preserve unknown feature state through comparison |
| R1-F4.2 | Workspace dependency definition | Same collapse to empty | Preserve unknown state |
| R1-F4.3 | Inherited dependency: invalid member features, then invalid workspace-definition features | Known inherited subset treated as the effective complete list; empty case hides change | Propagate uncertainty through feature union and final dependency records |
| R1-F4.4 | Feature validator: absent, `[]`, wrong scalar/string/table, mixed elements, all invalid elements | Absent/empty follow Cargo defaults; invalid whole/all become empty; mixed becomes a complete-looking subset | Keep valid default cases; invalid cases must not assert a known list |
| R1-F4.5 | `changed_fields` / `compare_manifests` consuming those projected lists | Equal empty/subset facts suppress the record or misdescribe the new selection | Compare validity as well as known values |
| R1-F4.6 | Lock package list: wrong whole field, absent list without legacy root | Clean: no inferred lock changes; unestablished limit | Preserve |
| R1-F4.7 | Lock package list: wrong element/all-invalid list | False removal; invalid element diagnosed, no completeness limit | Do not infer absence from unreadable records |
| R1-F4.8 | Lock mixed valid/invalid elements | Valid control row retained; invalidity not carried to the set comparison | Keep valid rows without treating missing rows as proven absent |
| R1-F4.9 | Lock record name: absent, empty, wrong type | False removal in every invalid case | Retain uncertainty instead of an absence claim |
| R1-F4.10 | Lock record version: absent, empty, wrong type | False removal in every invalid case | Retain uncertainty |
| R1-F4.11 | Lock record source: empty/wrong type; separately absent | Invalid cases falsely remove row; absent correctly describes a local package | Preserve absent-source meaning; retain invalid-source uncertainty |
| R1-F4.12 | Lock pairing, added/removed decisions, and old malformed side | Dropped rows enter ordinary set/pair matching; old malformed side gives false addition | Guard each inference that depends on a complete side/group |
| R1-F4.13 | Workspace `members` and `exclude`, using the same list validator | Clean: unknown members produce membership limit; invalid exclusion does not override independently valid literal membership | Preserve validated independent ownership |
| R1-F4.14 | Target `required-features` and declared `source-inputs`, using that validator | Clean for this class: located diagnostics; no complete feature-list fact is published; invalid source-input elements cannot create a relationship | Preserve diagnostics and independently valid candidates |
| R1-F4.15 | Target table arrays and optional/default-feature booleans | Clean by code invariant: invalid target-list state feeds target limits; invalid booleans retain `unestablished` | Preserve validation state |

The field-shape sweep included absent, empty, wrong whole-field types, mixed
elements, and all-invalid elements. Name/version/source also covered their
absent and empty states as described above. TOML has no null literal; null
text is rejected by the TOML loader rather than becoming an optional field.
The existing public loader matrix covers duplicate keys, invalid/trailing
content, YAML tags/key types/second documents, and Markdown fence offsets.
The new-loader smell search found no `#[serde(default)]`; the load-bearing
losses are the projections above, not the strict loaders themselves.

**Recommended repair:** make an indeterminate feature selection explicit
(for example, omit the list when invalid rather than emitting `[]`, with a
corresponding schema/doc update). Carry partial-read state out of lock-row
validation and suppress additions/removals/version pairings whose proof
depends on unreadable rows being absent. Retain independently sound rows
and other analyzer results. Add public-result assertions to the existing
matrix: a located error alone does not verify the dependency decision.

### R1-F5 (low): Published caller-skill links do not resolve after installation

**Authority — defect:** the new caller skill tells agents in other
repositories to open its bundled topic pages, but its published navigation
points to files that are not present relative to the installation. The
spec's documentation/skill delivery includes a usable caller skill.

In the `change-detection` package,
[`SKILL.md`](../../change-detection/docs/use-skills/use-change-detection/SKILL.md:25)
links to `cli.md`, `overview.md`, and `report.md`. Publication through
[`_publish_use_skills`](../../just/skills.just:20) composes those links into
repository-root paths. The installed skill instead contains, for example:

```text
[cli.md](change-detection/docs/use-skills/use-change-detection/cli.md)
```

Relative to `~/.claude/skills/use-change-detection/SKILL.md`, that destination
does not exist; the actual file is its sibling `cli.md`. All three main-page
links are broken. The installed CLI page has five broken local targets,
overview has seven, and report has three, including the unbundled JSON
schema. External web links were excluded from that filesystem check.

**Recommended repair:** make the installed bundle's navigation resolve from
its destination and include any referenced contract it needs. The smallest
area-local repair may use explicit sibling-filename instructions and
self-contained transcluded guidance rather than changing composition for
every package. Verify the published directory from outside the monorepo.
The implementation correctly recorded this defect; recording it does not
make the shipped caller workflow functional or require author approval.

## Implementation decisions (informational)

The following inventories both agents' decision extracts, the complete
`decisions_for_review` list, and additional choices/deferred work in the
implementation record. None merits interrupting the author. Choices needing
repair have a concrete recommendation in the findings above.

| Decision or omitted work | Review assessment |
|---|---|
| File-level `unassigned_ranges`, `bytes_only` with an empty key, per-file analysis labels, tri-state Cargo booleans, `declared_fields`, one tagged dependency array, `via` hops, optional span ends, bare hex digests, closed report objects | Reasonable initial schema choices. Keep; their existence alone does not require approval of an unreleased API. R1-F4 corrects lost invalid-list state within the intended contract. |
| Exclude home-directory cross-check reports from the savings sample because they lacked saved plans/comparison inputs | Keep: those reports could not answer what execution remained after reuse. Including them still leaves zero usable plans. |
| Use `insufficient-data`, omit analysis-proxy timing and safety replay, and stop before planner integration | Already authorized by the author's decision. The recorded sample has zero usable plans and zero usable passing-report sets bound to them. A later study and automatic selection belong to another spec. |
| Do not retrieve R2 reports or load a credential without a usable plan carrying report descriptors | Keep; read-only access was optional and would not repair the missing plan inputs. |
| Scope Phase 1 checks to its documentation changes instead of unrelated uncommitted work; use `ci-planner select` and manually listed phase paths because the old calculator was gone | Keep. Later package gates are recorded, and the review reran this area's L1 suite. No author decision remains. |
| Separate strict YAML loaders for configuration and Markdown frontmatter | Accept this bounded plan departure: each distinct loader has its own public-result document-shape tests. Consolidation is optional and does not justify another abstraction/fix finding. |
| Name test-input destinations as `<target>::<test>` or target alone, distinguished by `reference_scope`; retain transclusions in evidence and `via` | Keep: sufficient to distinguish the supported destination shapes. |
| Withhold a changed path's supplied test-input records if any reference is invalid; preserve other paths; leave the source-path eligibility rule to the producer | Keep: conservative advisory behavior with an explicit incomplete-facts reason. Internal prompt exclusions remain applied. |
| Use the last hop's condition and a deterministic chosen route/declaration for an indirect Cargo effect | Keep: these are declared possibilities with a connecting path, not an evaluated active-feature graph. |
| Required analyzer read failures downgrade to partial and remove `comparison_id` | Keep: follows the capture/reproducibility contract. |
| Fixed suffix list for unsupported-language versus unsupported-format reasons; no detailed analysis for final bytes unchanged on disk | Keep: sufficient for explicit file-level limits; does not establish broader language support. |
| Pretty JSON and an explicit Clap conflict check across `repo` | Keep: output formatting and argument-validation implementation choices. |
| Separate conceptual `docs/overview.md` from field-reference `report.md` | Keep: clearer organization with linked topic pages. |
| Do not advance analyzer version between unreleased implementation phases | No author review needed. There is no released compatibility or shared-cache migration here. Repairs should follow the package's analyzer-version policy when changing report semantics. |
| Invalid whole dependency feature lists become empty because the schema lacks an unknown-list state | Do not keep the behavior; R1-F4 supplies an ordinary unblocked repair. A schema limitation cannot establish a known empty value. |
| Treat unfamiliar edition spellings as unknown without an edition diagnostic | Keep for advisory analysis of future editions; known edition-dependent behavior already uses the unknown state. No compiler-validity guarantee is required. |
| Neutral captured-source Tree Hugger API, separate attribute/doc spans, and per-distinct-blob digest work | Keep: avoids live-checkout reads and raw-value serialization. R1-F1 repairs incomplete captured spans; R1-F3 repairs production parse reuse. |
| Keep formatting changed by another process; do not run `cargo fmt` | Repository rules already decide this; no author review item. |
| Leave shared publication-link defect unfixed | R1-F5 requests the smallest repair to this area's installed caller workflow. No decision to redesign all publishers is required. |
| Do not rerun unchanged Tree Hugger gates in Phase 3 or unrelated Rust planner/evidence suites | Keep the recorded scoped verification. The feature introduces no scheduler/verifier integration; inspected advisory code has no such calls. |
| Do not publish local Windows evidence while publication is paused and the tested tree is uncommitted; leave scheduled hosted proof to CI | Repository policy already decides this. It is not a readiness finding or human review item. |
| Do not repair the accidentally selected `repo-deps` archive-test timeout in this feature | The named `slow_` test is outside L1 and outside the requested verification scope; it does not make the recorded 372-test L1 run slow. No slow L1 test was found in this feature's recorded or fresh runs. |

## Implementation-record correction

Corrected the implementation log's summary table, which still said local
Phase 3 checks were pending despite the final results recorded later in the
same log. The dated note distinguishes freshly verified L1/schema/tier
results from the implementer's earlier evidence. Hosted CI remains pending.
This factual correction is not a finding or an author-review item. The spec
body was not changed; only its requested `review_iterations` value was set
to `1`.
