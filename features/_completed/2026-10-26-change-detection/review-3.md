---
$schema: feature-review.yaml
ready: false
findings:
  - 'R3-F1 (medium): Comparison identity omits root-sensitive documentation interpretation'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: false
reviewed_by: codex/gpt-6.1-sol
created: '2026-11-27T23:03:18-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-3.md
previous: 2026-10-26-change-detection/review-2.md
next: 2026-10-26-change-detection/review-4.md
log: '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md'
implemented_by: antigravity/gemini-4-neon
---

# Review 3: Change Detection

The feature is **not production ready**. The previous finding is fully
repaired, including every required and discovered instance in its repair
ledger. One separate defect remains: a supported absolute documentation
declaration can produce different effects after relocating the repository,
while the comparison identity remains unchanged. This is an uncommon input
combination, so the finding is medium priority. Its repair fits the advisory
scope and needs no author decision.

## Previous Finding Verification

Read review-2.md and both Finding Ledgers in log.md before reviewing new
work, and compared them with the production readers, comparison decisions,
public-result tests, and a fresh area test run. Also read review-1.md and
the original implementation record. Neither earlier review contains Human
rulings or an open blocked finding. The author's decisions to use captured
manifests and finish at advisory reporting remain accepted; the recorded
insufficient-data study closes automatic test selection for this feature.

The R1 findings were closed by review 2. Their tests ran again here; none
is reopened. R2-F1 is checked in detail below, including the repair's six
additional child rows. Completion flags were not used as evidence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R1-F1: Incomplete Rust spans hide declaration and implementation changes | R1-F1.1–.15 | **verified fixed** | Full declaration spans are consumed by the source projection; declaration_spans.rs and the source range tests passed again in the 474-test area run. The focused Tree Hugger captured-source tests also passed. | None; remains closed. |
| R1-F2: Attribute normalization erases meaningful literal changes | R1-F2.1–.13 | **verified fixed** | Literal-aware normalization and the raw-text modification fallback remain present; declaration_text.rs and source tests passed again. | None; remains closed. |
| R1-F3: Rust module discovery bypasses the shared parse cache | R1-F3.1–.7 | **verified fixed** | Cargo module discovery still takes the request's RustCache. All three public-pipeline parse_sharing.rs tests passed, checking extraction logs across sides, targets, and configuration/document controls. | None; remains closed. |
| R1-F4: Cargo validation failures become authoritative empty or missing facts | R1-F4.1–.16 | **verified fixed** | FeatureSelection, rejected scalar state, and lock Unreadable guards remain in production; the public feature/lock/shape tests passed again. | None; remains closed. R3-F1 is a different class. |
| R1-F5: Published caller-skill links do not resolve after installation | R1-F5.1–.7 | **verified fixed** | Review 2 verified all four installed bundles. The shared link rewrite remains present; fresh publication of use-change-detection to /tmp/change-review-3-skills succeeded. | None; remains closed. |
| R2-F1: Unreadable manifest regions become dependency additions or removals | R2-F1.1–.26, individually checked below | **verified fixed** | Unread regions survive parsing and capture failures; rules_out guards both absence decisions. All 35 manifest_regions.rs tests and the CLI summary test passed in the area run. | None. No partial repair or newly found sibling of this class. |

For the following table, the public fixture helper compares both directions,
asserts the complete manifest-change set, checks the unreadable-side limit,
and checks that independently readable changes survive. These assertions
reach the public analyze result, rather than only the private validator.

| Required child | Site and verification evidence | Result |
|---|---|---|
| R2-F1.1 | normal_table_integer: no inferred removal/addition; valid development dependency bump remains | Fixed |
| R2-F1.2 | dev_table_integer, dev_table_array, dev_underscore_table_integer | Fixed in both spellings |
| R2-F1.3 | build_table_integer, build_table_string, build_underscore_table_integer | Fixed in both spellings |
| R2-F1.4 | target_normal_table_integer keeps other tables and conditions readable | Fixed |
| R2-F1.5 | target_dev_table_integer and target_dev_underscore_table_integer | Fixed in both spellings |
| R2-F1.6 | target_build_table_integer and target_build_underscore_table_integer | Fixed in both spellings |
| R2-F1.7 | target_table_integer; Targets::Conditioned covers every conditioned key, excluding unconditioned dependencies | Fixed |
| R2-F1.8 | target_condition_integer; Targets::Only retains independently readable conditions | Fixed |
| R2-F1.9 | workspace_dependencies_table_integer; the definition is withheld and the inherited consumer becomes unresolved | Fixed |
| R2-F1.10 | workspace_table_integer; workspace definitions remain unknown and inheritance carries a limit | Fixed |
| R2-F1.11 | manifest_unfinished_declaration, manifest_duplicate_table, manifest_trailing_invalid_content, manifest_invalid_utf8, manifest_over_the_size_bound, and the read-failure test | Fixed across all listed loader/read failures |
| R2-F1.12 | Every invalid region fixture compares bad-as-old and bad-as-new; compare_manifests gates additions on old.rules_out and removals on new.rules_out | Fixed in both directions |
| R2-F1.13 | loaders_cargo_unreadable_dependency_table_is_no_dependency_change checks JSON and plain summary output beside a valid modification control | Fixed |
| R2-F1.14 | control_valid_requirement_change_is_a_modification, control_absent_table_removes_its_declarations, control_explicit_empty_tables_remove_their_declarations, control_deleted_manifest_removes_every_declaration | Clean; true absence still establishes addition/removal |
| R2-F1.15 | normal_table_integer/boolean/float/date/empty_string/empty_array | Fixed; invalid shapes differ from absent/empty mapping |
| R2-F1.16 | control_invalid_dependency_value_is_a_modification | Clean; known alias retains unresolved facts |
| R2-F1.17 | control_invalid_or_empty_package_table_keeps_readable_declarations and control_absent_package_table_removes_package_declarations | Clean; present and absent package tables stay distinct |
| R2-F1.18 | Shared table validator and workspace.package, metadata, lib/target readers; existing public table/target/source-input controls passed | Clean; existing limits and valid siblings retained |
| R2-F1.19 | Public feature, rejected-scalar, lock-row and workspace-membership matrix tests passed | Clean; R1-F4 behavior retained |
| R2-F1.20 | unreadable_table_keeps_old_side_relationships plus sibling/configuration assertions in the region helper | Clean; positive old-side evidence survives |
| R2-F1.21 | manifest_read_failure_reports_no_removal; CargoSide::read includes Snapshot::failed paths as unreadable records | Fixed; partial outcome, no false dependency removal or member_missing |
| R2-F1.22 | dependency_tables diagnoses simultaneous hyphen/underscore spellings and reads the documented preferred table | Clean for lost-region state |
| R2-F1.23 | workspace::assign preserves unestablished membership when a path-dependency region cannot be read | Clean by the membership decision's invariant |
| R2-F1.24 | Repeated the default/filter/ignored-parse smell search and followed absence decisions; source/input/impact readers retain limits or emit positive evidence only | Clean for this class |
| R2-F1.25 | load_manifest's non-mapping-root branch records loader-failure limits and unreadability | Fixed defensively; TOML cannot produce this root shape |
| R2-F1.26 | assemble demotes structured configuration analysis only for Analysis::Config limits; every located region case asserts TOML/configuration results remain | Fixed |

## Verification and spec coverage

Fresh checks:

- `just test` in change-detection/: **474 passed, zero skipped**, none at
  or above five seconds. Nextest took 11.844 seconds; the recipe reported
  15 seconds including preparation and build work.
- `just lint` in change-detection/: both crates passed.
- `just check-tier-coverage change-detection`: zero stranded tests.
- `just test captured_` in tree-hugger/: **8 passed**, 5,826 outside the
  requested filter; none at or above five seconds. Nextest execution took
  0.430 seconds. The recipe took about two minutes, with the delay before
  test execution; no individual test was slow.
- `just publish-skills /tmp/change-review-3-skills` in change-detection/:
  succeeded. All 17 local links resolve; the bundled JSON schema matches
  the source byte for byte.
- Additional shipped-CLI comparisons used temporary repositories with
  fixed Git objects and commit metadata. Identical committed contents were
  analyzed in the original location, a relocated copy, and a bare copy.
  Staged and worktree modes used the same original/relocated pair. Absolute
  and relative declarations had separate controls. No application code was
  changed during this review.

| User-facing requirement | Verification level and evidence | Assessment |
|---|---|---|
| Worktree, staged, direct commits, unborn repositories, conflicts and required-read failures | L1 public capture/analyze fixtures, fixed Git objects, injected capture boundaries | Appropriate level; passed |
| Dirty-checkout independence, staging undone on disk, unique/ambiguous moves, modes, symlinks and submodules | L1 capture fixtures and pinned-object comparisons | Appropriate level; passed |
| Rust declarations, facets, mixed roles, tests, unassigned text and uncertainty | L1 source, analysis, declaration_spans and declaration_text tests | Previous repairs retained; passed |
| Configuration types, literal keys, ordered arrays, malformed/unsupported input, locations and redaction | L1 public robustness matrix and CLI loader wiring | Appropriate level; passed |
| Captured Cargo ownership, dependency kinds, inheritance, old-side links, transitive routes and cycles | L1 Cargo, analysis, manifest_regions and impact fixtures | Previous finding fully fixed |
| Unchanged documents, removed declarations, malformed siblings, deleted inputs, manifest matches and unchanged legacy Sniff projection | L1 documentation/public analysis fixtures | Matching passes; root-sensitive identity binding has R3-F1 |
| Deterministic reports and identities for report-affecting inputs | L1 repeatability and identity tests; fresh original/relocated/bare CLI comparisons | R3-F1 exposes an omitted context input |
| Versioned JSON, streams, plain summary ordering, arguments and exit codes | L1 schema assertions, CLI subprocess and renderer tests | Appropriate level; passed |
| Parse sharing | L1 public extraction logs in parse_sharing.rs | Passed |
| Advisory boundary and savings study | Production request/report path and recorded study inputs/counts | No scheduler or evidence publication path; accepted insufficient-data outcome retained |

Both crates declare their L1 binaries with autotests disabled, their roots
include the reviewed test modules, and the tier audit selects them. The spec
has no input-event, scrolling, terminal-encoder, or specific rendered-color
requirement needing Level 2 or Level 3 verification. Cross-OS evidence remains
CI's responsibility. The unrelated planner/evidence changes already in this
worktree were not treated as feature changes.

## Input robustness matrix

The existing public-result matrix was read and rerun. Default behavior for
invalid input is a located diagnostic and an analysis limit where structured
facts cannot be established, while retaining file changes and independent
analyzer results. This command launches no repository code and publishes no
evidence.

The documented exceptions remain explicit: generic JSON/YAML null is data;
absent Cargo fields follow Cargo defaults; empty lists/mappings are explicit
values; mixed member lists keep valid claims with diagnostics; invalid
feature lists and incomplete lock/dependency regions retain uncertainty.

The tests exercise shared field validators once across their allowed shapes,
then controls and invalid wiring at their consumers. Document-level cases
cover TOML/JSON/YAML duplicates and trailing content, YAML tags, key types,
aliases and second documents, and the separate Markdown-frontmatter loader
including BOM/CRLF offsets. CLI loader tests prove stream/location wiring.
The new region suite checks the downstream dependency decisions in both
directions. The smell search covered serde defaults, optional fields,
filtered string projections, unwrap_or_default and ignored parse failures.
No additional parser-shape defect was found. R3-F1 concerns identity binding,
not acceptance of a malformed field.

## Unblocked Findings

### R3-F1 (medium): Comparison identity omits root-sensitive documentation interpretation

**Authority — spec:** “Record ... identities of the captured inputs that
affect the report, including its comparison options,” together with
“Preserve Sniff's lexical normalization of ... absolute paths under the
captured repository root.” The change-detection package's
[identity builder](../../change-detection/lib/src/capture/identity.rs:109)
does not bind the repository-root-dependent interpretation used by its
[documentation reader](../../change-detection/lib/src/documentation.rs:165).
Moving a checkout containing a supported absolute declaration changes its
effects and diagnostics while retaining the same comparison identity.

**Defect class:** a result identity omits context that a downstream analyzer
uses to accept, normalize, and classify an input.

#### Reproduction

Use the existing documentation fixture's shape: an unchanged Markdown
document and a changed src/lib.rs. In the original checkout at an absolute
path A, commit this declaration in both revisions:

```yaml
blast_radius:
  - /absolute/path/A/src/lib.rs
```

Change a function body between the revisions. Run
`change repo --base check~1 --head check --json` in A and in an identical
copy at B. Use the actual captured root spelling for A, so the first run
is a valid in-root control.

Observed through the shipped CLI:

| Context | Outcome | Documentation effects | Documentation diagnostics | Comparison identity |
|---|---|---|---|---|
| Original A | completed | 2: old and new side | None | 26de651b5c2f4a3df83a4c60c9d7b42949ec014261d7374a27cbd240d0f398da |
| Relocated B | completed | 0 | blast_radius_invalid_entry | Same |
| Bare copy of the same objects | completed | 0 | blast_radius_invalid_entry | Same |

The matching behavior itself is correct: an absolute path under A is not
under B, and a bare repository has no worktree root. The identity is wrong
because it does not distinguish these report-affecting interpretations.
The same omission occurs in staged and worktree modes. Relative-path
controls give two effects in both locations and equal reports after
excluding the intentionally local repository identifier.

The current command does not reuse an analysis cache, so this is not a
claim of present data loss or incorrect CI selection. A library caller
using comparison_id to associate results cannot distinguish these
different analyses. The topic page's claim that it is a safe cache key
makes that consequence explicit. Absolute declarations plus relocation
are uncommon, which bounds this finding at medium priority.

#### Complete class sweep

Each CLI row uses the same fixed fixture with one declaration shape or
execution context changed. The remaining rows identify the code invariant
or public-result tests that rule the class out. Expected results preserve
portable identity for root-independent analysis; hashing the entire report
or always hashing a host path would be broader than necessary.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R3-F1.1 | Old-side frontmatter normalization and matching | In-root absolute declaration, original versus relocated root | Old-side effect becomes invalid_entry with no identity change | Bind the interpretation that changed |
| R3-F1.2 | New-side frontmatter normalization and matching | Same declaration on the new side | New-side effect likewise disappears with no identity change | Same |
| R3-F1.3 | Diagnostic projection and merge_sides | Identical document rejected on both sides after relocation | One both-sides invalid-entry diagnostic replaces successful matches; identity is unchanged | Identity distinguishes the diagnostic-producing analysis |
| R3-F1.4 | Committed comparison identity | Same two commits in A and B | Same ID, 2 versus 0 documentation effects | Distinct identity when root interpretation differs |
| R3-F1.5 | Staged comparison identity | Same HEAD/index contents in A and B | Same ID, 2 versus 0 effects | Same |
| R3-F1.6 | Worktree comparison identity | Same HEAD/index/worktree bytes in A and B | Same ID, 2 versus 0 effects | Same |
| R3-F1.7 | Bare-repository context | Same committed objects without a worktree root | Same ID, 0 effects and invalid-entry diagnostic | Distinguish absent-root interpretation when relevant |
| R3-F1.8 | options_digest and complete's identity composition | Code inspection: options contains fixed size/count bounds only; complete hashes it before documentation analysis | Root-dependent interpretation is absent from every identity component; local repository ID is not included either | Carry relevant semantic context into the final identity |
| R3-F1.9 | Relative-path and dot-segment normalization | ./src/./lib.rs in original, relocated, and bare copies | Clean: 2 effects in each context, stable identity | Preserve this portability |
| R3-F1.10 | Root-independent analyzers | Same captured Rust bytes and entries during relocation; production call-site sweep of repo_root | Clean: declaration/file results are equal; Cargo/config/source consume snapshots and content, not the discovered root | Preserve their content-based behavior |
| R3-F1.11 | Source acquisition and side identities | Worktree capture, commit/index descriptors and entry digests | Clean for this class: acquisition changes are bound by captured entries; fixed size limits are in options | Preserve capture binding |
| R3-F1.12 | Supplied test-input facts | Public analyze test changes supplied facts; full facts are hashed and compared with inventory IDs | Clean: comparison identity changes with supplied facts | Preserve facts binding |
| R3-F1.13 | Caller guidance, identity comments and report description | overview.md calls comparison_id a safe cache key; report.md describes its input formula; identity.rs describes content/options-only inputs; caller pages transclude the topic pages | Existing guidance omits this interpretation input | Update identity comments/documentation and publish caller guidance with the repair |

**Recommended repair:** bind the root-sensitive interpretation, or an
equivalent digest of relevant normalization context, into the comparison
identity when it affects analysis. Keep relative declarations portable and
keep absolute paths out of report fields. Reuse the existing parsed
documentation facts; this needs no second parser, general cache system, or
new path grammar. Add a public-result regression fixture for the contexts
above, preserve the relative control, and update the identity description
and caller guidance. The unreleased implementation can repair its identity
construction without reopening the accepted advisory-delivery decision.

## Blocked Findings

None.

## Recurrence

None. R3-F1 is an omitted identity input, not the Cargo validity-state loss,
Rust span/text loss, repeated extraction, or installed-link classes from
earlier reviews. All instances of R2-F1 listed in its repair ledger are
verified fixed; this review does not relabel a partial repair as a new
sibling.

## Implementation-record corrections

No verified-false behavioral statement in the two implementation records
required correction during this review. Historical test counts remain
historical evidence; this review records its fresh results separately.
