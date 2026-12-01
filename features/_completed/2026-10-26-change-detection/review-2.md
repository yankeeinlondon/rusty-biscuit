---
$schema: feature-review.yaml
ready: false
findings:
  - 'R2-F1 (medium): Unreadable manifest regions become dependency additions or removals'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-27T22:24:48-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-2.md
previous: 2026-10-26-change-detection/review-1.md
next: 2026-10-26-change-detection/review-3.md
log: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md
implemented_by: claude/opus
---

# Review 2: Change Detection

The feature is **not production ready**. All required instances from the
previous repair ledger are verified fixed or clean, but the same loss of
Cargo validation state also occurs at manifest and dependency-table
boundaries. An unreadable table can be reported as a removed dependency;
reversing the comparison invents an addition. This is one new sibling
finding, not an incomplete repair of the previously enumerated instances.
Its repair fits the agreed advisory scope and needs no author decision.

## Previous Finding Verification

Read review-1.md, its complete Finding Ledger in log.md, the original
implementation record, and the spec and exploration. Review 1 has no Human
rulings section or blocked findings. The spec's decisions to finish at
advisory reporting and accept the insufficient-data study remain accepted.

Every child ID below refers to the required-instance row in log.md. The
fresh area run compiled and executed all named test modules; conclusions
also use the production paths those tests exercise, rather than ledger
completion flags.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1: Incomplete Rust spans hide declaration and implementation changes | R1-F1.1–.8: top-level/associated constants, trait defaults, one-line/multiline macros, struct/union fields, enum variants; .9–.10: implementation headers and attributes across comments; .11–.13: function/type/parent/reexport controls; .14: effects and limits; .15: inherent implementation header beside a method | **verified fixed** | Tree Hugger's captured declaration-span map supplies whole item ranges. Change Detection uses those ranges, attaches leading metadata across comments, and subtracts coverage in bytes. All 11 public-API tests in declaration_spans.rs passed, including constant-to-reader relationships and trait limits; source_unassigned_text_is_located_by_byte_not_by_line covers .15. The captured span/comment/implementation tests also passed in Tree Hugger. | None of the required instances. |
| R1-F2: Attribute normalization erases meaningful literal changes | R1-F2.1–.3: documentation-attribute paragraphs, test changes, ranges/effects; .4–.8: ordinary attributes, doc comments, body strings, headers, visibility; .9–.13: top-level macro strings, gap comments, raw/character literals, lifetimes/quote bytes, macro definitions | **verified fixed** | All eight public-API tests in declaration_text.rs passed, with assertions on facets, modifications, test candidates, changed ranges, and relationships. The comparison first checks the complete raw declaration text; normalized facet equality cannot make different text unchanged. Literal contents survive normalization. | None. |
| R1-F3: Rust module discovery bypasses the shared parse cache | R1-F3.1–.2: old/new walks; .3 and .7: identical contents across sides and targets; .4: comparison reuse; .5: public-pipeline measurement; .6: configuration/Cargo/document controls | **verified fixed** | CargoSide::rust_context takes the request's RustCache, and its module reader uses cached FileFacts. All three parse_sharing.rs tests passed. Their extraction logs assert exactly one parse per distinct source/configuration/document content through the public pipeline, including the shared library/integration-test module. The old uncached free reader is gone. | None. |
| R1-F4: Cargo validation failures become authoritative empty or missing facts | R1-F4.1–.5: every dependency-feature scope, inheritance union, shape walk and equality consumer; .6–.12: lock-list/record fields, mixed rows, pairing and both comparison directions; .13–.15: membership, source-input, target and boolean controls; .16: rejected requirement/package/Git-reference scalars | **verified fixed** | The public robustness feature and lock-decision tests passed. FeatureSelection retains unknown lists through inheritance and comparison; rejected scalars participate in comparison. Lock Unreadable state guards additions, removals and version pairing by name on the required sides. Inspected the membership/target/source-input validators and their clean controls. | No enumerated child remains. R2-F1 below is a newly found sibling at enclosing manifest/table boundaries. |
| R1-F5: Published caller-skill links do not resolve after installation | R1-F5.1–.4: main page, CLI, overview, report/schema; .5–.7: use-darkmatter, use-dmls, use-claudine | **verified fixed** | A fresh publication to /tmp/change-review-2-skills succeeded. Its 17 local links all resolve, and the bundled schema matches the source byte for byte. Checked the installed bundles too: use-change-detection 17/17, use-darkmatter 7/7, use-dmls 10/10, use-claudine 13/13 local links resolve. Inspected the shared post-composition rewrite and its failure check. | None. |

## Verification and spec coverage

Fresh verification on this worktree:

- `just test` in change-detection/: **438 passed, zero skipped**, none at
  or above five seconds. Nextest execution took 8.923 seconds; the recipe
  reported 13 seconds including preparation/build work.
- `just lint` in change-detection/: both crates passed.
- `just check-tier-coverage change-detection`: zero stranded tests.
- `just test captured_` in tree-hugger/: **8 passed**, 5,826 outside the
  requested filter; none at or above five seconds. Seven are the captured
  Rust API tests, including both tests added by the repair.
- `just publish-skills /tmp/change-review-2-skills` in change-detection/:
  succeeded; checked the resulting files outside the repository layout.
- Additional shipped-CLI reproductions used temporary Git repositories
  populated with fixed commit metadata through fast-import. Each case
  changed one input shape and retained a valid control. A separate JSON
  edit proved independent analyzer output survived every manifest case.

| User-facing requirement | Strongest verification inspected or run | Assessment |
|---|---|---|
| Worktree, index and direct committed comparisons; staged bytes undone on disk; unborn/conflicted/error cases | L1 public analyze/capture fixtures, pinned Git objects and deterministic capture hooks | Appropriate level; passed |
| Dirty-checkout independence, paths/modes/types, unique/ambiguous renames, symlinks/submodules, no repository execution or mutation | L1 fixed filesystem/Git-object fixtures in capture.rs and analyze.rs | Appropriate level; passed |
| Rust old/new declarations, facets, mixed roles, test identities, unassigned text and uncertainty | L1 public analysis/declaration tests plus captured-source API checks | Previous defects repaired; passed |
| Configuration types, literal keys, ordered arrays, duplicate/trailing/unsupported input and redaction | L1 public robustness matrix and CLI loader wiring | Loader coverage is appropriate; enclosing Cargo interpretation has R2-F1 |
| Cargo inheritance, ownership, declared consumers, old links, cycles and connecting paths | L1 Cargo/impact/public-analysis fixtures and production-path inspection | Valid inputs and previous invalid-list cases pass; R2-F1 affects manifest absence decisions |
| Documentation declarations on both sides, unchanged documents, deletions, malformed siblings, manifests, legacy Sniff behavior | L1 public robustness/analysis fixtures and legacy-projection comparisons | Appropriate level; passed |
| Stable versioned JSON, output streams, plain output, arguments and exit codes | L1 schema assertions, CLI subprocess tests and renderer tests | Appropriate level; passed |
| Parse sharing and usable caller guidance | L1 public extraction logs; fresh publication and installed-file link checks | Previous defects repaired |
| Advisory boundary and potential-savings study | Request/report pipeline and recorded study inputs/counts | No scheduler or evidence publication path; accepted insufficient-data outcome closes planner integration |

The consolidated test roots declare the new modules, and the L1 recipe
selects them. The spec has no keyboard, mouse, terminal-encoder, scrolling,
or specific rendered-color requirement needing Level 2 or Level 3 evidence.
Cross-OS proof remains CI's responsibility and does not block readiness.
The unrelated planner/evidence work already present in this checkout was
not treated as part of this feature or retested.

## Unblocked Findings

### R2-F1 (medium): Unreadable manifest regions become dependency additions or removals

**Authority — defect:** the change-detection package's
[dependency-table reader](../../change-detection/lib/src/cargo/manifest.rs:322)
discards an invalid table's state, and its
[manifest comparison](../../change-detection/lib/src/cargo.rs:498) treats a
missing resolved declaration as proof of addition/removal. The
[manifest loader](../../change-detection/lib/src/cargo.rs:394) reaches the
same comparison with no declarations after a parse failure. When a
developer edits a malformed Cargo.toml, this produces false dependency
changes despite correctly located diagnostics. The spec requires explicit
incomplete-analysis reasons rather than conclusions established from
missing facts. The malformed-input condition makes this medium priority.

**Defect class:** an enclosing reader loses validity/completeness before a
later decision interprets a missing record as proven absence. This is a
sibling of R1-F4 in review-1.md.

Use an ordinary package manifest with this top-level dependency table:

```toml
dependencies = { serde = "1" }

[package]
name = "demo"
version = "0.1.0"
edition = "2021"
```

Commit it, replace only the first line with `dependencies = 123`, commit
again, then run `change repo --base HEAD~1 --head HEAD --json`. The report
contains both an `invalid_field` diagnostic at dependencies and a manifest
record asserting serde was **removed**. No Cargo limit describes the lost
dependency-table information. Reversing the valid/invalid sides reports
serde **added**. In plain output the first comparison also counts this as
"1 dependency change." The analyzer cannot establish either conclusion.

A normal editing error such as an unfinished `serde =` declaration causes
the whole TOML load to fail, but still produces the same removal. The
configuration analyzer correctly withholds structured changes for that
file; the Cargo comparison does not honor its own loader's failure state.

#### Complete class sweep

Each row below was checked through the shipped CLI unless explicitly
identified as a code invariant or an existing public-API test. Rows marked
clean must remain clean. Grouped spellings use the same reader; every
listed spelling/scope was exercised. The comparison and renderer rows
follow the invalid state into its downstream decisions.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R2-F1.1 | Package normal dependency table | Valid serde table → integer | False removal with located diagnostic | Withhold absence-based conclusion for unreadable table |
| R2-F1.2 | Package development table, both dev-dependencies and dev_dependencies | Valid table → integer; array also checked for hyphen spelling | False removal | Same |
| R2-F1.3 | Package build table, both build-dependencies and build_dependencies | Valid table → integer; string also checked for hyphen spelling | False removal | Same |
| R2-F1.4 | Target-conditioned normal table | cfg(unix).dependencies → integer | False removal | Same, scoped to affected condition/table |
| R2-F1.5 | Target-conditioned development table, both spellings | Valid table → integer | False removal | Same |
| R2-F1.6 | Target-conditioned build table, both spellings | Valid table → integer | False removal | Same |
| R2-F1.7 | Enclosing target table | Complete target mapping → integer | Every contained dependency is falsely removed | Preserve unknown state for the unreadable target region |
| R2-F1.8 | One target-condition table | cfg(unix) mapping → integer | Contained dependency falsely removed | Same, retaining independently readable conditions |
| R2-F1.9 | Workspace dependency definitions | workspace.dependencies mapping → integer | Definition falsely removed | Preserve unknown definition-table state |
| R2-F1.10 | Enclosing workspace table | workspace mapping → integer | Workspace dependency definition falsely removed | Preserve unknown workspace-region state; inherited consumers must retain uncertainty |
| R2-F1.11 | Whole-manifest loader → resolved-declaration collection | Unfinished declaration, duplicate table, trailing invalid content, invalid UTF-8, and file exceeding 8 MiB | Each produces false removal despite loader/size diagnostics or limits | No addition/removal inferred from an unreadable manifest; existing read-error branch must obey the same guard |
| R2-F1.12 | Manifest comparison, both directions | New unreadable table; old unreadable table | False removal; false addition | Guard both absence decisions, not just the reader |
| R2-F1.13 | Human summary count | Invalid-table reproduction in plain output | Counts one dependency change | Count only established changes after comparison is corrected |
| R2-F1.14 | Shared table validator's valid defaults and control | Valid requirement 1 → 2; table absent; explicit empty table; manifest genuinely deleted | Clean: modification; removal in each true-absence case | Preserve these distinctions |
| R2-F1.15 | Shared table validator's invalid shapes | Integer, boolean, float, date, empty string, empty array | Each invalid shape diagnoses correctly but produces false removal | Invalid must remain distinct from absent and empty mapping |
| R2-F1.16 | Individual dependency-value validator | serde requirement → integer, keeping its surrounding table valid | Clean: modified unresolved facts, not removal | Preserve known declaration identity and uncertainty |
| R2-F1.17 | Package table gating | Present-invalid package table; empty package table; package absent | Clean for this class: present-invalid/empty tables do not erase independently readable dependencies; absent package removes package-scoped declarations | Preserve present versus absent distinction |
| R2-F1.18 | Other shared table consumers: workspace.package, package.metadata → ci → tests, lib and target declarations | Existing public robustness cases plus code invariants: inherited version/edition become unknown; metadata errors produce no claimed complete fact set; invalid target state adds limits | Clean for this absence-inference class | Preserve located diagnostics, valid siblings, target limits and inheritance uncertainty |
| R2-F1.19 | Repaired feature lists/scalars, lock rows, workspace membership/exclusions | Previous-finding matrix, including mixed invalid lists and old malformed lock side | Clean: validity reaches comparison or limits rather than creating false absence | Preserve R1-F4 repairs |
| R2-F1.20 | Independent results and side-local relationships | Invalid normal table alongside valid tempfile requirement edit and separate JSON change; Cargo edge code inspected | Valid sibling/configuration change retained, but false serde removal also published; reverse effects use positive side-local edges and do not assert negative relationships | Remove only the unjustified conclusion; retain valid sibling changes and old-side evidence |

#### Input robustness matrix

The default for an unreadable manifest region should be a located
diagnostic/limit and unknown dependency information for that region,
without absence-based additions/removals. This advisory analyzer still
returns the file change and independently valid results; it launches no
repository code or publication operation.

Exceptions are valid Cargo meanings: an absent dependency table and an
explicit empty mapping establish no declarations; an actually deleted
manifest establishes removal. A present-invalid individual dependency
still establishes its alias, with unresolved effective facts. These
controls already behave correctly.

The shared table validator was walked once through absence, empty mapping,
wrong scalar types and wrong collection type; each affected consumer was
then checked with a valid control and invalid shape. Mapping entry values
use the separate dependency-value validator: its invalid-entry control is
R2-F1.16 and the existing dependency_walk public tests cover its shapes.
TOML has no null literal: spelling null fails the document loader and
reaches R2-F1.11 rather than an optional-field default. Duplicate keys and
trailing/invalid content also reach that row. Generic JSON/YAML and
Markdown-frontmatter loader matrices remain covered by the passing public
robustness and CLI-wiring tests; no new loader is needed.

The smell search covered serde defaults, Option fields, filtered string
projections, unwrap_or_default and ignored parse failures. The relevant
loss is the success-only table branches and Loaded = None projection,
followed by an unconditional missing-key decision. Existing table-shape
tests assert the located diagnostic but generally do not assert the
downstream dependency result, which is why they pass here.

**Recommended repair:** retain internal completeness state for each
manifest/dependency region through the resolved-declaration index. Gate
added/removed conclusions on the relevant opposite side establishing
absence, as the repaired lock reader already does. Keep valid declarations
and other analyzer output; do not reject the entire report or add another
parser. Reuse the existing table/loader public-result fixtures and assert
the dependency decisions in both directions. Keep CLI spawning to the
control and one malformed-manifest/table wiring case. This bounded fix
needs no new public format or author ruling.

## Blocked Findings

None.

## Recurrence

R2-F1 repeats the validation-state-loss class of **review-1.md, R1-F4:
Cargo validation failures become authoritative empty or missing facts**.
It is a **sibling the earlier sweep missed**, not a regression caused by
the repair. The feature-list, lock-row and rejected-scalar instances in
that repair are fixed. The earlier sweep should also have followed
whole-manifest failure and enclosing dependency/workspace/target-table
validation into the resolved-declaration index and its added/removed
decisions. Those sites and the downstream summary count are all included
above. The repair can extend the existing completeness approach; this
does not require a broader malformed-input protection system.

## Implementation-record corrections

Corrected two stale descriptions in implementation-log.md: invalid
feature lists now have an explicit unknown state, and installed
caller-skill links are repaired. Added a dated note identifying the
previous statements, current behavior and fresh verification.

Corrected log.md's statement that the repair added no path code: the new
publication script resolves and compares filesystem paths. Its dated note
distinguishes source inspection/local publication from cross-OS evidence.
These are record corrections, not findings or human-review items. The
spec body and prior review's implementation claims were left unchanged;
only the requested iteration/link metadata was updated.
