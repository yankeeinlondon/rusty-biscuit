---
$schema: feature-review.yaml
ready: false
findings:
  - 'R9-F1 (high): Finding Cargo placements runs full Rust analysis on unchanged source'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-29T01:59:47-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-9.md
previous: 2026-10-26-change-detection/review-8.md
next: 2026-10-26-change-detection/review-10.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: codex/gpt-6.2-sol
---

# Review 9 of Change Detection

Change Detection needs one performance repair before production. The review 8
repairs preserve Rust forwarding evidence, Cargo placements, and stable test
identities. The expanded placement walk also runs detailed Rust analysis on
unchanged source throughout the repository. A committed comparison of a
Change Detection fix took 115.95 seconds with the current macOS debug binary
and 10.07 seconds with the previous debug binary. No author decision is needed.

## Previous Finding Verification

I checked all 45 child rows from the review 8 repair ledger against the
implementation and test assertions. The current Change Detection run, focused
Tree Hugger run, and staged CLI controls verify the outcomes below. The last
earlier carried finding, the inherited Cargo diagnostic location from review 5,
was verified fixed in review 7. Reviews 1–8 contain no Human rulings. The
spec's decisions to read captured manifests and finish with advisory reporting
still apply. [Review 8](review-8.md), [repair ledger](log.md#finding-ledger-7),
[review 7 verification](review-7.md#previous-finding-verification), [spec decisions](spec.md)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R8-F1 — Rust re-exports lose their evidence in the report | R8-F1.1–.19 | **verified fixed** | **.1–.4** Named, aliased, restricted, nested, grouped, `self`, wildcard, and namespace edits retain their exact old and new forward evidence. **.5–.9** Item, ancestor, and file conditions produce located limits, a changed declaration reaches its unchanged alias and ordinary call, JSON and plain output expose forwarding, and private, local, macro, and broken syntax controls preserve their boundaries. **.10–.14** Rooted paths and comments preserve the written evidence and confidence, the Rust 2015 ambiguity remains advisory, target conditions and a changed enum variant reach their aliases, and repeated leaves and malformed siblings keep the correct sites. **.15–.19** The previous cache revision is rejected, `pub(in self)` remains private, damaged statements with comments show uncertainty, and both provenance goldens pass. [Public forwarding cases](../../change-detection/lib/tests/l1/reexports.rs), [CLI control](../../change-detection/cli/tests/l1/loaders.rs#L534), [Tree Hugger extraction cases](../../tree-hugger/lib/tests/l1/symbols_reexports_rust.rs), [cache case](../../tree-hugger/cli/tests/symbols/cache_upgrade.rs), [provenance goldens](../../tree-hugger/cli/tests/fixtures/golden/) | None. |
| R8-F2 — Rust module walks omit statically resolved placements | R8-F2.1–.15 | **verified fixed** | **.1–.4, .11** All five literal directory compositions, a conventional ancestor before a literal override, an independent alias, and a changed alias retain the expected paths, roles, conditions and old/new test identities. **.5–.8** Cross-package imports and explicit roots retain their consuming targets, ownerless source stays ownerless, and default, explicit, gated and shared build routes have the expected roles and limits. **.9–.10** Conventional and literal controls keep their paths, and conditional, escaped, ambiguous and circular routes keep their limits. **.12–.15** Same-name packages, manifest-scoped uncertainty, unreadable alternate files, shared content parses and build-descendant forwarding confidence retain the asserted outcomes. [Placement cases](../../change-detection/lib/tests/l1/test_identities.rs), [capture cases](../../tree-hugger/lib/tests/l1/captured_rust.rs), [public parse counter](../../change-detection/lib/tests/l1/parse_sharing.rs#L101) | All placement instances pass. R9-F1 concerns the cost of the expanded walk. |
| R8-F3 — Raw identifier spelling can change a Rust test identity | R8-F3.1–.11 | **verified fixed** | **.1–.4** Conventional and literal filename lookup, inherited and local scopes, optional raw prefixes and reserved raw names preserve candidate identity and written declaration evidence. **.5–.6** Raw test and cfg attributes preserve eligibility, roles, and limits, including file and inline gates and the compound-predicate controls. **.7–.10** Unresolved hints keep their written declaration origin, raw include keeps its generated-code limit, forwarding preserves the binding and written evidence, and alternate aliases contribute both roles to one identity. **.11** Composed and decomposed Unicode spellings pair as one candidate while the declaration keeps its spelling. [Identity cases](../../change-detection/lib/tests/l1/test_identities.rs), [declaration and limit cases](../../change-detection/lib/tests/l1/declaration_spans.rs), [forwarding cases](../../change-detection/lib/tests/l1/reexports.rs#L260), [captured flags](../../tree-hugger/lib/tests/l1/captured_rust.rs) | None. |

## Verification and spec coverage

On macOS, `just test` in `change-detection/` passed 772 Level 1 cases in
16.387 seconds of nextest time with zero skips and zero cases at or above
five seconds. The longest case took 1.174 seconds. A focused nextest run
passed 49 Tree Hugger library and CLI cases in 2.354 seconds, including
forward extraction, captured Rust syntax, the cache upgrade and both
provenance goldens. The longest selected case took 1.687 seconds. I checked
the saved full Tree Hugger run's report for 5,838 passing tests, zero skips,
and a maximum of 2.158 seconds. Both test areas use declared targets and have
zero stranded cases in the repair's tier-coverage output. The performance
measurements below exercise a separate command on the monorepo.
[Change Detection library target](../../change-detection/lib/Cargo.toml#L56),
[Change Detection CLI target](../../change-detection/cli/Cargo.toml#L34),
[Tree Hugger targets](../../tree-hugger/lib/Cargo.toml#L57),
[recorded gates](log.md#completion-report-7)

| User-facing requirement | Verification level | Evidence and result |
|---|---|---|
| Worktree, staged and direct commit comparisons with captured bytes | Level 1 public Git fixtures and CLI tests | Staged/disk differences, undone staged edits, unborn and conflicted repositories, unreadable objects, partial/failed outcomes and clean/dirty equivalence pass. [Capture tests](../../change-detection/lib/tests/l1/capture.rs), [mode and exit tests](../../change-detection/cli/tests/l1/cli.rs) |
| Lossless paths, changes, unique renames and entry metadata | Level 1 captured Git fixtures | Tests preserve non-UTF-8 Git paths, independent analyses after a rename, mode changes, symlinks, gitlinks and ambiguous additions or deletions. [Capture tests](../../change-detection/lib/tests/l1/capture.rs), [rename cases](../../change-detection/lib/tests/l1/rename_routing.rs) |
| Structural config comparison, source locator redaction and diagnostics | Level 1 public loader matrix and JSON/plain CLI | Literal key paths, scalar types, array order, location, malformed data and redaction controls pass. [Loader cases](../../change-detection/lib/tests/l1/robustness.rs), [CLI controls](../../change-detection/cli/tests/l1/loaders.rs) |
| Cargo ownership, manifest dependencies, lockfile resolution and downstream paths | Level 1 public staged and committed fixtures | Membership, uncertainty, removed edges, reverse dependency paths, cycles and conditional declarations pass. [Cargo identity](../../change-detection/lib/tests/l1/cargo_identity.rs), [dependency and route cases](../../change-detection/lib/tests/l1/analysis.rs), [unreadable manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs) |
| Rust declarations, roles, changed ranges, forwarding, test identity and limits | Level 1 public source comparisons, extraction tests and staged CLI probes | The prior cases preserve declaration facets, possible effects, scoped identities, macro and generated-code limits, and test and production roles. The repository CLI probe exposes the amount of extraction work described in R9-F1. [Rust analysis cases](../../change-detection/lib/tests/l1/analysis.rs), [declaration spans](../../change-detection/lib/tests/l1/declaration_spans.rs), [forwarding cases](../../change-detection/lib/tests/l1/reexports.rs) |
| Side-local documentation impact and unchanged Sniff behavior | Level 1 public captured documents and parity fixtures | Unchanged documents, removed declarations, malformed siblings, deleted inputs, changed manifests, and root-dependent interpretation pass. [Documentation impact fixtures](../../change-detection/lib/tests/l1/analysis.rs#L859), [root interpretation](../../change-detection/lib/tests/l1/root_interpretation.rs) |
| Advisory test-input relationships and unchanged planner and evidence decisions | Level 1 public fact binding, source-input fixtures and read-only capture | Covered and uncovered paths, declared relationships, embedded files, helpers, transclusion and prompt exclusions retain advisory evidence. The implementation has no call from the planner or evidence producer into advisory analysis. The savings study's recorded verdict of `insufficient-data` closed planner integration under the spec. [Fact binding](../../change-detection/lib/src/impact.rs#L197), [read-only capture tests](../../change-detection/lib/tests/l1/capture.rs), [study record](implementation-log.md#potential-savings-study-task-measure-potential-savings) |
| Versioned deterministic reports, diagnostics and CLI output | Level 1 schema validation, output, and exit-code fixtures | JSON and plain projections, schema, stable order and comparison identity pass. The command contract concerns streams and exit codes. It has no terminal-emulator or keyboard behavior requiring Level 2 or Level 3. [Report schema](../../change-detection/docs/change-report-v1.schema.json), [CLI tests](../../change-detection/cli/tests/l1/cli.rs) |

## Input Robustness Matrix

Invalid input in the supported loaders produces a file-scoped diagnostic with
the written location where the parser can establish it. An unreadable region
preserves uncertainty and independently established facts. Analysis executes
no repository code and publishes no passing evidence.

- **Native configuration loaders.** Positive controls establish equality
  despite reordered keys, literal dotted keys, and array order. JSON and YAML
  keep null and empty values as data. TOML has no null literal. The per-loader
  duplicate and trailing-content cases reject malformed documents. YAML
  also tests aliases, unsupported tags and keys, empty values and extra
  documents. TOML shares one parse between structure, manifests, and
  lockfiles. [Public loader cases](../../change-detection/lib/tests/l1/robustness.rs),
  [parse sharing](../../change-detection/lib/tests/l1/parse_sharing.rs)
- **Cargo field validators.** Defaults apply to omitted fields where Cargo
  defines them. An empty collection contributes zero candidates. Rejected
  whole values and mixed or all-invalid elements preserve uncertainty and
  independently valid siblings. Public cases cover inheritance, targets,
  conditional dependencies, lockfile source identity, and declared test-input
  eligibility. The unknown source of a lockfile package and the omitted local
  source have separate outcomes. [Shared validators](../../change-detection/lib/src/cargo/shape.rs),
  [manifest regions](../../change-detection/lib/tests/l1/manifest_regions.rs),
  [targets](../../change-detection/lib/tests/l1/target_discovery.rs),
  [CLI loader wiring](../../change-detection/cli/tests/l1/loaders.rs)
- **Markdown frontmatter.** Public tests cover the separate fence and YAML
  payload loader, duplicate keys, trailing content, extra documents and
  location offsets. Omitted `blast_radius` has no declaration. An empty list
  contributes zero paths. Bare and explicit YAML null, wrong types, empty
  strings and bad elements are diagnosed. Valid entries still match and
  `kind` classifies the document. [Frontmatter reader](../../change-detection/lib/src/documentation/frontmatter.rs),
  [public cases](../../change-detection/lib/tests/l1/robustness.rs)

I checked Serde defaults, optional values, filtered collections, and
discarded parse errors at those boundaries. The review 8 Rust syntax changes
use separate gates, spans and confidence checks in the source tests.

## Unblocked Findings

### R9-F1 (high): Finding Cargo placements runs full Rust analysis on unchanged source

**Authority — spec, Library, CLI, and planner boundaries.** “Read only
requested domains” applies to the analysis of captured inputs. Plan rule 11
uses literal module declarations to locate changed tests and confines
declaration observations to Rust files in the changed file set. Run
`change repo --base 75c6281ee^ --head 75c6281ee --json` in this repository.
The comparison reports 18 changed files, including 13 Rust files in Change
Detection, and takes 115.95 seconds with analyzer version 4. Analyzer version
3 took 10.07 seconds for the same revisions. The process's peak memory
footprint reported by macOS `time -l` rose from 530 MiB to 1,783 MiB. A second
version 4 run took 114.07 seconds and produced byte-identical JSON. These
measurements used debug binaries and establish a regression for the
development command. [Spec boundary](spec.md#library-cli-and-planner-boundaries),
[plan rules 10–11](plan.md#necessary-rules)

The defect class is computing and retaining detailed source facts when a
reader needs only literal module placement. Change Detection walks all
ordinary target roots and build-script roots on the first changed Rust row.
Every root and reachable child asks `RustCache::module_declarations` for
literal imports. That method fills the same cache entry used for changed
declaration comparisons. Tree Hugger runs its declaration, occurrence,
semantic, documentation, re-export and flag queries for the unchanged files
too. The one-parse guarantee holds, while the cached results include work
outside the module-placement question and stay resident for the whole
report. [Cargo placement index](../../change-detection/lib/src/cargo.rs#L398),
[root and child reader](../../change-detection/lib/src/cargo/targets.rs#L254),
[Change Detection cache](../../change-detection/lib/src/source.rs#L62),
[Tree Hugger capture](../../tree-hugger/lib/src/file/captured.rs#L159)

I isolated the readers in staged copies of the shared-helper fixture. Each
comparison edits the same `focus/src/lib.rs` function and test, and changes
only the placement of three unchanged Rust files between variants. The
unchanged sources come from the Change Detection loader fixtures and CLI
renderer and the Tree Hugger parsed-file implementation. The configuration
control edits one JSON scalar instead. Timings include launching the CLI,
capture, analysis, and writing the report. They show which readers trigger
the additional work. [Shared-helper fixture](../../change-detection/lib/tests/l1/parse_sharing.rs#L101)

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R9-F1.1 | Ordinary Cargo target and its module descendants | Put the three files below an independent library's module root and stage the `focus` edit. | The same two declarations and one `focus` placement are returned. Runtime rises from 29 ms to 261 ms between versions 3 and 4. The unrelated tree runs detailed extraction through the placement reader. | Walk enough captured syntax to find literal routes and their gates. Reserve full extraction for content with a declaration comparison. |
| R9-F1.2 | Cargo build-script root and its module descendants | Move the same three unchanged sources under the independent package's default build script. | The same `focus` result takes 30 ms in version 3 and 260 ms in version 4. The shared module walker sends the build tree through detailed extraction too. | Find build-script participation using the same lightweight syntax and preserve the build-script limits on reached changes. |
| R9-F1.3 | Shared cache across old/new snapshots, target roots and files | Compare the existing public fixture where one app root is both a build script and an ordinary test target that reaches another package's shared source. | The public counter confirms four distinct texts enter full extraction, including both unchanged roots. The report correctly keeps both consuming targets and the build limit. | Keep one syntax parse per distinct text and full facts only for the two changed texts. Preserve the side-local effects, roles and limits. |
| R9-F1.4 | Detailed Rust comparison and ordinary placement controls | Stage the same Rust edit with a small independent package, then give that package a literal import of the changed source from its test target. | Clean. The small comparison takes 24 ms in both versions. Version 4 also finds `other`'s `share` target at `support` in the import variant in 25 ms. The edit needs detailed facts and the cross-package placement is real. | Preserve full analysis of the edited declarations and discovery of cross-package imports. |
| R9-F1.5 | Analysis entry point and independent loaders | Stage only a JSON scalar with the independent library tree still present. | Clean. Both versions take 17 ms and report zero Rust declarations. The Rust placement index is lazy. Configuration, Cargo TOML, and documentation have their own content readers. | Keep the Rust index lazy and leave the independent loaders' behavior intact. |

Reuse the existing captured Rust tree for two levels of work. Let the walk
read literal module declarations and the gates needed to place them. Run
detailed extraction for changed Rust contents, sharing their syntax parse
with placement when the walk reaches them. Keep the all-root search so the
fixed cross-package and build-script cases continue to work. Extend the
existing public parse-count fixture to distinguish syntax parsing from full
analysis and assert which contents reach each. Recheck the same committed
comparison to verify the actual command recovers. This needs no new wire
fields or repository cache. [Public parse counter](../../change-detection/lib/tests/l1/parse_sharing.rs),
[Rust dispatch](../../change-detection/lib/src/lib.rs#L268)

## Blocked Findings

None. The existing captured syntax and report contract support the repair.

## Recurrence

R9-F1 is a newly found sibling of review 1's R1-F3, which found redundant
Rust extraction at the module-discovery boundary. The earlier repair
removed repeated extraction of identical bytes. Its checks covered sharing
between the sides, target roots, and changed declaration comparison. They
counted the full queries required by the then-local walk and missed the
distinction between looking up module routes and extracting declaration
facts. The review 8 placement repair widened that reader to every ordinary
and build-script root. The ordinary-target, build-script, shared-cache,
changed-source and independent-loader checks above cover the expanded
boundary. [Review 1 parse-sharing finding](review-1.md#r1-f3-high-rust-module-discovery-bypasses-the-shared-parse-cache),
[review 8 placement finding](review-8.md#r8-f2-high-rust-module-walks-omit-statically-resolved-placements)
