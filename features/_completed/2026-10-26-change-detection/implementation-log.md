---
spec: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/spec.md
plan: /Volumes/coding/rusty-biscuit/features/2026-10-26-change-detection/plan.md
implemented_by: claude/opus
started_phase: '1'
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1:
- change-detection/docs/report.md
- change-detection/docs/change-report-v1.schema.json
skills_files_updated_during_phase_1: []
packages:
- change-detection
- change-detection-cli
- sniff
- tree-hugger
source_files_during_phase_2:
- Cargo.lock
- Cargo.toml
- change-detection/cli/Cargo.toml
- change-detection/cli/src/args.rs
- change-detection/cli/src/main.rs
- change-detection/cli/src/render.rs
- change-detection/cli/tests/l1/cli.rs
- change-detection/cli/tests/l1/main.rs
- change-detection/cli/tests/l1/test_layout.rs
- change-detection/justfile
- change-detection/lib/Cargo.toml
- change-detection/lib/src/capture.rs
- change-detection/lib/src/capture/identity.rs
- change-detection/lib/src/capture/rows.rs
- change-detection/lib/src/capture/snapshot.rs
- change-detection/lib/src/capture/tests.rs
- change-detection/lib/src/capture/worktree.rs
- change-detection/lib/src/cargo.rs
- change-detection/lib/src/cargo/deps.rs
- change-detection/lib/src/cargo/locator.rs
- change-detection/lib/src/cargo/lock.rs
- change-detection/lib/src/cargo/manifest.rs
- change-detection/lib/src/cargo/paths.rs
- change-detection/lib/src/cargo/shape.rs
- change-detection/lib/src/cargo/targets.rs
- change-detection/lib/src/cargo/tests.rs
- change-detection/lib/src/cargo/workspace.rs
- change-detection/lib/src/config.rs
- change-detection/lib/src/config/json_loader.rs
- change-detection/lib/src/config/tests.rs
- change-detection/lib/src/config/toml_loader.rs
- change-detection/lib/src/config/yaml_loader.rs
- change-detection/lib/src/documentation.rs
- change-detection/lib/src/documentation/frontmatter.rs
- change-detection/lib/src/documentation/tests.rs
- change-detection/lib/src/impact.rs
- change-detection/lib/src/lib.rs
- change-detection/lib/src/report.rs
- change-detection/lib/src/side.rs
- change-detection/lib/src/source.rs
- change-detection/lib/src/source/compare.rs
- change-detection/lib/src/source/facts.rs
- change-detection/lib/src/source/tests.rs
- change-detection/lib/tests/l1/analyze.rs
- change-detection/lib/tests/l1/main.rs
- change-detection/lib/tests/l1/test_layout.rs
- justfile
- sniff/lib/src/filesystem/docs.rs
- sniff/lib/src/filesystem/git/committed_tree.rs
- sniff/lib/src/filesystem/git/comparison.rs
- sniff/lib/src/filesystem/git/mod.rs
- sniff/lib/tests/l1/committed_tree.rs
- sniff/lib/tests/l1/comparison.rs
- sniff/lib/tests/l1/main.rs
- tree-hugger/lib/src/file/captured.rs
- tree-hugger/lib/src/file/mod.rs
- tree-hugger/lib/src/file/source_file.rs
- tree-hugger/lib/src/lib.rs
- tree-hugger/lib/tests/l1/captured_rust.rs
- tree-hugger/lib/tests/l1/main.rs
docs_updated_during_phase_2:
- change-detection/docs/report.md
- sniff/docs/sniff-library-architecture.md
- tree-hugger/docs/library.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/sniff/remote-and-repository.md
- .claude/skills/tree-hugger/api-reference.md
decisions_for_review:
- |-
  Report schema details the plan left open. The plan fixed the twelve
  top-level keys, the path encoding, the file kinds and the relationship
  origins; I chose the rest: changed lines outside any declaration live on
  the file row (`unassigned_ranges`) rather than as fake declaration
  records; a byte-only config edit is a `config_changes` record with
  `change: bytes_only` and an empty key; each file row names the analysis
  that ran (`analysis`); Cargo states that cannot be established are the
  string "unestablished" beside true/false; written-vs-effective dependency
  fields are a `declared_fields` list rather than two parallel objects;
  manifest and lockfile dependency records share one array, told apart by a
  `record` field; indirect effects list their middle steps in `via`; a
  location's end is optional because the JSON locator returns only a start;
  digests are bare 64-character hex with no algorithm prefix; and every
  object forbids unknown keys so a raw value or clock cannot slip in.
  Alternatives: separate arrays for lock rows, prefixed digests
  ("blake3:..."), or open objects for forward compatibility. Changing any
  of these means editing the schema, report.md and its examples now, and
  the Phase 2 serde types if Phase 2 has already landed.
- |-
  Savings-study input set. The plan lists exactly where to look for saved
  plans and reports. A further store, the per-host cross-check evidence in
  the user's home directory (3 revisions, 23 completion records, 24 L1
  reports), was observed but not admitted, because those records name a
  commit but no saved plan, so they cannot show which tests the planner
  still ran after reuse or what the change was compared against. Admitting
  them would still leave zero usable plans, so the verdict
  (insufficient-data) is the same either way. Reversing this only matters
  for a future rerun of the study, which the ruling assigns to a new spec.
- |-
  Test and lint gates skipped. The instructions say to skip only when the
  scope calculator over the whole uncommitted tree selects no package, on
  the premise that the uncommitted tree is exactly this phase's work. Here
  it is not: 207 of 211 uncommitted paths are earlier, unrelated CI-planner
  edits, and over the whole tree the calculator selects 8 packages. Over
  this phase's own five files it selects none (documentation only). I
  treated the phase as scope-exempt rather than running eight packages'
  suites against someone else's unfinished work. The alternative is to run
  those suites; that would test work outside this phase and could fail for
  reasons this phase cannot fix. Nothing needs redoing if the reviewer
  disagrees beyond running those suites.
- |-
  Markdown frontmatter has its own strict YAML loader. The plan says the
  two YAML file suffixes and Markdown's YAML payload share one loader. The
  documentation work was done in parallel with the configuration work, so it
  wrote a private strict loader (documentation/frontmatter.rs) next to the
  configuration one (config/yaml_loader.rs). Both reject duplicate keys,
  tags, non-string keys and second documents with the same diagnostic codes.
  Alternative: merge them now so the robustness matrix tests one loader.
  Redoing: move the frontmatter path onto config's loader and keep only the
  offset translation; the documentation tests would then also cover it.
- |-
  How a test-input record names its test. The schema's endpoint has no
  target field, so a `test_input` effect's `to` endpoint is a `test` endpoint
  whose `name` is "<target>::<test>" for one exact test, or the target name
  alone for a whole binary, with `evidence.reference_scope` telling the two
  apart; transcluding documents are listed in `via` and in
  `evidence.transclusion`. Alternatives: add a `target` field to the endpoint
  (a schema change), or put the target in `kind`. Redoing: one function in
  impact.rs plus the schema and report.md if a field is added.
- |-
  Test-input records are all-or-nothing per changed path. If any record
  for a path names a reader file, package or transcluding document that does
  not exist on that side, every record for that path is withheld and the
  path gets `test_input_facts_incomplete`; valid records for other paths are
  kept. Supplied reader facts, their coverage checks, and declared Cargo
  source-input candidates skip internal prompt folders. The supplied fact
  producer applies the planner's source-path eligibility restriction.
  Alternative: keep the valid records of a partly invalid path. Redoing:
  one branch in impact.rs.
- |-
  Which hop a multi-step Cargo effect's `conditional` describes. For an
  indirect effect (app -> mid -> core), `conditional` is the declaration
  through which the affected package depends on the previous step (the last
  hop). When one pair is declared several times (normal and dev, or two
  target tables), the smallest declaration is kept so output is stable.
  Alternatives: the first hop, or omitting `conditional` on indirect
  effects. Redoing: one line in impact.rs.
- |-
  A failed read during analysis makes the report partial. When a
  committed object or captured file cannot be read while an analyzer needs
  it (as opposed to during capture), the join changes `completed` to
  `partial` and removes `comparison_id`, so a report with a missing input is
  never presented as a reproducible complete one. Alternative: keep
  `completed` with a diagnostic. Redoing: one block at the end of
  `assemble`.
- |-
  File-level reasons for unanalyzed files. A changed file that is not
  Rust, TOML/JSON/YAML or Markdown gets `unsupported_language` (analysis
  `source`) when its suffix is a recognized programming language (Python,
  JavaScript/TypeScript, Go, Java, C/C++, Ruby, shell, Swift, Kotlin) and
  `unsupported_format` (analysis `config`) otherwise, matching report.md's
  `.txt` example. Per-file change analysis skips `unchanged_on_disk` rows.
  Independent scans can still attach limits to those paths, including
  unresolved documentation declarations. Alternative: use a language
  detector such as Sniff's hyperpolyglot. Redoing: `is_other_source_language`
  in lib.rs.
- |-
  The `change --json` output and the CLI's conflict check. The JSON report
  is pretty-printed, and because Clap misses `--json` and `--plain` given on
  opposite sides of `repo`, the CLI checks that pair itself and reports it as
  a Clap argument-conflict error (exit 2). Alternative: compact JSON. Redoing:
  one serializer call in render.rs.
- |-
  Conceptual guide placed in a new page. The plan asked for the
  comparison modes, schema and exit meanings, evidence and limits, and a
  Mermaid capture-to-report flow, listing report.md among the pages to
  complete. I put that material in a new docs/overview.md and kept
  report.md as the field-by-field report reference, linking the two.
  Alternative: one long report.md. Redoing: move overview.md's sections
  into report.md and repoint the README and caller-skill links.
- |-
  Analyzer version not bumped for the two Phase 3 loader fixes. YAML
  parser diagnostics on decoded input carry a text location. Rejection at
  UTF-8 decoding carries the file path only. A malformed lockfile `root`
  value no longer reads as an empty lockfile. Both fixes change
  report output for those inputs, but the package has never been released,
  so I left ANALYZER_VERSION unchanged. Alternative: bump it so reports
  from before and after the fixes cannot share an identity. Redoing: one
  constant and the identity examples in report.md.
- |-
  Initial Cargo field decisions, updated after the first review repair.
  Invalid dependency `features` now produce `"unestablished"`, including a
  list containing an invalid element, with a located diagnostic. The schema
  supports this state. An unrecognized `edition`
  spelling is treated as an unknown edition without a diagnostic, so that
  future editions are not flagged. The feature-list alternative was
  implemented in the first review repair; diagnosing unknown editions
  remains an alternative requiring a Cargo package-validator change.
completed_phase: 3
source_files_during_phase_3:
- change-detection/cli/tests/l1/loaders.rs
- change-detection/cli/tests/l1/main.rs
- change-detection/justfile
- change-detection/lib/src/cargo/lock.rs
- change-detection/lib/src/config/yaml_loader.rs
- change-detection/lib/tests/l1/analysis.rs
- change-detection/lib/tests/l1/analyze.rs
- change-detection/lib/tests/l1/capture.rs
- change-detection/lib/tests/l1/common.rs
- change-detection/lib/tests/l1/main.rs
- change-detection/lib/tests/l1/robustness.rs
- sniff/lib/src/filesystem/git/comparison.rs
docs_updated_during_phase_3:
- change-detection/docs/report.md
- docs/dependencies.md
- sniff/docs/sniff-library-architecture.md
docs_created_during_phase_3:
- change-detection/README.md
- change-detection/docs/cli.md
- change-detection/docs/overview.md
- change-detection/docs/dependencies.md
skills_files_updated_during_phase_3:
- .claude/skills/change-detection/SKILL.md
- .claude/skills/os/SKILL.md
- change-detection/docs/use-skills/use-change-detection/SKILL.md
- change-detection/docs/use-skills/use-change-detection/cli.md
- change-detection/docs/use-skills/use-change-detection/overview.md
- change-detection/docs/use-skills/use-change-detection/report.md
source_code:
- Cargo.lock
- Cargo.toml
- change-detection/cli/Cargo.toml
- change-detection/cli/src/args.rs
- change-detection/cli/src/main.rs
- change-detection/cli/src/render.rs
- change-detection/cli/tests/l1/cli.rs
- change-detection/cli/tests/l1/loaders.rs
- change-detection/cli/tests/l1/main.rs
- change-detection/cli/tests/l1/test_layout.rs
- change-detection/justfile
- change-detection/lib/Cargo.toml
- change-detection/lib/src/capture.rs
- change-detection/lib/src/capture/identity.rs
- change-detection/lib/src/capture/rows.rs
- change-detection/lib/src/capture/snapshot.rs
- change-detection/lib/src/capture/tests.rs
- change-detection/lib/src/capture/worktree.rs
- change-detection/lib/src/cargo.rs
- change-detection/lib/src/cargo/deps.rs
- change-detection/lib/src/cargo/locator.rs
- change-detection/lib/src/cargo/lock.rs
- change-detection/lib/src/cargo/manifest.rs
- change-detection/lib/src/cargo/paths.rs
- change-detection/lib/src/cargo/shape.rs
- change-detection/lib/src/cargo/targets.rs
- change-detection/lib/src/cargo/tests.rs
- change-detection/lib/src/cargo/workspace.rs
- change-detection/lib/src/config.rs
- change-detection/lib/src/config/json_loader.rs
- change-detection/lib/src/config/tests.rs
- change-detection/lib/src/config/toml_loader.rs
- change-detection/lib/src/config/yaml_loader.rs
- change-detection/lib/src/documentation.rs
- change-detection/lib/src/documentation/frontmatter.rs
- change-detection/lib/src/documentation/tests.rs
- change-detection/lib/src/impact.rs
- change-detection/lib/src/lib.rs
- change-detection/lib/src/report.rs
- change-detection/lib/src/side.rs
- change-detection/lib/src/source.rs
- change-detection/lib/src/source/compare.rs
- change-detection/lib/src/source/facts.rs
- change-detection/lib/src/source/tests.rs
- change-detection/lib/tests/l1/analysis.rs
- change-detection/lib/tests/l1/analyze.rs
- change-detection/lib/tests/l1/capture.rs
- change-detection/lib/tests/l1/common.rs
- change-detection/lib/tests/l1/main.rs
- change-detection/lib/tests/l1/robustness.rs
- change-detection/lib/tests/l1/test_layout.rs
- justfile
- sniff/lib/src/filesystem/docs.rs
- sniff/lib/src/filesystem/git/committed_tree.rs
- sniff/lib/src/filesystem/git/comparison.rs
- sniff/lib/src/filesystem/git/mod.rs
- sniff/lib/tests/l1/committed_tree.rs
- sniff/lib/tests/l1/comparison.rs
- sniff/lib/tests/l1/main.rs
- tree-hugger/lib/src/file/captured.rs
- tree-hugger/lib/src/file/mod.rs
- tree-hugger/lib/src/file/source_file.rs
- tree-hugger/lib/src/lib.rs
- tree-hugger/lib/tests/l1/captured_rust.rs
- tree-hugger/lib/tests/l1/main.rs
documentation:
- change-detection/README.md
- change-detection/docs/change-report-v1.schema.json
- change-detection/docs/cli.md
- change-detection/docs/dependencies.md
- change-detection/docs/overview.md
- change-detection/docs/report.md
- docs/dependencies.md
- sniff/docs/sniff-library-architecture.md
- tree-hugger/docs/library.md
phase_result:
  phase: 3
  status: complete
  checks:
  - command: just test (change-detection/)
    outcome: passed
    evidence: 372 tests passed (lib + CLI), none at or above 5.0s
  - command: just lint (change-detection/)
    outcome: passed
    evidence: clippy -D warnings clean for change-detection and change-detection-cli
  - command: just check-tier-coverage change-detection
    outcome: passed
    evidence: 0 stranded
  - command: just test (sniff/)
    outcome: passed
    evidence: 3664 passed, 35 skipped, none at or above 5.0s
  - command: just lint (sniff/)
    outcome: passed
    evidence: clean
  - command: cargo nextest run -p test-toolkit --test ci_workflow_contracts; darkmatter l1 corpus modules
    outcome: passed
    evidence: 330 and 71 passed (narrowed readers of changed docs and skills)
  - command: python3 -I scripts/ci/test_resolved_plan.py; python3 -I scripts/ci/test_evidence_reuse.py
    outcome: passed
    evidence: 138 and 224 tests OK
  - command: just cross-check change-detection --os windows
    outcome: passed
    evidence: 341 passed on attempt 2 (attempt 1 failed one fast-import fixture, fixed)
  - command: just cross-check change-detection-cli --os windows
    outcome: passed
    evidence: 28 passed
  - command: just cross-check sniff --os windows
    outcome: passed
    evidence: 2569 passed, 28 skipped
implemented: true
---

# Implementation Log for 2026-10-26-change-detection (3 phases)

## Resolved boundary

- The feature ends with the advisory `change-detection` library and `change`
  CLI (rulings `test-selection-delivery` and `worth-it-insufficient-data`).
  No planner, verifier, workflow, gate, artifact schema, or
  `2026-11-06-rust-ci-planner` change belongs to it.
- Package manifests are read from the captured tree on each side, never from
  `cargo metadata` (ruling `advisory-manifest-source`).
- The report contract is frozen as schema version 1 in
  `change-detection/docs/report.md` and
  `change-detection/docs/change-report-v1.schema.json`, marked **planned**
  until Phase 3.

## Analysis capability notes

Checked against the current source on 2026-11-27, so Phase 2 starts from
facts rather than the plan's description.

| Plan assumption | Current source | Consequence for Phase 2 |
|---|---|---|
| `TreeFile::query` finishes results through `SymbolQueryResult::finish`, which calls `is_test_file` | Confirmed: `tree-hugger/lib/src/file/query.rs:509` (`pub(crate) fn finish`) calls `extract/flags.rs::is_test_file`, whose Rust rule walks the live filesystem for the nearest `Cargo.toml` | Captured-byte analysis must bypass `finish`; test roles come from side-local Cargo facts instead |
| `analysis::run_query` returns the unfinished index | Confirmed: `analysis/mod.rs:89`, `pub(crate)`; doc says "unfinished (in-file qualified names, no predicate applied)" | The new `TreeFile::captured_rust_analysis()` can call it inside the crate |
| Capabilities `Occurrences`, `Semantics`, `StructuredDocs`, `Reexports`, `Flags` exist | Confirmed in `Capability::ALL` (10 variants; also `Declarations`, `Containment`, `References`, `Diagnostics`, `Metrics`) | Request the listed set; prerequisites pull in `Declarations`/`Containment` |
| An in-memory constructor exists | Not public: `SourceFile::from_identity(path, supplied, language, source)` is `pub(crate)`; every public constructor reads the filesystem | Rule 10's `SourceFile::from_identified_source` is a thin public wrapper over `from_identity` |
| `Confidence::Scoped` marks in-file bindings | Confirmed: `shared/schema_v2/occurrences.rs:56` with `Scoped`, `NameOnly`, `Unresolved` | Only `Scoped` with an in-file target ID becomes `file_local` |
| `SourceFacet`, `RelationFacet`, `visibility.is_test` | Confirmed in `shared/schema_v2/facets.rs` (`SourceFacet` has `declaration_span`, `body_span`, `name_span`, `doc_span`, plus `source_text`/`declaration_text`/`body_text`) | The text fields must never be serialized; only spans are projected. There is no separate header span: header = `declaration_span` minus `body_span` |
| `syntax_diagnostics()` | Confirmed: `file/tree_file.rs:1667`, public | Use only its locations |
| `stable_symbol_key` private | Confirmed (crate-internal `shared`) | Stays private to the neutral-path result |
| Sniff `committed_tree_at`, `read_file(&str)`, `paths()` | Confirmed: `sniff/lib/src/filesystem/git/committed_tree.rs:146/194/253` | Add `entries()` and `read_file_bytes(&[u8])` beside them |
| `resolve_commit_base` | Confirmed `pub(crate)` at `discovery.rs:85` | Expose via `GitRepo::resolve_commit` |
| `parse_blast_radius`, `normalize_blast_radius_path` | Both private (`docs.rs:926`, `docs.rs:950`) | `parse_blast_radius_detailed` lives in the same module |
| Biscuit File locators | `locate_json(text, pointer) -> Option<usize>` (start offset only) in `data_locations.rs:45`; `locate_yaml_value` in `yaml/analyze/locate.rs:122` | JSON locations have a start but no end; the schema's `span.end` is optional for that reason |
| `biscuit_hash` digests | `blake3_hash_bytes -> [u8; 32]`, `blake3_hash_json -> String` (lowercase hex of canonical JSON) | Schema digests are 64 lowercase hex characters |
| `biscuit_file::url::Url`, `biscuit_file::toml_crate` | Confirmed: `biscuit-file/lib/src/lib.rs:241` (`pub use url`) and `:248` (`pub use toml as toml_crate`) | Locator sanitizing and spanned TOML need no direct `url`/`toml` dependency |
| Locked crates | `gix` 0.90.0 (`Repository::dirwalk_iter` present), `cap-primitives` 4.0.3, `similar` 2.7.0, `glob` 0.3.3, `blake3` 1.8.4 | No new third-party crate is required for Phase 2 |

## Verification table

Phase 3 results are summarized here; the detailed checks are recorded under
"Final verification" below.

| Check | Phase | Result |
|---|---|---|
| Report examples validate against `change-report-v1.schema.json` (Draft 2020-12) | 1 | passed: 5 of 5 examples valid, 5 of 5 negative mutations rejected |
| `change-detection` `just test` / `just lint` | 3 | recorded pass; review reran L1: 372 passed, none at or above 5 s |
| Sniff and Tree Hugger L1 and lint for touched packages | 3 | recorded pass in Phase 2 and final verification; not rerun during review |
| Schema validation of fixture reports | 3 | passed in the review's public-API fixture test run |
| Planner/evidence parity checks | 3 | recorded pass in final verification; not rerun during review |
| Hosted CI proof split (Linux/macOS on PR, Windows/WSL2 post-merge) | 3 | pending |

Correction, 2026-11-27 (review 1): this summary still labeled the local
Phase 3 checks pending, although the final verification section recorded
their completion. The reviewer reran `just test` in `change-detection/`
(372 passed, no test at or above 5 s), including the public-API tests that
validate fixture reports against the JSON schema, and
`just check-tier-coverage change-detection` (zero stranded tests). The other
local results above remain the implementer's recorded evidence, not new
review runs. Hosted CI evidence remains pending.

## Phase 1

### Report contract (task "Freeze report contracts")

- Wrote `change-detection/docs/change-report-v1.schema.json` (JSON Schema
  Draft 2020-12) and `change-detection/docs/report.md`, both marked
  **planned**. Top-level keys are exactly the twelve the plan lists, every
  result collection is required (empty is `[]`), `additionalProperties:
  false` throughout so a clock, raw value, or snippet field cannot be added
  silently, and `comparison_id` is required only when `outcome` is
  `completed`.
- `report.md` carries five complete example reports: clean, failed, partial,
  a non-UTF-8 (`hex`) path together with a restored staged path
  (`unchanged_on_disk` + `staging.staged_entry`), and an old-side-only
  `cargo_declared` effect. It documents every enum, the five relationship
  origins, identity generation 1, and the Rust limits of Rules 10–12.
- Verification: the schema passes the Draft 2020-12 meta-schema and all five
  examples validate, using the workspace-locked Rust `jsonschema` 0.55.0 in an
  offline scratch crate under `/tmp/cd-schema-rs` (kept out of the repo;
  `uv run --with jsonschema` hung without network and was stopped). Five
  negative mutations are rejected: `completed` without `comparison_id`, an
  uppercase `hex` path, an extra `elapsed_ms` key, a missing `limits`
  collection, and an `old_value` field on a config change.

### Potential savings study (task "Measure potential savings")

Run on 2026-11-27 on this macOS host, read-only.

| Input | Searched | Found | Usable | Why excluded |
|---|---|---|---|---|
| Resolved plans, `target/ci-local` | all `*.json` | 0 plan documents (Cargo fingerprints only) | 0 | — |
| Resolved plans, `BISCUIT_CI_PLAN_OUT` | env var | unset | 0 | — |
| Resolved plans / completions, `target/nextest/ci-reports` (`BISCUIT_JUNIT_STAGE_DIR` unset) | all files | 0 plans, 0 completion records | 0 | — |
| Plan-shaped files elsewhere under `target/` | `plan.json` | 15 under `target/ci-build-archive-fixture/run-*/` | 0 | fixtures (excluded by rule) |
| Staged JUnit XML, `target/nextest/ci-reports/L1` | `*.xml` | 8 (biscuit-visualized, claudine-cli, darkmatter, darkmatter-cli, evidence-client, repo-deps, simplified-schema, test-toolkit) | 0 | unbound/overwritten: `manifest.jsonl` (292 rows) records package, tier, exit code and duration but no revision, plan digest or cell, and `_stage_junit` overwrites the XML per package/tier |
| R2 report blobs | — | not consulted | 0 | the fallback only fetches XML referenced by bound observations of a usable plan; with zero plans there is no descriptor to fetch, so no credential was loaded and nothing was listed |

Outside the plan's search set, `~/.rusty-biscuit/ci-evidence/` holds
cross-check evidence for 3 revisions (4 environment directories, 23
completion records, 24 L1 XML). These records bind a `head` but no resolved
plan, so they cannot show which cells the planner still executed after
reuse, whether a cell was narrowed, or the comparison base. They were
observed and not admitted; admitting them would still leave zero usable
plans.

- Usable plans: **0** (minimum 2). Usable passing full executed L1 reports:
  **0** (minimum 3 fully mapped). Missing: all paired reports. Excluded: 15
  fixture plans, 8 unbound staged reports.
- Eligible comparisons (changes confined to bodies of named ordinary test
  functions in standalone integration targets): **0 candidates** — none can
  be formed without a plan's base/head.
- Modeled test-process work removed: not computable. Analysis proxy timing:
  not run (below the minimum, as the plan directs).
- Assumptions: compile savings are credited as zero by rule; no selector was
  derived or installed.
- **Verdict: `insufficient-data`.** Under ruling
  `worth-it-insufficient-data`, Phase 4 (planner integration) is closed for
  this feature; the advisory CLI proceeds to Phase 2. The safety replay was
  not run, per Rule 16.

### Gates

- `scripts/ci/affected_scope.py` no longer exists on this branch (the Rust
  planner port replaced it); `ci-planner select` takes the same arguments
  (`ci-planner/docs/overview.md`). Ran from the repository root:
  `target/debug/ci-planner select -- features/2026-10-26-change-detection/{plan,implementation-log,spec}.md change-detection/docs/change-report-v1.schema.json change-detection/docs/report.md`
  → `"packages": []`, `"change_class": "documentation"`.
- The literal porcelain form over the whole working tree (211 paths) selects
  8 packages (`ci-planner`, `ci-planner-cli`, `evidence-client`,
  `evidence-client-cli`, `repo-deps`, `test-toolkit`, `darkmatter`,
  `darkmatter-cli`, class `package`). Every one comes from uncommitted
  CI-planner work that was already modified when this session started; this
  phase edited no source and no file those packages read.
- `just test` and `just lint` were therefore skipped as scope-exempt. There
  is no `change-detection` package yet (Phase 2 scaffolds it), so no area
  recipe exists to run. No source file changed, so no cross-OS check applies.
## Phase 2

### Scaffold (task "Scaffold workspace crates")

- Added `change-detection/lib` (`change-detection`) and `change-detection/cli`
  (`change-detection-cli`, binary `change`) to the root workspace, and
  `change-detection` to the root justfile `areas` list. The area justfile uses
  the shared canonical recipes with the same L1 shape as `evidence-client`.
- `report.rs` holds the serde types for schema version 1 (every object
  `deny_unknown_fields`; optional fields omitted rather than `null`, except
  `test_changes[].module_path`). `side.rs` holds the internal interfaces the
  analyzers share: the per-side `Snapshot` trait (entries plus bounded,
  cached reads), `MemorySnapshot` for unit tests, the `Findings` collector,
  and the Cargo-to-source context types (`ModuleDecl`, `RustFileContext`).
- `lib.rs` exposes `analyze(&AnalysisRequest) -> Report`, `Comparison`,
  `TestInputFacts` and, behind the `test-fixtures` feature, the
  `testing::analyze_with_hooks` capture seam.

### Wave 1 (five parallel tasks)

Each task owned disjoint files and built against the scaffold's interfaces.

- **Capture Git inputs.** Sniff gained `CommittedTreeSnapshot::entries()`
  (byte-keyed `TreeLeaf`s, gitlinks included), `read_file_bytes(&[u8])`,
  `GitRepo::resolve_commit`, `GitRepo::pin_commit_tree` (missing vs
  unreadable objects), and `filesystem/git/comparison.rs` (`pinned_index`,
  `untracked_leaves` over `dirwalk_iter` with ignore rules only,
  `worktree_capabilities`, `gitlink_checkout`, `PinnedObjects`). `paths()`
  and `read_file(&str)` keep their behavior (existing tests unchanged and
  passing). `change-detection/lib/src/capture{.rs,/}` implements the three
  modes, cap-primitives no-follow reads, before/after metadata checks,
  pin rechecks, staging provenance, one-to-one rename pairing, identity
  generation 1, and `CaptureHooks { after_inventory, after_read, fail_reads }`
  for deterministic injection. A release-build capture of this repository
  (~28k leaves) took 0.67 s (commits), 0.72 s (staged), 1.36 s (worktree),
  so `entries()` computes every leaf's BLAKE3 digest once per distinct blob
  id with no interface change.
- **Compare structured data.** `config.rs` (+ TOML/JSON/YAML loaders) and
  `cargo.rs` (+ shape validators, membership, dependency facts, targets and
  module walk, lockfile, locator sanitizing). Sniff's
  `package_area_from_manifest_dir` already existed at
  `sniff::filesystem::repo`, so Sniff was not edited for this task.
- **Compare Rust declarations.** Tree Hugger gained
  `SourceFile::from_identified_source` (infallible: the explicit-language
  path cannot fail) and `TreeFile::captured_rust_analysis()` returning
  `CapturedRustAnalysis` (unfinished index, syntax-error, attribute,
  doc-comment and macro spans, literal module declarations).
  `change-detection/lib/src/source{.rs,/}` pairs and compares declarations.
  Tree Hugger's Rust `SourceFacet.doc_span` is never filled and records omit
  attribute spans, so the captured analysis returns those spans itself.
- **Match documentation declarations.** Sniff gained
  `parse_blast_radius_detailed` / `BlastRadiusParse` /
  `BlastRadiusIssue`; the private `parse_blast_radius` is now a projection
  of it with unchanged results. `change-detection/lib/src/documentation{.rs,/}`
  matches declarations on each side.
- **Implement report command.** `change-detection/cli/src/{main,args,render}.rs`.
  The CLI agent stalled waiting on a lint notification after its files were
  complete (last edit 15:53); I stopped it and finished the task: Clap does
  not see `--json` and `--plain` conflicting across the `repo` subcommand
  for global flags, so `Cli::try_parse_checked` rejects that pair with a
  Clap `ArgumentConflict` error (exit 2); removed an unused import.

### Join (task "Assemble advisory reports")

- `lib.rs::assemble` reads Cargo facts per side, fills owners, chooses the
  analysis per row (Rust, TOML/JSON/YAML, Markdown frontmatter, otherwise
  file level with `unsupported_language` for recognized non-Rust source or
  `unsupported_format`), runs `compare_lockfile` for `Cargo.lock`,
  `compare_manifests`, documentation matching, side-local reverse Cargo
  edges, declared `source-inputs` candidates and test-input binding
  (`impact.rs`). A required read that fails during analysis downgrades
  `completed` to `partial` and drops `comparison_id`. Removed the temporary
  `#![allow(dead_code)]` and the dead items it hid (`ReadOutcome::TooLarge`
  no longer carries an unused size).
- `tests/l1/analyze.rs` exercises the public API in all three modes against
  hermetic Git repositories, validating every report against
  `docs/change-report-v1.schema.json` with `jsonschema::draft202012`:
  commits mode with every analyzer and an old-side-only Cargo effect,
  committed-report equality under a dirtied worktree/index, staged vs
  worktree sides (staged edit undone on disk), failed revision and outside
  a repository, matching old/new test-input facts (embedded, helper via a
  transclusion, removed input), a malformed JSON file keeping its row, and
  a blob-to-symlink replacement analyzing its regular-file side.
- Fixed `report.md`'s owner examples: Sniff's area rule gives a top-level
  package such as `app` no area, so the examples no longer show
  `"area": "app"`; the page now explains the derivation.

### Drift fixes

- `tree-hugger/docs/library.md` ("Analyzing text that is not on disk") and
  `.claude/skills/tree-hugger/api-reference.md` describe the new Tree
  Hugger API. `sniff/docs/sniff-library-architecture.md` gained "Byte-Native
  Comparison Inputs" (capture agent) and "Reading `blast_radius` Metadata in
  Detail"; `.claude/skills/sniff/remote-and-repository.md` was updated by
  the capture agent. The full developer docs, README and skills remain
  Phase 3 work.

### Verification (Phase 2)

| Check | Result |
|---|---|
| `just test` in `change-detection/` | passed: 150 tests (128 lib + 22 CLI), none at or above 5 s |
| `just lint` in `change-detection/` | passed (both packages, `-D warnings`) |
| `just check-tier-coverage change-detection` (repo root) | passed: 0 stranded |
| `just test` in `sniff/` | passed: 3664 tests, 35 skipped, none at or above 5 s |
| `just lint` in `sniff/` | passed |
| `just test` in `tree-hugger/` | passed: 5832 tests, none at or above 5 s |
| `just lint` in `tree-hugger/` | passed |
| Dependents of the changed Sniff APIs (committed-tree callers, scoped) | passed: darkmatter `config_*` L1 modules 72, darkmatter lib widening/slots/snapshot 32, claudine `invocation_context` 54 |
| Readers of the edited root `justfile`/`Cargo.toml`/`Cargo.lock` (selected by `ci-planner select`) | test-toolkit `ci_workflow_contracts` 330 passed; simplified-schema 2339 passed; repo-deps 1178 of 1179 passed, the one timeout being `archive::tests::slow_real_package_archives_read_their_fixtures_from_the_consumers_checkout`, a `slow_`-tier test outside L1 that my unfiltered run picked up (not part of any gate here) |
| Report schema validation | every report emitted by `tests/l1/analyze.rs` validates against `change-report-v1.schema.json` (Draft 2020-12) |
| `just cross-check change-detection --os windows` | passed: 126 |
| `just cross-check change-detection-cli --os windows` | passed: 22 |
| `just cross-check sniff --os windows` | passed: 2569, 28 skipped |

Scope: `target/debug/ci-planner select -- <this phase's files>` reports
`packages: [change-detection, change-detection-cli, sniff, tree-hugger,
test-toolkit, darkmatter, repo-deps, simplified-schema]`, `change_class:
package`, so the gates were required and were run (the last four come from
tests that read the root manifest, justfile or lockfile).

Requirement-to-test mapping (Phase 2 behaviors):

- Three comparison modes, committed independence of local state, staged vs
  disk, restored staged edit, failure outcomes: `analyze::*` (public API)
  plus `capture::tests::*` (capture matrix incl. clean-filter nonexecution,
  nested repos, ignored files, conflicted index, unborn HEAD, injected
  `capture_changed`/`fail_reads`/`pin_changed`, renames, type changes).
- Sniff byte/mode/object/gitlink entries and legacy `paths`/`read_file`:
  `sniff` `committed_tree::*`, `comparison::*`.
- Configuration and Cargo loaders/validators (robustness shapes, redaction):
  `config::tests::*`, `cargo::tests::*`; join wiring of a malformed file:
  `analyze::analyze_malformed_data_file_keeps_its_row_and_other_results`.
- Rust declarations, tests, limits, cache: `source::tests::*`; Tree Hugger
  captured constructor vs on-disk read: `tree-hugger` `captured_rust::*`.
- Documentation matching and Sniff detailed/legacy parse:
  `documentation::tests::*`, `sniff` `blast_radius_parsing::*`,
  `sniff-detection-cli` blast-radius tests.
- Reverse Cargo edges, cycles, tie-breaking, source-inputs, test-input
  binding (stale/missing/incomplete/unsupported/prompt exclusion):
  `impact::tests::*`; end to end: `analyze::analyze_binds_matching_test_input_facts_to_each_side`.
- CLI arguments, exit codes, output routing, escaping:
  `change-detection-cli` `args::tests::*`, `render::tests::*`, `cli::*`.
## Phase 3

Three tasks ran in parallel after I moved the hermetic `Repo` helper and the
schema check out of `tests/l1/analyze.rs` into `tests/l1/common.rs`, and
declared the new test files in both `tests/l1/main.rs` roots. That way no
two tasks edited the same file.

### Verify capture contracts

`change-detection/lib/tests/l1/capture.rs` has 40 public-API tests (every
report is checked against the v1 schema):

| Plan case | Test(s) |
|---|---|
| Exact committed fixture across hosts (commit/tree/inventory IDs, identity formula, raw CRLF bytes, repeat equality) | `capture_exact_committed_fixture_has_host_independent_identities` |
| Invalid UTF-8 names and names Windows cannot create (`aux.txt`, `a:b`, `trailing.`, `con/`), written into Git objects | `capture_commits_reports_byte_and_windows_reserved_names` |
| Committed symlinks and gitlinks, gitlink rename | `capture_commits_treats_symlinks_and_gitlinks_as_entry_data` |
| Unique identical-content move / ambiguous move | `capture_commits_pairs_a_move_with_unique_identical_content`, `capture_worktree_mode_pairs_a_moved_file_with_unique_content`, `capture_commits_keeps_an_ambiguous_move_as_removals_and_additions` |
| chmod-only (objects on every host; live on Unix; staged with per-OS assertions) | `capture_commits_reports_a_chmod_only_change`, `capture_worktree_mode_records_a_live_chmod`, `capture_staged_chmod_is_mode_only_and_disk_follows_the_host` |
| Type replacement (file→symlink, blob→gitlink, file→directory) | `capture_commits_reports_type_replacements` |
| Live symlinks (Windows: a refused link must fail with 1314) and `core.symlinks=false` | `capture_worktree_mode_records_a_live_symlink_without_following_it`, `capture_worktree_mode_reads_link_text_when_core_symlinks_is_false` |
| Diverged commits; clean vs dirty JSON equality | `capture_commits_compares_diverged_commits_directly`, `capture_commits_json_is_identical_under_clean_and_dirty_local_state` |
| Invalid / malformed / tree and blob revisions | `capture_commits_rejects_an_unknown_revision`, `capture_commits_rejects_a_malformed_revision`, `capture_commits_rejects_tree_and_blob_revisions` |
| Missing and corrupt objects | `capture_commits_reports_a_missing_blob`, `capture_commits_reports_a_corrupt_blob`, `capture_local_modes_report_a_missing_head_tree`, `capture_staged_mode_reports_a_missing_index_blob` |
| Bare repository | `capture_bare_repository_compares_commits_and_refuses_local_modes` |
| Staged vs disk, restored staged edit/add, intent-to-add, unborn HEAD | `capture_staged_mode_reads_the_index_not_disk`, `capture_worktree_mode_compares_final_disk_bytes_with_staging_facts`, `capture_worktree_mode_reports_a_restored_staged_{edit,addition}_as_unchanged_on_disk`, `capture_intent_to_add_is_unstaged_on_disk_and_absent_from_the_index_side`, `capture_unborn_head_uses_an_empty_base_in_local_modes` |
| Sparse index, conflicted and corrupt index | `capture_sparse_index_matches_the_full_index_and_invents_no_deletions`, `capture_conflicted_index_fails_both_local_modes`, `capture_corrupt_index_fails_both_local_modes` |
| Ignored paths, nested repositories, an index-only unmaterializable name | `capture_worktree_mode_excludes_ignored_paths`, `capture_worktree_mode_excludes_nested_repositories`, `capture_local_modes_with_an_unmaterializable_index_path` |
| No hooks, filters or fsmonitor run; nothing mutated | `capture_never_runs_hooks_or_filters_and_mutates_nothing`: a marker file that must never appear, a byte snapshot of the tree including `.git`, and on Unix a check that Git itself does run the filter |
| Deterministic mutation injection | `capture_a_leaf_changed_during_read_makes_the_report_partial`, `capture_a_leaf_removed_after_inventory_makes_the_report_partial`, `capture_a_failed_read_makes_the_report_partial`, `capture_an_index_changed_after_inventory_is_a_pin_change`, `capture_head_moved_after_inventory_is_a_pin_change` |

Defects fixed:

- **Sniff sparse index** (`sniff/lib/src/filesystem/git/comparison.rs`,
  `GitRepo::pinned_index`): a sparse directory entry's path already ends in
  `/`, and the code added a second one, so expanded leaves came out as
  `out//b.txt`. Both local modes then reported a phantom rename. The
  separator is now added only when it is missing. Sniff's own fixtures use
  git2, which cannot write sparse directory entries, so the regression
  test lives in `capture.rs`.
- **`docs/report.md`** said a name the host cannot create gives
  `path_not_materializable` "in the local modes". Staged mode reads only Git
  objects and completes without that diagnostic, so the page now says
  worktree mode only (code wins).
- **Windows fixture**: the first Windows cross-check failed
  `capture_commits_reports_byte_and_windows_reserved_names`.
  `git fast-import` on Git for Windows rejects `a:b` even with
  `core.protectNTFS=false`. That fixture now writes raw trees with
  `hash-object --literally -t tree` and `commit-tree` (`literal_commit`),
  so no Git path validation sees the names on any OS. The second run passed.
  This trap has been added to the `os` skill.

### Verify analysis contracts and the input robustness matrix

- `lib/tests/l1/analysis.rs` (11 tests):
  - declaration flags, ranges and duplicate names
  - mixed roles and test identities
  - unreachable tests
  - file-local evidence and trait/cfg/macro/`include!`/runtime-read/build-script limits
  - byte-identical repeats in two modes
  - membership across commits and staged edits (excluded → member, nested, standalone)
  - inheritance
  - reverse-graph cycles with deterministic paths and target conditions
  - lock version pairs, duplicates and sanitized sources
  - exact, stale, partial, missing and unsupported test-input facts
  - documentation metadata compared with Sniff's legacy `detect_blast_radius_docs` projection on the same inputs
- `lib/tests/l1/robustness.rs` (165 tests, mostly one `#[test]` per cell
  from `macro_rules!`). Every cell asserts:
  - a located diagnostic
  - a clean control side
  - the retained file row
  - an independent change that is still reported
  - no `SENTINEL` value in the JSON

  Cell groups:
  - TOML (3), JSON (3, including an escaped duplicate key), YAML (7) and
    `.yml` document shapes, plus valid-value comparisons (dates, literal
    dotted keys, arrays, null/empty distinctions, reordering, aliases)
  - the Markdown frontmatter loader on its own (9 cells, including BOM/CRLF
    offset translation)
  - every Cargo shape validator, with a control and a wrong-type case per
    consumer
  - 8 Cargo field-exception tests
  - 13 documentation-list tests, each also checked against Sniff's legacy
    projection
- `cli/tests/l1/loaders.rs` (6 tests) spawns the real `change` binary: one
  positive fixture, then one invalid case each for TOML, JSON, YAML, Markdown
  frontmatter and the Cargo manifest. Each asserts `path:line:col` and the
  code in `--json` and plain output, no sentinel on stdout or stderr, exit
  0, and a byte-identical worktree and `.git` before and after.

Validator shape states. By default an invalid shape gives a located
`invalid_field` or `invalid_element` diagnostic and keeps independent
results. The exceptions:

| Validator | Exception |
|---|---|
| string list / table list | `[]` is valid and distinct from absent; bad elements are diagnosed per index and valid siblings are kept; a members list with bad elements keeps its valid claims |
| boolean | absent follows Cargo's default. Wrong-type `optional` and `default-features` flags yield `unestablished` where they determine the effective value. A wrong-type Cargo auto-discovery flag produces a diagnostic and leaves targets that depend on it unestablished. Independently valid explicit targets remain visible. |
| `package.name` | absent is `invalid_field` (required) |
| lock version | absent is the legacy form; an invalid value also adds `lock_resolution_unestablished` |
| lock records | an omitted list with no valid `[root]` is unestablished; an exact duplicate is `duplicate_package` |

Review-check grep: no `#[serde(default)]` in any loader. Every `.ok()` and
`filter_map` hit is either diagnosed or documented.

Defects fixed:

- `config/yaml_loader.rs`: three kinds of YAML config diagnostic had no
  location: a second document, a root-level non-string key or tag, and a key
  inside a flow collection. A second document is now located at its marker.
  Other problems fall back to the nearest locatable key, then the document
  start, as the frontmatter loader already does.
- `cargo/lock.rs`: a malformed `root = 1` with no `package` list produced an
  empty lockfile with no limit. Only a readable `[root]` table now stands
  in for a package list.

### Publish developer docs

- Created `change-detection/README.md` (an overview; both crates already
  pointed `readme` at it), `docs/cli.md`, `docs/overview.md` (comparison
  modes, a Mermaid capture-to-report flow, outcomes and exit codes,
  evidence and limits, library usage) and `docs/dependencies.md`. Added the
  area to the root `docs/dependencies.md`.
- `docs/report.md`: removed the **Planned** marker (its only one) and
  linked the new pages.
- `sniff/docs/sniff-library-architecture.md`: one drift fix.
  `parse_blast_radius_detailed` normalizes paths lexically only, so a
  "valid" entry can still be absolute, contain `..`, or be empty.
- The Sniff and Tree Hugger repo skills and Tree Hugger's library page
  matched the code and were left unchanged.
- New repo skill `.claude/skills/change-detection/SKILL.md`. New caller skill
  `change-detection/docs/use-skills/use-change-detection/`: `SKILL.md`, plus
  `cli.md`, `overview.md` and `report.md`, each transcluding the matching
  `docs/` page.
- `change-detection/justfile` imports `../just/skills.just` and has a
  `publish-skills` recipe, plus the `GREEN` variable the shared helper
  uses. `just publish-skills /tmp/cd-skill-check` and the default
  `just publish-skills` both succeeded under `--deny all`. The skill is
  installed at `~/.claude/skills/use-change-detection`.
- The initial publication had broken repository-root links in installed
  caller skills. The first review repair added `scripts/skill_links.py`
  to the shared publication step, which now repoints links to bundled files
  or GitHub and checks the installed layout before replacement.
- During the parallel run, the capture task saw `capture.rs` reformatted on
  disk by another process. I did not run `cargo fmt`, and the file's
  content was kept.

### Final verification

| Check | Result |
|---|---|
| `just test` in `change-detection/` | passed: 372 tests (lib + CLI), none at or above 5 s |
| `just lint` in `change-detection/` | passed |
| `just check-tier-coverage change-detection` | passed: 0 stranded |
| `just test` / `just lint` in `sniff/` | passed: 3664 tests, 35 skipped, none at or above 5 s; lint clean |
| Tree Hugger | not changed in this phase (its Phase 2 gates stand) |
| Narrowed readers of the changed docs (from `ci-planner select`) | test-toolkit `ci_workflow_contracts` 330 passed; darkmatter L1 corpus modules (`shipped_schema_corpus`, `ambient_ctx_capture`, `schema_roots`, `schema_phase_validation`, `current_root_migration_guard`, `trigger_spelling_guard`, `current_root_documentation_contract`) 71 passed |
| Schema validation of fixture reports | every report from the 4 lib L1 suites goes through `assert_schema_valid` (Draft 2020-12) |
| Planner/evidence parity | this feature changes no planner, verifier, workflow, gate or CI schema file. `python3 -I scripts/ci/test_resolved_plan.py` passed 138; `python3 -I scripts/ci/test_evidence_reuse.py` passed 224. `ci-planner select` over this phase's files selects only `change-detection`, `change-detection-cli`, `sniff` and narrowed `test-toolkit`/`darkmatter` reader cells, so the ci-planner and evidence-client suites were not run |
| `just cross-check change-detection --os windows` | attempt 1: 340/341 (fast-import fixture above); attempt 2: 341 passed |
| `just cross-check change-detection-cli --os windows` | passed: 28 |
| `just cross-check sniff --os windows` | passed: 2569, 28 skipped |
| `just slow-tests fresh` | exit 0 |

Scope command. The literal `affected_scope.py` no longer exists, so I used
`ci-planner select`. It reports `packages: [change-detection,
change-detection-cli, sniff, test-toolkit, darkmatter]` and `change_class:
package`, so the gates were required and were run. Phase 2 was never
committed, and the working tree also carries unrelated CI-planner edits, so
I listed this phase's files by hand rather than taking the porcelain
listing.

Hosted CI proof split: on the pull request, Linux and macOS run the
`change-detection`, `change-detection-cli` and `sniff` L1 cells, and Linux
also runs lint and check. The post-merge run supplies Windows and WSL2.
The local Windows evidence above was not published, because evidence
publication is paused for the cutover and the tested tree was not a
commit.

Final CLI examples (run against a two-commit demo repository, as shown in
`docs/cli.md`):

```sh
change                                   # HEAD vs the working tree
change repo --staged                     # HEAD vs the index
change repo --base main~1 --head main    # two commits
change --json | jq '.relationships[] | select(.origin == "cargo_declared")'
```

Departures from the plan:

- The two YAML loaders were not merged; see the existing review item. The
  matrix tests each loader's document shapes separately.
- The conceptual guide went into a new `docs/overview.md` instead of
  `report.md`; see the review item.

### Record corrections, 2026-11-27 (review 2)

Two descriptions above no longer matched the repaired implementation:

- The Cargo feature-list decision still said invalid lists became empty
  because the schema lacked an unknown state. The implementation now uses
  `FeatureSelection::Unestablished` and the schema accepts the string
  `"unestablished"`. Verified by inspecting the resolver and schema and
  running the public-result `features_*` tests in the 438-test area suite.
- The publication section still described broken installed links as an
  unfixed issue. The shared publication step now repairs those links.
  A fresh temporary-destination publication succeeded: all 17 local links
  resolved and the bundled JSON schema matched its source byte for byte.
  Installed `use-darkmatter`, `use-dmls`, and `use-claudine` likewise had
  zero broken local links (7, 10, and 13 checked, respectively).

The statements were corrected in place; the original spec was not changed
apart from its requested review-iteration metadata.

### Record corrections, 2026-11-28 (review 5)

- The decision record said a staging-only row could have no limit. Only
  per-file change analysis skips that row. I staged and reverted a body
  edit to a `README.md` whose frontmatter declared a missing target.
  `change repo --json` returned an `unchanged_on_disk` row for `README.md`
  and a `blast_radius_unresolved` limit on that document on both sides.
- The decision record said every YAML diagnostic has a location. The YAML
  parser supplies locations after UTF-8 decoding. I staged an invalid UTF-8
  byte in an otherwise ordinary `settings.yaml` and ran
  `change repo --staged --json`. It returned a new-side `malformed_document`
  diagnostic with the file path and no text span.

### Record correction, 2026-11-28 (review 6)

The boolean summary said every wrong-type flag becomes unestablished.
In a staged Cargo fixture with a modified test, the shipped
`change repo --staged --json` located `autotests = "false"` as an invalid
field and still reported the conventional named integration-test target.
Equivalent probes gave the same result for the other four auto flags.
R6-F3 records the missing uncertainty in target discovery.

### Record correction, 2026-11-28 (review 7)

The initial decision said internal prompt folders were skipped without
identifying which report path did the skipping. A staged `change repo
--staged --json` probe produced declared Cargo candidates for tracked Rust
files under `prompts/`, `darkmatter/prompts/`, and `claudine/prompts/`.
A public `analyze` probe omitted those same paths from supplied-reader
effects and completeness checks, both with and without supplied records
for the prompts. A Markdown reader fact served as the positive control.
The decision now states the boundary verified by those probes.

### Record correction, 2026-11-29 (review 10)

The boolean-validator table still described the behavior observed in review 6,
where a malformed Cargo auto-discovery flag yielded a named conventional
target. The repaired analyzer retains the test declaration as a candidate
and leaves its conventional target unknown. In the fresh `just test` run,
the public `target_discovery` cases for all five auto flags asserted a
located diagnostic, the target limit, and zero named targets for the
affected candidate. The explicit-target control kept its independently
established name.

### Record correction, 2026-11-29 (review 16)

The decision record still described the declared Cargo source-input behavior
observed in review 7, before that repair. Declared candidates now share the
internal-prompt exclusion with supplied reader facts and their coverage
checks. The public
[`cargo_source_inputs_prompt_exclusion_applies_to_declarations_and_supplied_facts`](../../change-detection/lib/tests/l1/robustness.rs)
fixture passed in the 842-test area run. It checks the three internal
prompt folders and retains the ordinary source-input control.
