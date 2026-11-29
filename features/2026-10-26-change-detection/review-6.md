---
$schema: feature-review.yaml
ready: false
findings:
  - 'R6-F1 (high): Edition-2024 dependency tables Cargo rejects can still establish internal links'
  - 'R6-F2 (high): Ignored member keys erase valid inherited Cargo path links'
  - 'R6-F3 (high): Rejected Cargo target settings still produce named test targets'
  - 'R6-F4 (high): Rust test identities can disappear or be attributed to the wrong side'
  - 'R5-F4 (medium): Cargo dependency diagnostics can point away from the written field'
  - 'R6-F5 (medium): Cargo lockfile diagnostics point to record headers instead of written values'
human_review: false
human_in_the_loop: null
has_blocked_findings: false
blocked: false
recurrence: true
reviewed_by: codex/gpt-6.2-sol
created: '2026-11-28T22:02:57-08:00'
spec: 2026-10-26-change-detection/spec.md
implemented: true
description: A **feature** review of `2026-10-26-change-detection/spec.md`
feature: 2026-10-26-change-detection/review-6.md
previous: 2026-10-26-change-detection/review-5.md
next: 2026-10-26-change-detection/review-7.md
log: '/Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/log.md'
implemented_by: codex/gpt-6.2-sol
---

# Review 6 of Change Detection

Change Detection is not ready for production. Three review 5 repairs pass
their required checks. The diagnostic repair still misses one inherited
field case. Five new findings cover Cargo eligibility, Rust test identities,
and lockfile diagnostic locations.

## Previous Finding Verification

I checked the 33 ledger cases against the current implementation, the public
tests, and direct CLI probes. Reviews 1–5 contain no Human rulings. The spec
rulings still require advisory reporting from captured manifests. The
recorded `insufficient-data` result closes automatic test selection for this
feature. I used offline Cargo metadata only as a reference for two sets of
disposable manifest fixtures. [Review 5 ledger](log.md#finding-ledger-4),
[spec rulings](spec.md), [savings study](implementation-log.md#potential-savings-study-task-measure-potential-savings)

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
|---|---|---|---|---|
| R5-F1 — A circular Rust module path prevents the report from finishing | R5-F1.1–.6 | **verified fixed** | The walker checks active file ancestry for every target and both traversal routes. The passing tests cover self and multi-file cycles, a side-local limit, preserved independent declarations and known module paths, two sibling uses of the same file, normal and unsupported paths, and bounded reverse Cargo traversal. [Module and impact tests](../../change-detection/lib/tests/l1/analysis.rs), [walker](../../change-detection/lib/src/cargo/targets.rs#L200) | None. |
| R5-F2 — Renames can hide analysis required by one of the two paths | R5-F2.1–.9 and added .10 | **verified fixed** | The passing public cases cover the rename row in the three modes, Rust test/declaration and local effects, different-format and unsupported config paths, malformed same-format data with a shared parse, entering and leaving the lockfile and manifest domains, Markdown and unsupported limits, and the malformed lockfile rename. The plain CLI test checks the removed test and the new-side limit. The path-driven consumers use the actual path sets for each side. [Rename tests](../../change-detection/lib/tests/l1/rename_routing.rs), [CLI tests](../../change-detection/cli/tests/l1/cli.rs), [path consumers](../../change-detection/lib/src/lib.rs#L347) | None of the original domain-routing cases remains. R6-F4 concerns identity changes inside the Rust domain. |
| R5-F3 — Rejected Cargo dependencies can establish membership or a dependency edge | R5-F3.1–.8 and added .9 | **verified fixed** | The path/Git conflict, rejected package and inheritance selectors, package mismatch, empty path, bad workspace definitions, explicit membership, exclusion, Git-only, optional and lockfile controls pass. Direct probes confirm that .9 implements the withholding described in the ledger for each member-side key. Cargo's behavior for those keys exposes a regression in that added case. [Cargo path tests](../../change-detection/lib/tests/l1/cargo_identity.rs), [lock and validation controls](../../change-detection/lib/tests/l1/robustness.rs), [R6-F2](#r6-f2-high-ignored-member-keys-erase-valid-inherited-cargo-path-links) | The original invalid-target cases are repaired. R6-F1 is a newly found sibling. R6-F2 corrects the regression introduced by .9. |
| R5-F4 — Cargo dependency diagnostics can point away from the written field | R5-F4.1–.7 and added .8 | **partially fixed** | The original cases pass, including authored spellings, multiline values on both sides, table-level legacy diagnostics, source attribution and CLI projection. Direct probes confirm the added true/false cases with valid workspace definitions and a single shape error for a malformed override. An absent definition or a malformed workspace `default-features` value suppresses the member's own edition-2024 diagnostic. [Public diagnostics tests](../../change-detection/lib/tests/l1/robustness.rs#L973), [inheritance checks](../../change-detection/lib/src/cargo/deps.rs#L236) | Finish .8 by validating the member's authored legacy key independently. R6-F5 covers a separate lockfile location defect. |
| R1-F1 — Incomplete Rust spans hide declaration and implementation changes | R1-F1.1–.15 | **verified fixed** | All public declaration, range and relationship cases passed. [Span tests](../../change-detection/lib/tests/l1/declaration_spans.rs) | None. |
| R1-F2 — Attribute normalization erases meaningful literal changes | R1-F2.1–.13 | **verified fixed** | The literal and facet cases and the full declaration-text fallback passed. [Declaration text tests](../../change-detection/lib/tests/l1/declaration_text.rs) | None. |
| R1-F3 — Rust module discovery bypasses the shared parse cache | R1-F3.1–.7 | **verified fixed** | The parse counters passed for Rust, config and documentation, including shared captured content. [Parse-sharing tests](../../change-detection/lib/tests/l1/parse_sharing.rs) | None. |
| R1-F4 — Cargo validation failures become authoritative empty or missing facts | R1-F4.1–.16 | **verified fixed** | Invalid, absent and valid feature, workspace, scalar and lockfile cases still yield the required uncertainty or facts. The previous target-list check verifies the presence of a limit. R6-F3 additionally checks the conventional target and test identities alongside that limit. [Public matrix](../../change-detection/lib/tests/l1/robustness.rs) | None of the original cases remains. See R6-F1 and R6-F3 for newly found consumers. |
| R1-F5 — Published caller-skill links do not resolve after installation | R1-F5.1–.7 | **verified fixed** | Review 2 verified all four caller bundles. I published the changed bundle into a temporary directory with link verification and compared its bundled schema byte for byte. [Review 2 verification](review-2.md#previous-finding-verification) | None. |
| R2-F1 — Unreadable manifest regions become dependency additions or removals | R2-F1.1–.26 | **verified fixed** | Both directions of the matrix passed, including injected read failures, independent valid regions and the CLI count. [Manifest-region tests](../../change-detection/lib/tests/l1/manifest_regions.rs), [CLI wiring](../../change-detection/cli/tests/l1/loaders.rs) | None. |
| R3-F1 — Comparison identity omits root-sensitive documentation interpretation | R3-F1.1–.13 | **verified fixed** | The rooted, relocated and bare comparisons, supplied facts and diagnostics controls passed. [Identity tests](../../change-detection/lib/tests/l1/root_interpretation.rs) | None. |
| R4-F1 — Staging-only paths trigger effects in the worktree comparison | R4-F1.1–.7 | **verified fixed** | Both forms of the staging-only row and its exclusions from affected relationships and coverage requirements passed. Staged, deleted, renamed and plain-output controls passed. [Capture tests](../../change-detection/lib/tests/l1/capture.rs), [CLI tests](../../change-detection/cli/tests/l1/cli.rs) | None. |
| R4-F2 — Comparison identity omits native interpretation of relative documentation paths | R4-F2.1–.9 | **verified fixed** | Backslash, drive-prefix and dot-prefixed drive controls passed on macOS across applicable modes, including comparison and side inventory IDs, rooted relocation, portable paths and supplied facts. The earlier ledger records the native Windows run. [Identity tests](../../change-detection/lib/tests/l1/root_interpretation.rs), [review 4 verification](review-4.md#verification-and-spec-coverage) | None. |
| R4-F3 — Inherited dependency diagnostics point to the wrong manifest field or span | R4-F3.1–.9 | **verified fixed** | Source conflicts, omitted locator keys, direct and inherited fields, both comparison directions and the distinction between declaration and consumer locations pass. The separate lockfile control checks the correct diagnostic path and field. R6-F5 checks a value on a different line from its record header. [Public matrix](../../change-detection/lib/tests/l1/robustness.rs), [CLI wiring](../../change-detection/cli/tests/l1/loaders.rs) | None of the original cases remains. |

## Verification and spec coverage

`just test` ran 544 Level 1 tests on macOS. All passed, zero were skipped,
and none reached five seconds. Nextest execution took 12.682 seconds.
`just lint` passed for both crates. `just check-tier-coverage change-detection`
found zero stranded tests. Both packages declare their consolidated Level 1
target and include the new modules. The changed caller skill published to a
temporary directory with verified links and a byte-identical bundled schema.

| User-facing requirement | Verification level and evidence | Result |
|---|---|---|
| Compare captured disk, index and committed bytes, including unborn state, conflicts, changed reads and failed Git objects | Level 1 public Git fixtures, injected read failures and CLI exit/stream tests | Appropriate. Captured failures and supported limits remain distinct. |
| Preserve byte-native paths, unique renames, ambiguous rename candidates, mode changes, symlinks and gitlinks | Level 1 public capture fixtures, including Git objects for paths that may not materialize on a host | Appropriate. R6-F4 concerns test analysis after capture. |
| Report structural config changes, locations and uncertainty, with raw values and source credentials omitted | Level 1 public loader matrix and JSON/plain CLI controls | Appropriate. R6-F5 improves the location in a Cargo-specific diagnostic. |
| Report Rust declarations, test identities, file-local relationships and limits for other references | Level 1 public Rust and Cargo-context fixtures, extraction tests and direct CLI checks | Declaration, mixed-role, reference, cycle and parse-sharing controls passed. R6-F3 and R6-F4 cover wrong or missing target and test identities. |
| Derive Cargo ownership and inheritance from each side, and report lockfile resolution and downstream effects | Level 1 public fixtures and direct CLI checks with offline Cargo fixture controls | The graph and existing shape tests passed. R6-F1 and R6-F2 cover wrong edge and membership decisions. R5-F4 and R6-F5 cover diagnostic gaps. |
| Match documentation declarations, including unchanged or removed metadata and manifest or deleted inputs | Level 1 public fixtures, native path-interpretation tests, and Sniff compatibility checks | Appropriate. |
| Bind matching test-input facts and retain the planner and evidence behavior | Level 1 public fact-binding, declared-input and read-only capture tests, plus inspection of the CLI and library entry points | Appropriate. The implementation stops at the advisory report. |

The contract concerns records, streams and exit codes, so Level 1 can observe
it directly. The feature has no keyboard, focus, or terminal-emulator rendering
requirements. [Library tests](../../change-detection/lib/tests/l1/main.rs),
[CLI tests](../../change-detection/cli/tests/l1/main.rs)

## Input Robustness Matrix

A rejected document or field produces a located diagnostic when a text
location exists. A limit describes facts that cannot be established, and
independently valid observations stay available. Analysis runs no repository
code and publishes no evidence.

- TOML, JSON, and YAML share the parsed value representation. Each format has
  its own loader. I checked the public duplicate-key, trailing-content and
  native syntax tests. YAML's two suffixes share its loader. Markdown uses a
  fenced frontmatter reader with additional fence and span tests. JSON and
  YAML null are valid generic values. TOML rejects null syntax. Empty
  mappings, arrays, and strings keep their type in generic configuration.
- Cargo applies shared validators to those TOML values. Absent fields get
  their declared defaults, including auto-discovery and alias-based package
  names. An omitted lockfile source identifies a local package. An explicit
  empty list remains valid for the fields allowing it. Rejected scalar or
  collection values cannot establish facts that depend on those values.
  Valid siblings and independent declarations stay visible.
- Markdown accepts an absent `blast_radius` or an explicit empty list with
  zero matches. Null, an empty entry, wrong field types, and mixed or
  all-invalid entries are diagnosed. Valid sibling paths still match.
- I traced the field validators and their consumers for `#[serde(default)]`,
  `Option`, `filter_map`, `unwrap_or_default`, and `.ok()`. The findings
  below cover where a valid or rejected value is misused after loading, and
  where a written value's span is dropped. The target and lockfile tables
  give the affected shape outcomes and controls. [Public loader and field matrix](../../change-detection/lib/tests/l1/robustness.rs),
  [CLI loader tests](../../change-detection/cli/tests/l1/loaders.rs),
  [manifest-region tests](../../change-detection/lib/tests/l1/manifest_regions.rs)

## Unblocked Findings

### R6-F1 (high): Edition-2024 dependency tables Cargo rejects can still establish internal links

**Authority — spec.** The dependency contract requires side-local paths and
membership from captured declarations, with gaps surfaced when a path cannot
be resolved. The plan's Cargo rule says to “admit only the unambiguous
internal manifest target.” An edition-2024 workspace member changed from
`[dev-dependencies]` to `[dev_dependencies]` receives a located diagnostic
while the rejected table still enrolls its path target and produces a reverse
effect. Offline `cargo metadata --no-deps` rejects that manifest. [Spec dependencies](spec.md#dependencies),
[plan, rule 9](plan.md), [dependency eligibility](../../change-detection/lib/src/cargo.rs#L237),
[workspace traversal](../../change-detection/lib/src/cargo/workspace.rs#L99)

The defect class is losing a table's semantic rejection before consumers
decide whether its entries establish an internal path link.

I used the public Cargo identity fixture's virtual workspace, explicit consumer
and implicit path member. I changed the spelling of one table and edited the
target source to make the effect visible. `change repo --staged --json`
reported the target as `member` and a `cargo_declared` effect on both sides,
with no manifest dependency change.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R6-F1.1 | Root-level dev table | `dev_dependencies` in edition 2024 | Located rejection, then usable link. | Retain the diagnostic and withhold the link on that side. |
| R6-F1.2 | Root-level build table | `build_dependencies` in edition 2024 | Same result. | Same rule for build dependencies. |
| R6-F1.3 | Target-conditioned dev table | `target.'cfg(unix)'.dev_dependencies` | Same result with a conditioned effect. | A condition does not make the rejected link usable. |
| R6-F1.4 | Target-conditioned build table | `target.'cfg(unix)'.build_dependencies` | Same result, including through `edition.workspace = true` and an inherited path dependency. | Apply the same edition decision to direct and inherited children. |
| R6-F1.5 | Automatic membership | Target absent from explicit members and reachable only through the rejected table | New-side target remains `member`. | Withhold membership inferred solely from that table. Retain independently proven membership. |
| R6-F1.6 | Manifest comparison and reverse effects | One table spelling changes with the path and target name unchanged | The semantic record does not change. Both sides emit the reverse effect. | Keep the old proven link and expose the new region's uncertainty. Avoid inferring a removal solely from unreadable entries. |
| R6-F1.7 | Accepted tables and unreadable shapes | Canonical spellings, edition-2021 legacy spellings, and public wrong-type table controls | Clean. Accepted variants keep their links. Wrong-type regions already carry uncertainty. Normal and workspace-definition tables have no underscore alias. | Preserve accepted links and independent facts. |

Share table eligibility with automatic membership and dependency resolution.
Use the validated edition from the captured manifest or its workspace. Reuse
the existing unreadable-region behavior when a table is rejected. Keep the
table-level diagnostic and valid declarations in other tables. [Manifest table parser](../../change-detection/lib/src/cargo/manifest.rs#L423),
[reverse edge projection](../../change-detection/lib/src/cargo.rs#L392)

### R6-F2 (high): Ignored member keys erase valid inherited Cargo path links

**Authority — spec.** The report derives path links and membership “including
… inherited dependency declarations” from each side's captured manifests.
For a member using `workspace = true`, Cargo derives the source and package
from its workspace definition. Adding a member-side `path`, `git`, or
`package` field makes Change Detection discard that proven link. This is a
regression from the added R5-F3.9 guard, which treats member-side input as
load-bearing even when Cargo ignores it. [Spec dependencies](spec.md#dependencies),
[inherited target filter](../../change-detection/lib/src/cargo/deps.rs#L517)

The defect class is invalidating a chosen inherited source because a field
outside that source was written on the consumer.

In the public inheritance fixture's layout I used an explicit workspace
member inheriting a local `core` dependency. I added one member key and
changed `core/src/lib.rs` to exercise reverse effects. For each of the six
member key names below, offline `cargo metadata --no-deps --format-version 1`
accepted the manifest and showed the dependency's path to the same `core`
package. I also checked the wrong-type variants of the three keys in the new
guard.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R6-F2.1 | Member-side path | `path = "other"` or `path = 123` with a valid inherited path | Report loses the new-side internal target. Cargo keeps the inherited path. | Keep the inherited target. Locate the written field's diagnostic where applicable. |
| R6-F2.2 | Member-side Git source | A Git URL or `git = 123` | Same loss. Cargo still uses the local workspace definition. | Keep the inherited target. |
| R6-F2.3 | Member-side package name | `package = "other"` or `package = 123` | Same loss. Cargo keeps the workspace package name. | Keep the inherited target and name. |
| R6-F2.4 | Other ignored member fields | One of `registry`, `registry-index`, or `version` | Target, membership and both effects survive. Cargo also uses the inherited path. | Preserve this decision for ignored fields. |
| R6-F2.5 | Membership and reverse effects | Only the inherited path can enroll `core` | Adding any key in .1–.3 makes ownership `unestablished` and removes the new-side effect. | Both consumers should retain the proven path. |
| R6-F2.6 | Actual declaring source and inheritance selector | Direct `path` with competing `git`, or invalid package/selector on the workspace definition | Clean. The prior public probes still reject these load-bearing fields and withhold their effects. | Keep the workspace-definition and direct-declaration checks. |

Resolve through the workspace definition once the member's inheritance
selector is valid. Keep any authored-field diagnostics independent of that
resolution. The report can keep established path facts without adding a
schema field or consulting Cargo in production. [Resolver](../../change-detection/lib/src/cargo/deps.rs#L236),
[workspace enrollment](../../change-detection/lib/src/cargo/workspace.rs#L99)

### R6-F3 (high): Rejected Cargo target settings still produce named test targets

**Authority — spec and verification plan.** The spec says to identify tests
by target “when those are known.” The plan's Cargo matrix says “validate
string spelling or shape before defaults” and assigns the auto-discovery
default to an omitted boolean. Changing `autotests` to `"false"` diagnoses
the value while the test result still treats conventional discovery as
established. [Spec tests and coverage](spec.md#tests-and-coverage),
[plan input matrix](plan.md), [target discovery](../../change-detection/lib/src/cargo/targets.rs#L74)

The defect class is applying conventional target defaults after rejecting
settings that control whether those targets exist or name their roots.

I used the public target fixture's conventional roots and changed the body
of a test on each root so the report had to assign a target. Each manifest
probe edited one discovery input. I compared missing, valid, invalid, and
explicitly empty shapes as applicable.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R6-F3.1 | Auto flags for lib, bin, example, test and bench | Each of `autolib`, `autobins`, `autoexamples`, `autotests`, `autobenches` set to `"false"` and `""` | Each gets `invalid_field` and yields its conventional named target on the rejected side, with no target limit. | Keep the diagnostic and report uncertain automatic discovery on that side. |
| R6-F3.2 | Boolean controls | Omitted, `true`, and `false`, with known roots | Clean. The first two give the expected candidates. `false` removes the conventional identity on that side. TOML has no null boolean. | Preserve defaults and explicit settings. |
| R6-F3.3 | Explicit library table and ordinary target lists | `lib = false` and each of `bin`, `example`, `test`, and `bench` with a whole-field integer, an integer-only list, and an empty list | Invalid forms emit the manifest limit but fall back to an established conventional target. Empty arrays are valid and auto-discover normally. | Preserve the empty/absent behavior and carry invalid configuration through discovery. |
| R6-F3.4 | Mixed list and explicit target identity | Mixed invalid element plus a valid explicit sibling, or an explicit `[[test]]` with the conventional name or path and the other field rejected | The valid sibling survives, but the ambiguous conventional identity still gets published. | Keep independently named roots and withhold a conventional root when a rejected entry could override it. |
| R6-F3.5 | Edition-dependent automatic discovery | Explicit nonconventional test plus conventional test, with `2015`, `2021`, unknown string and wrong-type edition | The valid editions differ as expected. Both unknown editions use the later-edition behavior despite the unresolved choice. | Use known edition semantics. Carry uncertainty where the edition changes the discovery answer. |
| R6-F3.6 | Explicit controls and projection into test reporting | Valid named test beside malformed `autotests`, and a modified test at the conventional root | The explicit target survives. The conventional target reaches the test record with a root module, masking the invalid setting. Invalid build-script shape already avoids its conventional fallback. | Preserve the explicit target. Propagate uncertainty to the test candidate and target limit for the affected conventional root. |

Carry the validator's outcome through discovery and preserve the result of
independent explicit declarations. Exercise the result through `analyze` and
keep one CLI control. The existing loader assertions verify the diagnostic
alone and miss the target consequence. [Target field reader](../../change-detection/lib/src/cargo/manifest.rs#L576),
[Rust context](../../change-detection/lib/src/cargo.rs#L329),
[existing matrix](../../change-detection/lib/tests/l1/robustness.rs#L1363)

### R6-F4 (high): Rust test identities can disappear or be attributed to the wrong side

**Authority — spec.** The report retains old and new identities where
available and identifies tests by package, target, module and declaration
“on each side.” Renaming `tests/probe.rs` to `tests/smoke.rs` changes the
conventional Cargo target, but produces no test change. Renaming an explicit
target while modifying its test body produces two `modified` records, both
claiming both paths, with no indication which target was old or new.
[Spec report boundary](spec.md#outcome-and-delivery-boundary),
[spec tests and coverage](spec.md#tests-and-coverage),
[test comparison](../../change-detection/lib/src/source/compare.rs#L257)

The defect class is using declaration-text pairing as the test identity
comparison, losing changes in the package, target or module context.

I used the public rename and mixed-role fixtures, keeping the same test
name. A path-only move preserves the declaration. For changed-body cases I
modified one identity input in the manifest while changing one assertion.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R6-F4.1 | Conventional integration test target | Exact `tests/probe.rs` → `tests/smoke.rs` rename | One unchanged declaration and zero test changes. | Report the old and new known target identities on their respective sides. |
| R6-F4.2 | Module context | Move `src/probe.rs` to `src/smoke.rs` and update the corresponding `mod` declaration | The contained test has no test change even though its module name changed. | Report the old and new module identities. |
| R6-F4.3 | Target/package identity and output projection | Modify a test while renaming its explicit target, or while changing the package name | Each identity gets a `modified` record with both paths. A consumer cannot tell which identity belongs to which side. | Clearly attribute each identity to the side that establishes it. |
| R6-F4.4 | Stable identity controls | Exact file move with unchanged explicit target name or `#[path]` module alias, and an ordinary body edit with stable ownership | Clean. The moves report no test identity change. The body edit gives one `modified` record. | Preserve those outcomes. |
| R6-F4.5 | One-sided declaration and unknown context | Remove a `#[test]` attribute, move into or out of the Rust domain, or use the public unknown-target fixture | Clean for these cases. The attribute and domain changes yield one-sided test records. Unknown context is represented explicitly. | Preserve these cases and avoid inferring an identity's absence from an unknown side. |

Compare candidate identities for Rust file pairs already selected for
analysis. Keep byte-identical declarations paired. The existing `added`
and `removed` records can carry identities proven only on one side, while
an ordinary `modified` record can represent a body edit to a stable
identity. Use the existing unknown-context limits for uncertain pairings.
Add a Level 1 check for same-domain renames and for a changed body with
different side-local identities. [Test record fields](../../change-detection/lib/src/report.rs#L822)

### R5-F4 (medium): Cargo dependency diagnostics can point away from the written field

**Authority — spec.** Diagnostics report the affected side and “path or
location when known.” The remaining part of R5-F4.8 concerns an authored
edition-2024 member field. The edition rejects the legacy spelling
`default_features` even when a workspace definition is missing or its
default-feature value is already malformed. The current control flow lets
the inherited lookup suppress the member's own diagnostic. [Spec diagnostics](spec.md#library-cli-and-planner-boundaries),
[member validation](../../change-detection/lib/src/cargo/deps.rs#L265)

The remaining instance of the earlier class is a known field spelling and
value location that never reaches semantic validation. I added
`default_features = true` to a multiline member declaration using
`workspace = true`, once for each workspace state.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R5-F4.8 | Inherited legacy spelling without a usable definition | No matching definition, or matching definition with wrong-type `default-features` | Missing definition yields no member diagnostic. A malformed definition yields just its own shape diagnostic. The member value is on line 8, column 20. | Emit the authored member field and value location independently. Preserve the existing workspace diagnostic or inheritance limit. |

The valid-definition controls locate the member’s legacy boolean for both
workspace defaults. A wrong-type member `version` gets one value diagnostic.
The original .1–.7 cases pass.

Validate the member's legacy spelling before resolving inherited defaults.
Keep the effective default-feature result unknown when either input prevents
resolution. One public fixture with the existing valid case and the two
remaining shapes is sufficient.

### R6-F5 (medium): Cargo lockfile diagnostics point to record headers instead of written values

**Authority — spec.** Diagnostics include a “path or location when known,”
and the Cargo plan requires a located diagnostic when a locator cannot be
sanitized. In a multiline `[[package]]` record, changing its `source` to an
unparseable locator produces `Cargo.lock:3:1` at the record header, although
the parser has the value's span on line 6. The plain report points to the
same header. [Spec diagnostics](spec.md#library-cli-and-planner-boundaries),
[lockfile reader](../../change-detection/lib/src/cargo/lock.rs#L215)

The defect class is substituting the enclosing record's span for the
available span of the field named by a diagnostic.

I used the version-4 lockfile shape from the public robustness fixture with
one package record and compared each single-field edit in the shipped CLI.
The legacy form uses that same record shape under `[root]`.

| Child ID | Site | Shape tested | Observed result | Expected result |
|---|---|---|---|---|
| R6-F5.1 | Current package-row locator | Unparseable registry source on line 6, on the old and new sides | `locator_omitted` has the correct side, field and index. JSON and plain output point to line 3, column 1. | Use the source value span. Keep the locator redacted. |
| R6-F5.2 | Current record shape validation | Empty and wrong-type `name`, `version`, or `source` on separate lines | All point to the header. Omitted name/version correctly fall back to the record. Omitted source produces a local row. | Locate each rejected written value and preserve absence behavior. |
| R6-F5.3 | Legacy root record | The same shape edits and unparseable locator in `[root]` | Same result at line 1, column 1, without a package index. | Use field spans and retain the legacy field path. |
| R6-F5.4 | Whole fields, elements, and record-level warnings | Wrong top-level version, wrong package-list type, malformed list element, duplicate package row and missing required field | Clean. The first three locate their own values. A duplicate row and a missing member legitimately locate the record. Valid and absent-source controls remain sound. | Preserve those locations and the lockfile uncertainty decisions. |
| R6-F5.5 | Manifest source diagnostics and CLI projection | Direct and inherited multiline locator tests, plus the lockfile JSON/plain probe | Manifest values already point to the authored field. The CLI uses the lockfile location supplied by the reader. | Fix attribution at the lockfile reader. |

Use the existing TOML member span for a written lockfile field. Fall back
to the row span for a missing field or a row-level diagnostic. Assert a
multiline value location through the public report and keep one plain
wiring case.

## Blocked Findings

None. The recommended repairs use the existing report model and stay within
the advisory scope.

## Recurrence

- **R6-F1** is a newly found sibling of **R5-F3** (rejected declarations
  establishing a path edge) and **R1-F4** (discarding validation state).
  The R5-F3 sweep checked source and package fields but missed the edition
  check on the table containing the declaration. That check reaches
  automatic membership, effective facts and reverse effects. The R5-F4
  repair fixed its location. [Review 5 path finding](review-5.md#r5-f3-high-rejected-cargo-dependencies-can-establish-membership-or-a-dependency-edge)
- **R6-F2** is a regression introduced by the extra member-side guard in
  the R5-F3 repair. The sweep needed one Cargo-produced control for what
  the consumer writes beside `workspace = true`, before using those
  keys to decide a path and membership. The rejected direct and workspace
  definitions still pass their original checks. [Review 5 ledger](log.md#finding-ledger-4)
- **R6-F3** is a newly found sibling of **R1-F4**. The earlier check for
  a target-list diagnostic and limit stopped before conventional discovery
  and the test records that publish a target. The sweep now follows both
  the declaration list and the auto flags through that decision.
  [Review 1 validation finding](review-1.md#r1-f4-medium-cargo-validation-failures-become-authoritative-empty-or-missing-facts)
- **R6-F4** is a newly found sibling of **R5-F2** in the Rust test
  consumer. The earlier sweep fixed one-sided eligibility at an extension
  change. It should also have checked whether the analyzer used both paths
  when they stay in the same domain and give the test different identities.
  [Review 5 rename finding](review-5.md#r5-f2-high-renames-can-hide-analysis-required-by-one-of-the-two-paths)
- **R5-F4.8** remains partially fixed. **R6-F5** is a newly found sibling of
  **R5-F4** and **R4-F3**, whose location sweeps checked manifest fields but
  treated the independent lockfile source as a clean control. A multiline
  record distinguishes its own span from the field's span. Both repairs can
  reuse existing parsed spans and validation. [Review 5 location finding](review-5.md#r5-f4-medium-cargo-dependency-diagnostics-can-point-away-from-the-written-field),
  [review 4 location finding](review-4.md#r4-f3-medium-inherited-dependency-diagnostics-point-to-the-wrong-manifest-field-or-span)

## Implementation-record corrections

I corrected the repair record's description of member-side inheritance keys
and the claim that every edition-2024 inherited legacy default-feature field
is diagnosed. The dated note records the offline Cargo and shipped CLI
evidence and clarifies the separate lockfile location defect. I also
corrected the initial implementation record’s claim about wrong-type
booleans after reproducing conventional target discovery for all five
auto flags. [Repair record](log.md#record-corrections-2026-11-28-review-6),
[initial implementation record](implementation-log.md#record-correction-2026-11-28-review-6)
