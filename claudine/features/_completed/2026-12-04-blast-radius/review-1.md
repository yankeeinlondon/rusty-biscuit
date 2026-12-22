---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: high
      description: Slice allocation discards cases that fit the remaining budget
      result: fixed
    - id: R1-F2
      priority: high
      description: Symbol queries still enumerate and hash source files instead of querying a symbol index
      result: fixed
    - id: R1-F3
      priority: high
      description: The specified document-root option is rejected
      result: fixed
    - id: R1-F4
      priority: high
      description: File-read witnesses put consumer tests under the reader's package
      result: fixed
    - id: R1-F5
      priority: high
      description: Declared module impact omits declarations in separate Rust module files
      result: fixed
    - id: R1-F6
      priority: high
      description: Proven consumers disappear when their tests cannot be narrowed
      result: fixed
human-review: true
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-17T22:17:28-08:00"
spec: 2026-12-04-blast-radius/spec.md
implemented: true
description: "A **feature** review of `2026-12-04-blast-radius/spec.md`"
feature: 2026-12-04-blast-radius/review-1.md
next: 2026-12-04-blast-radius/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-17T22:30:11-08:00"
human-review-items:
    - "The symbol index is published in the cache's existing database layout, not the planned layout 2 (R1-F2). Confirm that layout 2 can stay planned."
---

# Review 1: repository blast radius

The feature is **not production ready**. Six findings remain. The report can omit
affected documentation and consumers, and its built-test selection can omit tests
that the available evidence and budget should select. The specified symbol-index
backend is also absent. Every finding has a recommended repair within the approved
contract; none waits for a human decision.

This is the first implementation review, so there are no previous findings to
close or carry forward. Reviewed the spec, its implementation plan, the complete
implementation log, the implementation commits and current uncommitted changes,
and the relevant code, tests, documentation, and skills. Existing worktree edits
were retained. The spec was not edited.

## Findings

### R1-F1 — Slice allocation discards cases that fit the remaining budget

**Authority: spec**, author ruling 13: “with 130 reached tests in each of two
areas, 200 run and 60 are left for bracket 2” and “a parameterized test with 214
cases can contribute 200 exact names and leave 14.” The shipped selector instead
selects 130 and zero respectively. This is a realistic case explicitly chosen by
the author, rather than an additional protection inferred by this review.

**Class:** allocation treats an expanded source candidate as indivisible even
after it has obtained individually addressable runtime test names.

In the Claudine CLI package,
[allocate](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/cli/src/commands/blast_radius/slices.rs:608)
groups runtime cases by candidate rank and stops before a group that does not fit.
The exact-filter renderer already supports individual cases, so the restriction
buys no necessary execution guarantee. The tests
`a_family_over_the_cap_overflows_at_its_rank` and `two_areas_share_one_budget`
currently assert the wrong counts; both passed during this review.

Reproduction: use an isolated Cargo workspace with a changed function and an
`#[rstest::rstest]` test that calls it. Feed `select-tests` a copy of the frozen
real nextest listing, changing its package, directory, and runtime case names to
that workspace. The listing runner is a fixture; the report, matching, allocation,
and JSON output are the shipped command. No tests are executed by this check.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Family expansion and global allocation | One family, 214 listed cases, cap 200 | selected 0; overflow 214 | selected 200; overflow 14 |
| R1-F1.2 | Allocation across launch areas | Two families in two areas, 130 cases each | selected 130; overflow 130 | selected 200; overflow 60 |
| R1-F1.3 | Whole-binary expansion | A changed file embedded in a test-only constant, no narrowed caller, binary lists 214 cases | selected 0; overflow 214 | selected 200; overflow 14 |
| R1-F1.4 | Exact-name control | One exact test, cap 200 | selected 1 | selected 1; clean |
| R1-F1.5 | Overlap, identity, filter packing | Existing allocator tests for overlapping selectors, manifest/binary/name identity, and split filters | Tests pass; deduplication precedes allocation and packing follows it | Preserve these invariants; clean |

**Repair:** rank and deduplicate exact cases, take the first `limit` cases, and
record the rank at which the cut occurred. Keep deterministic ordering within an
expanded family. Update the two incorrect assertions and document that a family
or whole binary may be partially selected. No new execution mechanism is needed.

### R1-F2 — Symbol queries still enumerate and hash source files instead of querying a symbol index

**Authority: spec**, author ruling 14: “symbol queries are answered from a symbol
index, not a file walk,” and ruling 15: “a question about symbols is not answered
by walking and hashing files.” The plan's Phase 1 baseline and symbol-query rules
retain that requirement. The implementer explicitly records substituting per-file
cache queries because the prerequisite's production index was not delivered.

**Class:** a content-keyed file-analysis cache is used as the query backend for a
contract that requires a published, scope-level declaration index.

In the Darkmatter library,
[SymbolIndex::index](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/blast_radius/symbols.rs:336)
walks the selected directories, reads every source file, hashes its bytes, and
queries the stored analysis for that content. `StoredOnly` prevents analysis on
a miss; it does not prevent that walk or those reads. All three functions enter
this path through the shared
[serve](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/markdown/compose/expression/functions/blast_radius.rs:350)
adapter. The implementation log reports warm package calls at 1.3–2.6 seconds.
Those timings are implementation evidence, not a newly imposed deadline: the
failure is the explicitly prohibited work.

The sweep used the existing public expression-dispatch fixture, which supplies a
package, a sibling package in the same area, a temporary database, and a read
gate. The query, scope, warm-cache, memoization, and cold-editor tests all passed.
Their source-read observations and the shared implementation establish the work
being performed; none asserts a zero-source-walk contract.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F2.1 | `get_symbols` | Package query and path-glob query, including a warm cache | Directory enumeration and per-file content reads | Query declaration inventory; keep any required freshness work separate from advisory reads |
| R1-F2.2 | `find_symbol` | Same fixture, first-match query after `get_symbols` | Shares the memo in one request; a new request rebuilds the file-derived inventory | Same indexed backend; memoization remains useful |
| R1-F2.3 | `get_public_symbols` | Package and area scope | Walks the area and reads sources before filtering package names | Capped public-name query over stored declarations |
| R1-F2.4 | Editor `StoredOnly` path | Cold query, refresh, then a fresh query context | No parsing on the request path, but source enumeration and hashing still occur | Serve published declarations without a source walk; background work fills the index |
| R1-F2.5 | Refresh publication and its readers | Inspection of `SymbolRefresh::run`, cache writes, and `SymbolReading.generation` | Rows are written file by file; the generation is a memo key, not a database snapshot selector | Plan rule 11 requires publication of a complete generation and serving the previous snapshot while refreshing |
| R1-F2.6 | Repeated calls and permissions | Existing memoization and denied-file controls | One computation per memo scope; denied source omitted and re-admitted on use | Preserve these behaviors; clean independently of backend choice |

**Repair:** wire these surfaces to the scope inventory and refresh/publication
boundary required by the decided index design. Preserve this spec's return and
suggestion behavior; this is not a request to adopt every proposed future query
field. Add work-counter evidence that warm advisory queries perform no source
walk, and verify that a reader cannot observe a half-published refresh. This is
the largest repair, but dropping the backend requirement would contradict an
explicit author decision. Completing the required backend is the recommended
path, so no new author ruling is necessary.

### R1-F3 — The specified document-root option is rejected

**Authority: spec**, “Finding documentation to review”: “The CLI accepts the same
list through repeated `--document-root` options.” A user following that contract
receives usage exit 2; only `--root` is declared.

**Class:** the public command-line spelling differs from the specified interface.

The Claudine CLI package's shared
[ReportArgs](/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/cli/src/commands/blast_radius/mod.rs:75)
declares `long = "root"`. Tested the shipped binary in the same isolated checkout
with a real `kit/docs` directory.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F3.1 | Report command | `blast-radius --base head --document-root kit/docs --json` | exit 2, unexpected argument | exit 0, report using the explicit roots |
| R1-F3.2 | Selection subcommand | Same root option after `select-tests` | Shared `ReportArgs` has no such flag | Accept the same report root option |
| R1-F3.3 | Existing short spelling | Repeated `--root` in parser tests | Values retained; tests pass | Resolution and repeated-list wiring are clean |
| R1-F3.4 | Empty-scan and conflict controls | `--no-documents`; explicit roots versus no scan | Empty list and conflict are tested | Retain these semantics with the specified spelling |

**Repair:** expose `--document-root` as the canonical option, update its tests,
help, completion expectations, docs, and caller skill. Keeping `--root` as an
alias is optional and cheap; it must not replace the specified spelling. No
public-format decision is needed because the author already chose the name.

### R1-F4 — File-read witnesses put consumer tests under the reader's package

**Authority: spec**, “Repository scope and inputs” requires retaining Cargo
package and target identity; “Choosing tests” distinguishes tests inside changed
packages from focused changed-input runs outside them. A changed embedded
template reaches an `app` test, but the report puts that test in a `kit` entry.
The built selector then loses it.

**Class:** a projection substitutes the file-reading declaration's package for
the package of a test reached through that declaration.

In the Darkmatter library's
[assemble](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/blast_radius/brackets.rs:118),
one entry key is computed from `read.package` before iterating `read.tests`.
Tree Hugger already supplies each test's actual package in `WitnessedTest.package`;
this projection does not use it. Later, the Claudine CLI's allocator correctly
matches suites against the entry's manifest directory, so it rejects the
misfiled `app` selector as `binary_not_listed` even when that suite is present.

Reproduction: `kit::render()` embeds `templates/message.txt`; `app::use_api()`
calls it, and `app`'s `tests::output` calls `use_api`. Change only the template.
The JSON entry has `package.name: kit` and a candidate with
`selector.package: app`. With the copied real nextest listing naming both
packages, `select-tests` selects the local `kit` integration test and reports
the reachable `app` test absent. No full `app` run covers the loss.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F4.1 | Shipped-embed reader projection | Changed text embedded by exported `kit::render`, reached by an `app` test | `app` candidate grouped under `kit` | Candidate under `app` with its manifest and launch area |
| R1-F4.2 | Transclusion reader projection | The embedded page statically includes the changed text with `::file` | Same wrong package, evidence kind `transclusion` | Preserve both chain and test package |
| R1-F4.3 | Runtime-read projection | Exported helper reads `Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/message.txt")` | Same wrong package; consumer is otherwise skipped for unchanged interface | Focused changed-input evidence under the actual consumer |
| R1-F4.4 | Direct test-read control | Consumer test directly embeds the changed file | Correct `app` changed-input entry in bracket 2 | Clean |
| R1-F4.5 | Same-package and whole-binary controls | Local test follows reader; target fallback has no narrowed test | Local package is preserved; existing helper and binary-lead tests pass | Clean; a binary lead belongs to its recorded target |
| R1-F4.6 | Built-list identity decision | Real-listing fixture contains `app` suite with `app/lib` as `cwd` | Misfiled selector becomes `binary_not_listed`; selected count omits it | Correctly grouped selector finds the suite |
| R1-F4.7 | Declaration-reference projection | Changed exported function directly reaches a consumer test | Existing cross-package and direct-CLI controls retain `app` | Clean; this path already uses the test package |

**Repair:** choose each reached test's entry using its actual package and
current placement. Put tests outside the changed-package set in the appropriate
focused changed-input/dependent entry, retaining their input evidence. Keep
whole-binary leads attached to their own target. Test the resulting report
through selection so identity loss cannot be hidden by a correct-looking filter.

### R1-F5 — Declared module impact omits declarations in separate Rust module files

**Authority: spec**, author ruling 4: “a name may be a module, meaning everything
declared in it,” repeated under “Finding documentation to review.” For ordinary
Rust `pub mod api;` plus `src/api.rs`, changing or removing a function in that
module does not flag documents declaring `blast-radius: [api]`.

**Class:** module containment and qualification are inferred only within one
source file, although the declared module owns declarations in other files.

In the Darkmatter library,
[NameView::covered](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/blast_radius/documents.rs:579)
requires the child's path to equal the module declaration's path. The file-form
lookup also builds only a single-file view. These restrictions work for inline
modules but exclude the usual separate-file Rust module layout.

Reproduction: keep `pub mod api;` unchanged in `kit/lib/src/lib.rs`; change
`pub fn run() -> u32 { 1 }` to return `2` in `kit/lib/src/api.rs`. Scan
`kit/docs/module.md` declaring `[api]` and `kit/docs/file_module.md` declaring
`[kit/lib/src/lib.rs#api]`. Neither appears in `documents`. A document naming
`kit/lib/src/api.rs#run` does appear, proving the change and scan are active.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F5.1 | Name-form module, current view | `api` with modified child in `api.rs` | Document omitted | Declared-symbol reason for child change |
| R1-F5.2 | File-form module | `kit/lib/src/lib.rs#api`, same child edit | Document omitted | Same module coverage as the name form |
| R1-F5.3 | Base-side module containment | Remove `api.rs`, retaining its base declaration and module header | Both module documents omitted | Preserve impact from the base-side child |
| R1-F5.4 | Module-qualified authored name and inferred code span | `api::run` in frontmatter and a code span | Missing-symbol diagnostic; no inferred lead | Recognize the unique declaration in that Rust module |
| R1-F5.5 | Inline-module control | Put `run` inside `pub mod api { ... }` in the declaring file | Both module forms flag their documents | Clean |
| R1-F5.6 | Direct child/path controls | `kit/lib/src/api.rs#run` and the child file path | Both flag the document, including removal | Clean |

**Repair:** use proven Rust module membership on the current and pinned-base
sides when expanding module entries and resolving qualified module names. Reuse
the existing resolver's module facts rather than guessing membership from
directory prefixes. Keep direct file-symbol entries identifying one declaration,
while expanding a module to its actual members. Add the separate-file controls
beside the existing inline-module test.

### R1-F6 — Proven consumers disappear when their tests cannot be narrowed

**Authority: spec**, “Choosing tests,” bracket 3: “A dependent with no trusted
selector is a manual selection item.” A consumer with a proven call to a changed
public function is omitted entirely when no source-level test path reaches that
call. Process-spawning tests are explicitly an expected limitation of static
selection, so this is a normal workflow case.

**Class:** an empty test-candidate list is mistaken for absence of an affected
consumer, after consumer-reference evidence has already been collected.

In the Darkmatter library,
[assemble](/home/build/wt/rusty-biscuit/feat-fix-sequence/darkmatter/lib/src/blast_radius/brackets.rs:204)
executes `continue` when the provider's interface changed but the consumer has
no candidates. Its comment says no consumer code uses the changed interface;
that does not follow from the condition. The consumer can have been added from
`seed.dependents`, independently of any reached test.

Reproduction: `app::used()` calls `kit::api()`, and `app` has an integration
test that launches a process rather than calling `used`. Change `api`'s public
signature without editing `app`. The report shows `kit`'s changed interface and
full run, but no bracket 3 row for `app`.

| Instance | Site | Shape tested | Observed | Expected |
| --- | --- | --- | --- | --- |
| R1-F6.1 | Empty-candidate dependent decision | Public signature changes; surviving production call; process-spawning test | Consumer omitted | `needs_review` manual-selection entry |
| R1-F6.2 | Same decision, removed export | Remove `api`; production call survives | Consumer omitted | Retain base/current dangling-use evidence for manual selection |
| R1-F6.3 | Same decision, alias redirection | Redirect `pub use api as exposed` to `other`; consumer calls `exposed` | Consumer omitted | Retain affected consumer for manual selection |
| R1-F6.4 | Trusted-selector control | Consumer unit test statically calls its wrapper | Proposed consumer test | Clean |
| R1-F6.5 | Unplaced-selector control | Direct consumer test in a custom-harness target | `needs_review`, `no_trusted_selector` | Clean |
| R1-F6.6 | Existing suppression decisions | Consumer already fully tested; provider interface unchanged | Explicit covered/unchanged paths remain distinct | Preserve those exclusions; they do not justify dropping R1-F6.1–3 |

**Repair:** retain whether a consumer has an affected source use separately from
whether a test selector was found. Emit a manual-selection entry when an affected
use has no trusted test selector. Do not request a full dependent run or invent a
test-name heuristic. Keep a truly unused dependency distinct from a proven use
whose tests could not be selected.

## Implementation decisions (informational)

Two independent agents read the implementation log and the spec in parallel
before the comparison. Their inventories included the additional decision
paragraphs mistakenly stored under `skills_files_updated_during_phase_1`, as well
as `decisions-for-review` and the plan's December 8 refresh questions. No separate
implementation record or “Decided during implementation” heading was present.

The following inventory records choices without asking the author to reaffirm
them. Choices that violate the contract are assigned findings above. All other
choices have a reasonable recommendation already, are reversible internal
details, or are limitations the spec permits.

- **Phase order:** the convenience provider, read-policy plumbing, fatal event
  producers, helper-to-test tracing, and workspace-dependency attribution landed
  in later phases rather than as placeholders. Those temporary deferrals closed.
- **Report representation:** numbered brackets, tagged runner selectors,
  per-file analysis state, null distance for file-input-only evidence, manifest
  identity, separate launch directory, and explicit empty/null fields are sound
  concrete representations of the specified report.
- **Serialization:** retain `Serialize` without a corresponding report
  `Deserialize`, reuse shared diagnostic records, and compare parsed JSON in
  parity tests. Diagnostic timestamps legitimately differ between runs; do not
  introduce a stronger byte-for-byte cross-run guarantee.
- **Typed reasons:** closed snake_case failure reasons and additional specific
  coverage reasons preserve distinctions from Sniff and Tree Hugger. Event
  severities and omission of absent optional details are reasonable.
- **Grammar API:** make parse entry points distinguish an unavailable grammar;
  retain `Option` for detection helpers. Rust-only test selection and the Core
  grammar tier follow author decisions; non-Cargo sources retain ledger coverage.
- **File-read discovery:** scan all Cargo packages, including unrelated packages,
  and use a textual prefilter before extraction. This is necessary to find readers
  outside dependency edges. The separately revisioned cached read section and
  `NonTestRead` role are appropriate internal details.
- **Test-context recognition:** strict `cfg(test)`, exact root literals, and
  deliberate omission of dynamically constructed paths remain bounded static
  analysis. Unsupported conditional settings must remain visible as limitations.
- **Git observation:** add a rename-aware method without changing existing path
  projections, match exact moves with object identity, and preserve typed read
  limitations. This protects existing callers.
- **Ownership:** use captured catalog paths for current ownership and base
  manifests for historical ownership. Lexical ownership avoids additional
  unadmitted filesystem probes.
- **Build inputs:** attribute lockfile deltas through package records and
  dependency reachability, and retain ambiguous members for review. Nested
  workspace-manifest attribution is deferred; it must not be presented as
  complete root-workspace attribution.
- **Cargo forms:** strictly validate dependency shapes, retain optional edges as
  leads, and surface unsupported legacy dependency-table spellings. Feature-flag
  modeling is deferred and must not create proven edges from unsupported facts.
- **Cross-package traversal:** use one-hop crossings and local searches. Deeper
  witnesses can omit earlier local steps because predecessor links are not
  exposed by the existing search; this limitation is recorded. Whole-module
  re-export traversal and ownerless-consumer fallback remain limited. This does
  not excuse the independently repairable consumer loss in R1-F6.
- **Export deltas:** the coarse redirect/visibility rules are conservative and
  keep body-only edits distinct from interface changes.
- **Transclusions:** an optional Tree Hugger callback supplies Darkmatter's
  passive chains. Building separate graphs for test reads and document impact
  is correct but repeats work; sharing them remains a possible optimization.
- **Dependent display:** explicit skips for unchanged interfaces are useful.
  Omitting truly unused dependencies is reasonable; omitting proven uses without
  test candidates is R1-F6.
- **Source positions:** convert report test/witness byte columns to character
  columns with admitted reads and use a null range when source bytes are absent.
- **Authored entries:** unscoped names are uncheckable; suppressing identical
  ambiguity candidates on the second side avoids duplicate reports. Directory
  entries cover descendants, first-location link interpretation remains bounded,
  unscoped code spans do not invent package ownership, and duplicate frontmatter
  keys use the existing loader diagnostic. Module expansion requires R1-F5.
- **Diagnostic construction:** public finding constructors and the public listing
  diagnostic allow testing and CLI reuse without a second message implementation.
- **Slice allocation:** treating whole source candidates atomically is rejected
  by R1-F1; the author already authorized exact-case cuts.
- **Slice execution:** retain expected-count checks, exit 3 for stale counts,
  and stop later slices after a mismatch. Empty or invalid cap settings are usage
  errors before building. Copying the small private nextest escaping helper is
  acceptable with its existing parser tests.
- **Symbol backend:** the per-file adapter, normal listing-read classification,
  and file-by-file refresh publication are concrete implementation choices, but
  they do not fulfill the required index/publication boundary; see R1-F2.
- **Query policy:** denied files contribute no suggestions and each use is
  re-admitted. Ordinary argument binding handles invalid report options; the
  symbol calls refine their own query failures. Existing number-to-string
  coercion is retained; this review does not add a stricter general binder rule.
- **Additive registration:** forbid additive members from typing `md`-owned
  keys, carry them with host selection, and show them in the selected host's
  trace. Unresolved suggestion-only layers degrade to ordinary strings rather
  than invalidating documents.
- **Slot caching:** keep complete document context in slot keys, share symbol
  computation per request, and derive scope from the existing context rather
  than adding a second scope field. The full resolved suggestion list need not
  be shared across documents to preserve the once-per-scope computation rule.
- **Embedded schemas:** verified, listed compiled bundle members can be read
  from their admitted bytes; unlisted siblings remain refused and installed
  members continue through configured permissions. Warming the memoized host
  profile before parse-counter measurements is a valid measurement choice.
- **Lifecycle projection:** allow the catalog generator to expose the four
  functions as verbs, including the two zero-argument bare forms. Existing
  effect/passive admission still governs the repository comparison.
- **Editor refresh:** refreshing an entire area supports uniqueness for package
  suggestions and sibling reuse. Coalescing and generation invalidation are
  useful; incomplete publication isolation is included in R1-F2.
- **Installed slots:** use the existing trusted-external context for an installed
  schema outside the checkout, while retaining configured file-read permissions.
  This is a bounded restoration of the existing admitted composition model, not
  a new unguarded read default, so it needs no author interruption.
- **CLI surface:** `--no-documents` is a reasonable explicit empty-list form.
  The chosen `--root` spelling requires R1-F3. Report options after the
  `select-tests` subcommand follow the declared subcommand shape; they are not
  evidence of an additional provider-wrapper argument-order defect.
- **Cache location:** configure the provider from the captured request snapshot,
  avoiding a direct Tree Hugger dependency in the CLI. Failure to locate a cache
  leaves the report uncached.
- **Standalone reads:** the CLI uses the normal unrestricted local command
  observer; expression/slot callers supply their existing observer. This review
  does not add a new standalone approval flow.
- **Selection command:** list and allocate only; the prompt invokes normal
  `just test-slice` commands. Leaving the execution helper test-only is consistent
  with the spec's non-goal of running tests from the report.
- **Terminal output:** redirected output is plain and unwrapped unless width is
  forced. Keeping exact filters copyable is useful and verified.
- **Workflow and caller docs:** make Claudine selection primary with an installed
  `hug` fallback. Summarizing the caller skill instead of transcluding a long
  sample page is acceptable while keeping it synchronized with the topic page.
- **Performance:** retain the measured approximately 18-second warm repository
  report without inventing a new hard report deadline. Relevant-input-first
  placement work and conditional transclusion scanning are deferred optimizations;
  the explicit no-walk symbol requirement is separately enforced by R1-F2.
- **Prerequisite questions:** the refresh note's missing production index,
  differing future-index query contracts, and file-fallback ranking are not
  requests for fresh rulings. Follow this spec's query results and ordering,
  complete its required backend, and retain deterministic fallback evidence.
- **Testing work:** split existing Windows-heavy matrices without dropping cases.
  Leave reported pre-existing DMLS/CLI slow tests to their recorded diagnosis,
  rather than broadening this review into unrelated performance work.
- **Cross-OS evidence:** the stopped WSL2 Claudine-library run and earlier
  disk/lock blockers are recorded validation limits, not findings or human-review
  items. The final log says the other blocked runs were retried successfully.

No decision passes the threshold for a post-cycle human-review item. No verified
false behavioral statement in the implementation log required an in-place
correction; acknowledged departures remain recorded there and are assessed above.

## Verification and coverage

All commands below used the canonical recipes. Linux is the host for this
review. No full-workspace run, formatting, commit, or spec edit was performed.

| Requirement or boundary | Strongest evidence checked | Result and limit |
| --- | --- | --- |
| CLI/report defaults, failures, human plain output, and command/expression parity for empty diff, removal, changed input, incomplete search | L1: 59 focused Claudine CLI/allocator tests | Passed; several allocator tests enshrine R1-F1 rather than the required counts |
| Report assembly, authored entries, passive chains, typed events, and additive host preservation | L1: 65 focused Darkmatter tests | Passed; direct CLI reproductions expose R1-F4–6 beyond these fixtures |
| Symbol scope, permissions, memoization, passive deferral, cold refresh, and slot invalidation | L1: 13 function/slot tests | Passed; does not prove no source walk or atomic publication |
| Pinned repository capture, Cargo crossings, shared helpers, changed tests, removed input, transcluded test reads, whole-binary leads | L1: 23 Tree Hugger tests | Passed |
| Cargo manifest/target/dependency validators | L1: 165 Tree Hugger tests | Passed |
| Strict Cargo lockfile dependency projection | L1: 11 Sniff tests | Passed |
| Styled report, section order, filters, typed finding, and limited coverage through an actual terminal | L2: `just test-l2 level2_blast_radius_report_is_styled_in_tmux` | One tmux test passed in 0.313 s; follow-on generator target selected zero tests, as expected for this filter |
| New test declaration and tier selection | `just check-tier-coverage claudine`; manifest and module inspection | No stranded tests; L2 target declares `terminal-tests`, the module is included, and the live recipe enables it |

Total: **336 L1 tests passed and one L2 test passed**. Every executed L1 test was
under five seconds. No keyboard, mouse, paste, or modifier interaction is promised
by this command; no L3 evidence is needed. Cross-OS evidence is left to the normal
CI process and does not affect this verdict.

Additional direct command reproductions used isolated temporary workspaces and
copied real-tool listing data. Source/report behavior ran through the built
`target/debug/claudine`; the listing stub ran no test. Reproduction scripts remain
in `/tmp/blast-review-cap.py`, `/tmp/blast-review-sweep.py`,
`/tmp/blast-review-read-siblings.py`, and `/tmp/blast-review-dependent-sweep.py`.
Their essential inputs and outputs are recorded in the instance tables above;
the review does not depend on retaining those temporary files.

### Input robustness matrix

Invalid load-bearing shapes should produce a located error or scoped coverage
limitation, without using partial facts from the invalid input. Exceptions already
decided by the formats or spec remain: absent/empty dependency tables mean no
edges; omitted optional fields take Cargo defaults; absent or null authored
`blast-radius` produces no entries; `[]` is an active no-op; a skipped nextest
suite may omit its cases. Empty suggestions do not invalidate strings.

| Validator/loader | Checks reviewed |
| --- | --- |
| Cargo dependency and target validators | Positive controls, absence, empty values, wrong whole-field/element types, defaulted settings, renamed/inherited dependencies, target tables, and unsupported-setting limitations; exercised by the 165-test slice |
| Cargo manifest TOML | Existing strict loader and its syntax/type matrix; no permissive new JSON/YAML branch is introduced by these inputs |
| Cargo lockfile TOML | Real Cargo fixture; identity/source preservation, absence, malformed UTF-8, duplicate keys/records, trailing garbage, wrong table/scalar/list elements, and missing required fields; 11 tests passed |
| Authored blast-radius YAML | Missing/null/empty list controls, non-list, mixed/all-invalid entries, empty entry, item locations, duplicate frontmatter keys; existing document tests passed |
| Nextest JSON | Real frozen listing; required maps/scalars/enums, absent versus null, wrong whole map and element, empty listed map, skipped-suite exception, duplicate load-bearing keys, trailing content, Unicode escapes, and conflicting suite identities; all passed in the CLI slice |
| Registration YAML | Inspected the additive trigger's strict envelope, absence preserving identifying behavior, invalid modes/payload constraints, legacy manifests, overlapping hosts, inline/local precedence, and unresolved suggestion-only fallback; additive integration tests passed |
| Function options and slice cap | Default/empty options, invalid members/nulls, base/depth/root checks, invalid query shapes, and decimal-cap refusal; focused dispatch/CLI tests passed |

Reviewed load-bearing `Option`, default, `.ok()`, `unwrap_or_default`, and
string-filtering sites against these exceptions. The shared binder's numeric
string coercion is an existing conversion choice, not silent removal of a bad
collection element. This review reports no additional input-shape finding; the
six findings concern selection, ownership, interface wiring, and module/index
coverage. Private parser tests alone are not counted as an end-to-end guarantee.

### Reported slow tests

No slow test was measured in this review. The implementation record reports the
following pre-existing groups; they are not additional readiness findings.
“Diagnosis/measurement” below describes what the record actually did and does
not imply that production code or tests were optimized.

| Test or group | OS | Recorded timing and work |
| --- | --- | --- |
| `file_value_contract::file_value_an_inline_lists_call_approves_the_bound_file` | Linux | 16.6 s in package run; 13.8 s alone; measured/diagnosed, no speed-change result recorded |
| `dry_run_task_turn_writes::a_task_file_group_s_events_reach_the_following_sibling::start::matching` | Linux | 13.5 s in package; 10.3 s alone; same diagnosis |
| `dry_run_body_mode::admitted_standalone_task_group_registers` | Linux | 12.4 s in package; 10.2 s alone; same diagnosis |
| `task_input_precedence::a_task_file_with_decides_without_a_setter` | Linux | 9.8 s in package; 9.3 s alone; same diagnosis |
| DMLS registration/startup group: `registered_error_codes::container_events::reads::*`, `claudine_task_guards::*`, `claudine_schema_discovery::*`, `claudine_editor_parity::*`, `lifecycle_host_profile::resume_pacing::*`, affected-refresh and editor tests | Linux | Earlier 37–41 tests at 5.0–8.0 s; final run reports 52–56 without a complete per-test timing list. Examples: `a_misplaced_group_when_stays_unknown` 7.1 s package/5.2 s alone; `task_guards_root_literal` 6.6/5.2; `reads::inline_sequence` 7.9/5.8. Timing isolated registration preparation; stale generated artifacts were repaired, but no paired per-test before/after measurement for the remaining group was recorded |
| `shipped_schema_corpus::loadable_shipped_schemas_resolve_and_lower` | Windows | 5.27 s in narrowed slice, 6.1 s in later package run, earlier 6.2 s; no speed change recorded |
| `user_event_catalog::{embedded_templates_equal_their_sources_and_share_their_detail_entry,builtin_error_codes_equal_the_uncached_source_catalog_for_each_host,every_template_refuses_an_unread_detail_declaration}` | Windows | 7.5, 6.3, 5.9 s in package; uncached catalog parsing diagnosed; paired alone/after measurements not recorded |
| Remaining spawn-heavy CLI tests | Linux/macOS/Windows/WSL2 | Final recorded counts: Linux 1,079, macOS 729, Windows 2,501, WSL2 2,033. The log supplies aggregate counts rather than every name and timing; no new per-test timing claim is made here |
| Other WSL2 suites | WSL2 | Final aggregate counts: Darkmatter CLI 4 and DMLS 120 slow tests; no complete names/timings or paired optimization results recorded |

The Windows-heavy Tree Hugger matrix tests that were split are recorded as
improved to 1.9–4.3 s in their Windows package run, so they are not outstanding
slow tests. Earlier load-related aggregate counts and incomplete measurement
details are evidence limits, not new findings.

## Repair

> **started at:** 2026-12-17T22:30:11-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | **Class:** an expanded source candidate is treated as indivisible after its exact runtime names are known. Scan: `overflow`, `cutoff_rank`, `would not fit` over code, docs, prompts, skills; one all-or-nothing decision (`allocate`), three wrong assertions, two doc passages | fixed | `allocate` in `claudine/cli/src/commands/blast_radius/slices.rs` now cuts inside a family; every instance below is fixed or clean. The reviewer's reproductions were rerun: 214 and whole-binary 214 give 200/14, two areas of 130 give 200/60, exact control gives 1/0 |
| R1-F1.1 | One 214-case family, cap 200: selected 200, overflow 14 | fixed | `a_lone_family_over_the_cap_contributes_its_first_cases_in_listing_order`, `a_family_over_the_cap_is_partly_selected_before_any_farther_test` |
| R1-F1.2 | Two 130-case families in two areas: selected 200, overflow 60 | fixed | `two_areas_share_one_budget_and_the_farther_family_is_partly_selected`; CLI run 200/60, cutoff 2 |
| R1-F1.3 | Whole-binary expansion of 214 cases: selected 200, overflow 14 | fixed | `a_whole_binary_over_the_cap_is_partly_selected`; CLI run on the reviewer's corrected fixture 200/14. The saved script's own fixture embeds a path that does not exist, so it reaches 0 tests |
| R1-F1.4 | Exact-name control: selected 1 | clean | `plan_serializes_versioned`; CLI run 1/0 |
| R1-F1.5 | Overlap, identity and filter packing invariants preserved, including a partly selected family whose filters split | clean | Existing overlap, identity and packing tests pass; `a_partly_selected_family_splits_into_filters_that_count_to_the_limit` added |
| R1-F1.6 | `cutoff_rank` meaning (doc comment, plan JSON): rank of the first case left out, which may be partly selected | fixed | `a_limit_on_a_family_boundary_cuts_at_the_next_candidate`; doc comment and topic page state the meaning |
| R1-F1.7 | `claudine/docs/topics/blast-radius.md`, the `use-claudine` skill and `prompts/_test-scope.md` state partial selection | fixed | All three passages inspected and corrected |
| R1-F2 | **Class:** a content-keyed analysis cache serves a contract that requires a published, scope-level declaration index. Scan: every caller of `SymbolIndex`, `ScopeIndex`, `SymbolRefresh`, `query_stored`, `SymbolReading`; one query path (`serve`), one refresh path, one publish decision in DMLS | fixed | Scopes are published in the cache's `package`/`file` tables (`tree-hugger/lib/src/cache/inventory.rs`) and the expression functions query them. The larger layout 2 stays planned, as the docs say; the existing layout was the smallest storage that meets the contract |
| R1-F2.1 | `get_symbols` (package and path-glob): declarations come from the inventory; freshness work is a separate refresh step | fixed | `a_glob_publishes_only_the_files_it_selects_under_its_own_name`, `a_command_that_asks_for_current_declarations_sees_an_edit_at_once` |
| R1-F2.2 | `find_symbol`: same backend, memo shared within a request | fixed | `every_function_answers_the_editor_from_the_publication_alone` |
| R1-F2.3 | `get_public_symbols`: capped query over stored declarations, no area walk when a publication exists | fixed | `a_published_scope_answers_a_command_without_listing_or_reading_even_once_its_sources_are_gone` |
| R1-F2.4 | Editor (`StoredOnly`) reads list no directory and read no source; background work fills the index | fixed | `a_warm_completion_lists_no_folder_and_reads_no_source`, `typing_captures_nothing_once_the_scope_is_verified` |
| R1-F2.5 | Refresh publishes a scope's whole mapping atomically; a reader sees the old or the new snapshot, never a mix; a stale refresher cannot overwrite a newer one | fixed | `a_publication_is_seen_whole_by_another_process_and_supersedes_older_claims`, `a_reader_that_started_before_a_publication_keeps_the_whole_old_mapping`, `a_publication_that_cannot_finish_changes_nothing`, `a_canceled_refresh_publishes_nothing` |
| R1-F2.6 | Memoization, and denied-file omission and re-admission on each use, preserved | fixed | `a_refused_file_is_never_read…`, `a_published_file_is_admitted_again_on_every_use`, `one_request_indexes_each_scope_once…` |
| R1-F2.7 | Tree Hugger: no reader of the `package`/`file` inventory, and stored declarations decode only with source text | fixed | `stored_declarations_equal_a_query_of_the_same_bytes`, `a_damaged_or_uncovered_file_is_unusable…` |
| R1-F2.8 | Publication completeness: a mapping to an analysis that is not stored, and an empty scope, are not confused with a complete or an unpublished scope | fixed | `an_empty_first_publication_is_not_an_unpublished_scope`; an unstored mapping returns `ScopePublication::Incomplete` |
| R1-F2.9 | A capture whose policy refused files is never published as the scope's complete inventory | fixed | `a_partial_capture_is_served_to_gated_readers_alone_and_keeps_the_rows_it_was_refused` |
| R1-F2.10 | DMLS publishes on `analyzed > 0`, so a deletion, rename or revert never reaches suggestions | fixed | `a_deletion_changes_the_publication_though_nothing_is_analyzed`, `a_created_edited_renamed_and_deleted_source_changes_the_suggestions` |
| R1-F2.11 | DMLS: a source edit, creation or deletion re-verifies the scope although answers no longer record per-file reads; an unchanged scope is not walked again | fixed | Watcher and refresh-state tests in `darkmatter/dmls/src/symbol_jobs_tests.rs` and `tests/l1/symbol_suggestions.rs` |
| R1-F2.12 | Slot cache and read sets: an indexed answer still names its inputs and is never cached as fresh forever | fixed | `indexed_declarations_need_the_permission_a_content_read_needs`, `an_indexed_declaration_input_holds_whatever_became_of_the_file` |
| R1-F2.13 | A command's advisory answer has bounded staleness (no background worker runs there) | fixed | `an_advisory_answer_is_verified_again_once_it_is_older_than_the_bound`, `a_changed_source_is_offered_to_the_first_command_past_the_bound`; the bound is one hour, `get_symbols` and `find_symbol` in a command always refresh |
| R1-F2.14 | Work-counter evidence that a warm advisory query does no listing and no source read | fixed | `SymbolScopeListing` and `SymbolSourceRead` counters are 0 in the warm tests of .3 and .4 |
| R1-F2.15 | Docs and skills for symbol queries, the editor refresh and the inventory (`planned` marker) | fixed | Cache design, library, expression, schema-slot and DMLS pages and skills updated; the `planned` marker stays only on layout 2 |
| R1-F3 | **Class:** a public command-line spelling differs from the specified interface. Scan: every option of both commands against the spec; `--base`, `--depth`, `--json` and the expression options match, `--root` does not | fixed | `--document-root` replaces `--root` on both commands, with no alias |
| R1-F3.1 | Report command accepts repeated `--document-root` through the shipped binary | fixed | `repeated_document_roots_replace_the_default_roots` (shipped binary) |
| R1-F3.2 | `select-tests` accepts the same option | fixed | `select_tests_takes_the_report_arguments_after_it_only` |
| R1-F3.3 | Repeated-list wiring preserved under the new spelling | fixed | `roots_are_kept_as_authored_and_no_documents_is_an_empty_list` |
| R1-F3.4 | `--no-documents` empty list and its conflict with explicit roots preserved | clean | Same test and `unusable_arguments_are_usage_errors` |
| R1-F3.5 | Completion expectations, topic page, `use-claudine` and repo skill use the new spelling | fixed | Completion tests and the three documents use the new spelling |
| R1-F4 | **Class:** a projection substitutes the file-reading declaration's package for the package of a test reached through it. Scan: every entry key built in `brackets.rs` and every use of `read.package` | fixed | Entries are keyed on each reached test's own package; a binary lead stays with its reader's target. The reviewer's dependent, read-sibling and sweep scripts were rerun |
| R1-F4.1 | Shipped embed reached by an `app` test: candidate under `app` | fixed | `a_test_reached_through_an_embedding_reader_is_filed_under_its_own_package` |
| R1-F4.2 | Transclusion reader: same, chain and evidence kind kept | fixed | `a_reached_test_keeps_the_transclusion_chain_under_its_own_package` |
| R1-F4.3 | Runtime read by an exported helper: focused changed-input entry under `app` | fixed | `a_test_reached_through_a_runtime_reader_is_a_changed_input_run_of_its_package`. A runtime read spelled with `concat!` is not a recognized form; the read table documents `concat!` for embeds only |
| R1-F4.4 | Direct test read control | clean | `a_test_that_embeds_another_packages_file_is_a_changed_input_run` |
| R1-F4.5 | Same-package and whole-binary controls; a lead stays with its reader's target, and no empty reader entry is added | clean | `a_whole_binary_lead_stays_with_its_reader_and_a_reader_without_tests_gets_no_entry` |
| R1-F4.6 | The report's entry finds the listed `app` suite: no false `binary_not_listed` in selection | fixed | Two end-to-end `select_tests_*` tests in `blast_radius_command.rs` |
| R1-F4.7 | Declaration-reference projection control | clean | `app_parses` |
| R1-F4.8 | Reached test whose package is itself changed lands in that package's bracket 1 entry | fixed | `a_reached_test_in_a_changed_package_is_in_that_packages_bracket_1_entry` |
| R1-F4.9 | Tree Hugger drops a reader's whole-binary lead when another package's target has the same name | fixed | `another_packages_target_of_the_same_name_keeps_the_readers_whole_binary_lead` |
| R1-F4.10 | `blast-radius-report.md` says "reader's package" | fixed | Passage inspected and corrected |
| R1-F5 | **Class:** module containment and qualification are inferred within one source file although a Rust module owns declarations in others. Scan: every path-equality and in-file-name comparison in `documents.rs` and `symbols.rs` | fixed | Document matching uses the Rust resolver's module routes on both sides (`rust_module_routes`). The reviewer's sweep, rerun on a clean copy, lists all module documents |
| R1-F5.1 | Name-form module, child changed in `api.rs` | fixed | `a_module_entry_covers_its_declarations_in_every_layout` |
| R1-F5.2 | File-form `lib.rs#api`, same edit | fixed | Same test, file form |
| R1-F5.3 | `api.rs` removed with its header kept, and with its header removed | fixed | `a_removed_module_file_keeps_its_impact_from_the_base` |
| R1-F5.4 | `api::run` as an authored name and as a code span | fixed | Layout test plus the two-package ambiguity test |
| R1-F5.5 | Inline-module control | clean | Existing inline-module test; sweep control |
| R1-F5.6 | Direct child and path controls | clean | Existing child and path tests; sweep control |
| R1-F5.7 | A child removed from a surviving inline module is missed too (the current-side arm never looks at the base) | fixed | `a_child_removed_from_a_surviving_inline_module_is_covered` |
| R1-F5.8 | Nested, `a/mod.rs`, `#[path]` and inline-outer layouts | fixed | Layout test and `tree-hugger/lib/src/package/references/rust/modules/tests.rs` |
| R1-F5.9 | One file mounted by `lib.rs` and `main.rs`: `api::run` is one declaration; `api` stays ambiguous | fixed | `a_file_mounted_by_two_crates_declares_each_item_once` |
| R1-F5.10 | Unchanged children of a removed module header are not reported as changed | fixed | `unchanged_children_of_a_removed_module_header_are_not_reported` |
| R1-F5.11 | `get_public_symbols` offers no spelling the widened entry check finds ambiguous | fixed | `public_names_leave_out_a_spelling_another_module_file_may_answer` |
| R1-F5.12 | Docs state cross-file modules and module-qualified names | fixed | Section "Modules and their files" added |
| R1-F6 | **Class:** an empty test-candidate list is read as absence of an affected consumer. Scan: every branch of the consumer loop in `brackets.rs` and every place Tree Hugger discards dependents | fixed | A consumer with a proven use is kept for review when no test is trusted, and the report carries its uses (`BracketEntry.uses`) |
| R1-F6.1 | Signature change, production call, process-spawning test: `needs_review` entry with the use shown | fixed | `a_use_of_a_changed_signature_without_a_test_is_left_for_review` |
| R1-F6.2 | Removed export with a surviving use: retained, marked dangling | fixed | `a_use_of_a_removed_export_is_kept_and_marked_dangling` |
| R1-F6.3 | `pub use` redirect: consumer retained (Tree Hugger traces no alias change today) | fixed | `a_use_of_a_redirected_alias_is_kept_and_still_resolves` |
| R1-F6.4 | Trusted-selector control | clean | Existing trusted-selector test; reproduction rerun |
| R1-F6.5 | Unplaced-selector control | clean | `an_unplaced_test_is_shown_once_and_needs_review` |
| R1-F6.6 | Covered, unchanged and truly unused dependencies stay distinct | clean | `a_covered_consumer_and_an_unchanged_seam_stay_distinct_…`, `a_declared_but_unused_dependency_gets_no_entry` |
| R1-F6.7 | Removed alias and narrowed visibility: same loss as R1-F6.3 | fixed | Tests for a removed alias, narrowed visibility and a module made private |
| R1-F6.8 | Consumer that uses the changed interface through an embedding reader: dependents are computed and discarded | fixed | `a_consumer_of_an_embedding_reader_without_a_test_is_left_for_review` |
| R1-F6.9 | Incomplete reference search of a consumer reads as "no use" | fixed | Three tests of incomplete searches; consumers without an owner count as gaps |
| R1-F6.10 | Triggers that name no symbol (changed integration test, golden file) drop every consumer | fixed | `a_seam_changed_only_by_a_test_or_golden_file_leaves_the_consumers_for_review`; such consumers are `needs_review` with `evidence_incomplete` |
| R1-F6.11 | Tests of a body-only edit count as tests of the changed interface | fixed | `a_use_of_a_body_edited_function_is_no_use_of_the_changed_interface` |
| R1-F6.12 | A changed public method signature raises no shared-interface trigger, so its consumers are skipped as unchanged | fixed | Changed public methods are export changes; covered in `blast_radius_witnesses.rs` |
| R1-F6.13 | Package in the full-run set only because it embeds another owner's file contributes no consumers | fixed | `consumers_of_a_package_that_embeds_another_owners_file_are_searched` |
| R1-F6.14 | Human report shows a consumer's uses when it has no candidate | fixed | `an_entry_without_a_candidate_shows_each_use_of_the_changed_interface` |
| R1-F6.15 | Docs: bracket 3 table and `no_trusted_selector` wording | fixed | Passages inspected and corrected |
| R1-F1.8 | Found late: the Claudine topic page said a plan has one filter per test binary | fixed | Corrected; `a_partly_selected_family_splits_into_filters_that_count_to_the_limit` |
| R1-F2.16 | Found late: `get_public_symbols` offered test declarations | fixed | Stored query now requires the flags capability; `blast_radius_publication_tests.rs` |
| R1-F2.17 | Found late: a `.darkmatter.yaml` edit on disk did not re-resolve schema slots in DMLS | fixed | `slot_inputs_changed` in the router; `a_permission_change_captures_the_scope_again` |
| R1-F2.18 | Found late: a refresh whose storage failed looked like an unchanged scope | fixed | `RefreshOutcome::unstored`; `symbol_jobs_tests.rs` |
| R1-F5.13 | Found late: module and item names written `r#name` did not match | fixed | `modules/tests.rs` |
| R1-F6.16 | Found late: changed public fields, enum variants and trait constants raised no interface trigger | fixed | `blast_radius_witnesses.rs` |
| R1-F6.17 | Found late: a private type sharing a public type's name raised a false trigger, and private items appeared as name-only leads | fixed | `blast_radius_witnesses.rs` |
| R1-F6.18 | Found late: consumers of a package affected only through a build input were not searched | fixed | `blast_radius_brackets.rs` |

> **inventory complete:** 70 rows, and 8 found late

### Outcome

**Complete**, in 4 h 49 min. Parent findings: 6 total = 6 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed. The ledger has no open row, so there is no next action.

Final verification, all on the final code except where noted:

| Command | Result |
| --- | --- |
| `just test` in `tree-hugger/` | 7,491 passed; run before three later test-only edits in Darkmatter and Claudine |
| `just test` in `darkmatter/` | 21,940 passed |
| `just test` in `claudine/` | 18,330 passed |
| `just lint` in `tree-hugger/`, `darkmatter/`, `claudine/` | passed |
| `just check-tier-coverage tree-hugger darkmatter claudine` | no stranded tests |
| `just test-l2 level2_blast_radius_report_is_styled_in_tmux` in `claudine/` | passed |

**Other operating systems.** A check was required because the change touches paths, file access, stored path keys and file watching. `just cross-check` ran on macOS, native Windows and WSL2: `tree-hugger`, `darkmatter` and `darkmatter-lsp` in full, and `claudine-cli` narrowed to `blast_radius completion` (713 to 744 tests), the only part of it that changed. Everything passes, in these rounds:

- macOS: two `select_tests_*` tests failed because their fixture listed `/var/…` where nextest reports `/private/var/…`. Fixture fixed; 744 pass.
- Windows: one publication test built a stored key from a path with `/`. Test fixed; the module passes.
- WSL2: `changes_during_a_running_refresh_run_exactly_one_more` assumed an order between two threads' events. Test fixed; it passes on all three.
- Windows (10 tests) and WSL2 (7, and 16 in a later run beside the Windows leg): existing `darkmatter-lsp` editor tests hit their 10-second wait while the rigs were loaded. Each passed on a rerun, but no single full `darkmatter-lsp` run was green on either rig.

**Report time** (release build): 15.5 s warm for a two-file change, within the documented 18 s. A 95-file change takes 3 min 52 s, against 4 min 14 s before this repair.

**Slow tests (5 s or more).** None belongs to this feature. With suites running side by side, 959 Claudine tests, mostly `claudine-cli` sequence and dry-run tests, and 50 Darkmatter tests crossed the limit. They were slow before this repair, and a `claudine sequence` start costs the same with the old and new builds. The Darkmatter ones finish under 5 s on a quiet host.
