---
kind: plan
total_phases: 3
created: 2026-11-19
status: planned
phase: 4
agent: codex/gpt-6.2-sol
yolo: true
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
implemented: true
completed_phase: 3
---

# Change detection and blast radius implementation plan

## Summary and Definition of Done

Deliver `change` and the `change-detection` library as one read-only advisory analyzer. Compare HEAD with final worktree bytes, HEAD with the index, or two resolved commit trees. Describe changes to paths, configuration, Rust declarations and tests, Cargo dependencies, and documentation relationships. Report the evidence and limits of each analysis.

- Every comparison has reproducible input identities. Stable JSON distinguishes observed changes, file-local
  relationships, declared relationships, and uncertain effects. Reports retain both sides, support byte-native
  Git paths, and omit raw configuration values, snippets, and sensitive Cargo URL components.
- The CLI and public library agree on success, incomplete capture, and failure. Fixed fixtures exercise all
  three modes, supported and unsupported analysis, redaction, and the input robustness matrix. Existing Sniff
  and Tree Hugger consumers keep their contracts.
- The implementation has a versioned schema, developer topic pages, CLI help, an overview README, and an
  implementation log with the one local savings study and verification results. Ordinary package CI supplies
  platform proof through the repository's existing event policy.
- The planner, its completion records, and the evidence verifier keep their existing behavior. Every study
  verdict finishes this feature with the advisory report.

## Phase 1 — Establish inputs and limits

### Necessary Rules

1. **Deliver three phases.** The final `test-selection-delivery` ruling assigns automatic selection to a
   separate spec even on a promising result. The `worth-it-insufficient-data` ruling closes Phase 4 on
   insufficient data. The acceptance list's conditional Phase 4 and planner-port dependency therefore add no
   implementation work or prerequisite here. Leave the canonical cell planner, verifier, workflows, gate,
   artifact schemas, and `2026-11-06-rust-ci-planner` alone. The advisory analyzer is available before that
   port.

2. **Expose one Rust report API.** Put `analyze(&AnalysisRequest) -> Report` in
   `change-detection/lib/src/lib.rs`. The request carries a starting directory, an optional opaque nonsecret
   repository identifier, `Comparison::{Worktree, Staged, Commits { base, head }}`, and optional typed
   `TestInputFacts`. Keep starting directory and output mode out of serialized analysis options. Model path
   identity, entry descriptors, changes, directed effects, limits, and diagnostics in `report.rs`. Use
   `schema_version: 1` and a separate analyzer version constant starting at `1`, bumped for semantic changes
   even when the wire schema stays compatible. Use one-based line/column and zero-based UTF-8 byte offsets with
   half-open spans. Sort sections by raw path bytes, then side, semantic identity and location, and
   sort/deduplicate diagnostics and effects by all of their identity fields. Give each file row old/new path and
   entry descriptors, staging provenance, a primary change kind and independent content, mode and type flags. Use `added`, `deleted`,
   `modified`, `renamed`, `type_changed`, and `unchanged_on_disk` as primary file kinds. Mode-only rows
   are `modified` with only the mode flag. File-to-directory transitions retain the deleted/replaced leaf
   and the independently observed new leaves below it. An
   undone staged addition keeps its path and staged descriptor even though both compared entries are absent.
   Never include clocks, absolute checkout paths, or engine error messages. This follows the spec's single
   implementation, version, context, and deterministic-output requirements.

3. **Use Sniff for pinned Git state.** Extend `sniff/lib/src/filesystem/git/committed_tree.rs` with
   `CommittedTreeSnapshot::entries()` returning byte-keyed leaf descriptors containing type, mode and object ID,
   and `read_file_bytes(&[u8])` accepting byte-native paths. Keep `paths()` as the existing UTF-8 projection,
   including its non-UTF-8 failure behavior and exclusion of gitlinks. Keep `read_file(&str)` as the existing
   validated string adapter. Add `GitRepo::resolve_commit(&str)` over `discovery.rs::resolve_commit_base`,
   retaining `committed_tree_at` as a full-ID API. Add `filesystem/git/comparison.rs` for a pinned index view
   and focused worktree enumeration with one discovered repo handle. Reuse `open.rs::read_index` and its decoder
   guard. The existing tree API drops gitlinks and rejects non-UTF-8 enumeration;
   `working_state.rs::working_state` discards bytes and staged provenance. Keep those legacy behaviors for
   Darkmatter schema slots and config widening, Claudine invocation context, the Sniff CLI and
   `scripts/slow-tests.rs`.

4. **Read the comparison modes independently.** Resolve each explicit revision once, peel tags to commits, and
   pin both trees without reading HEAD, index, or worktree content. A bare repository supports this mode. Local
   modes pin HEAD, accept an unborn HEAD as an empty base, require a worktree, and reject conflicted or
   unreadable indexes. Index reads preserve stage-zero modes and gitlinks. Intent-to-add entries have no staged
   content and remain eligible for worktree capture. Expand sparse-index directory entries from their pinned
   trees. Staged mode reads objects only. A missing required tree/object is an error. The current Sniff status
   collector combines staged and unstaged paths, and the existing committed API already distinguishes empty HEAD
   from unreadable objects.

5. **Capture raw worktree bytes once.** For worktrees form the inventory from HEAD/index tracked leaves and
   nonignored untracked leaves from gix's index-aware `Repository::dirwalk_iter`, with untracked directories
   expanded and detected nested repositories pruned. Observe tracked leaf presence and metadata before opening
   any selected leaf. Reject ambiguous case-folded or host-aliased paths instead of resolving them to the same
   leaf. Compute stage provenance from HEAD versus the pinned index and unstaged provenance from the index
   versus raw disk entries. Compare final disk bytes with HEAD and include staged paths whose final entry is
   back to its HEAD state. Use `core.fileMode` and the index mode, falling back to the HEAD mode then
   nonexecutable when the host/Git ignores executable bits. For a checked-out gitlink read its local HEAD
   identity only, including a detached HEAD; use the indexed pointer for an uninitialized checkout, report a
   located capture failure for an unreadable initialized gitlink. Read only the gitlink checkout's Git metadata
   and never inspect its tracked content or dirty status. Recheck the pinned index/HEAD identity after local
   capture and report an incomplete capture on a changed pin, without mixing in refreshed inputs. Use the gix
   walk for ignore rules only. `status/index_worktree.rs::index_worktree_status` in pinned gix 0.90 builds a
   ToGit resource cache, which can execute clean filters, and Sniff's standard status pipeline uses that path.
   For equality of raw worktree bytes with index/commit blobs, compute the Git blob identity with gix so
   unchanged tracked blobs need no object read for equality. Never apply line-ending conversions; raw disk byte
   differences count.

6. **Preserve capture failures and entry identities.** Open worktree files beneath an anchored directory handle
   using `cap-primitives` 4.0.3, already locked via `cap-std`. Walk parents with `open_dir_nofollow`, open final
   regular files with `OpenOptions::_cap_fs_ext_follow(FollowSymlinks::No)`, and read links with
   `read_link_contents`. Check inventory presence and handle/path metadata before and after capture, including
   kind, size, modified time and available file identity. Reject detectable replacement or disappearance with a
   path-scoped `capture_changed`. Classify presence changes known from initial enumeration as
   additions/deletions. Commit mode never converts Git paths to host paths. On disk, a Git name that cannot be
   materialized becomes a located incomplete capture. Represent UTF-8 paths as `{"utf8":"dir/file"}` and other
   paths as `{"hex":"..."}`, using lowercase hex and byte-order sorting. Store type, mode, and BLAKE3 digest of
   blob/link data and the Git commit ID of gitlinks. Use `biscuit_hash::blake3_hash_bytes` and
   `blake3_hash_json` over typed, versioned inventories and options, including staged provenance in worktree
   mode. Use pinned commit/tree IDs for committed inventory identity and sorted path/mode/object IDs for the
   index. The local ID hashes the normalized common Git directory identity and never inspects remotes. The final
   comparison identity binds both captured side IDs, comparison mode, analyzer version and a canonical digest of
   supplied advisory facts, including covered paths with no records. Failed captures expose known input
   descriptors without claiming a complete side identity. Group removed and added leaves by entry type and
   content digest, and pair only one-to-one groups after verifying byte equality or identical Git pointer; a
   paired mode change stays visible. Git path components here are byte sequences, even when a host would treat a
   character as a separator. These rules follow the comparison and identity contract and preserve ambiguity in
   duplicate-content moves.

7. **Compare native configuration values.** In `config.rs` select TOML by `.toml` and the Cargo lockfile name
   `Cargo.lock`, JSON by `.json`, and YAML by `.yaml` or `.yml`, with ASCII case-insensitive suffix matching.
   Use the repository's existing `toml` engine through `biscuit_file::toml_crate::de::DeTable::parse` for
   retained value spans, a recursive strict `serde_json::Deserializer` visitor that rejects duplicate keys and
   calls `end()`, and `biscuit_file::Yaml::from_str` with string-only mapping keys and explicit rejection of
   tagged values. Validate tags/key types recursively, including arrays. After strict JSON validation, locate
   changed keys using Biscuit File's `locate_json` on the validated bytes and use `locate_yaml_value` for
   supported YAML paths. JSON location lookup traverses raw slices without repeating semantic validation. Escape
   JSON Pointer segments before passing them to the locator and keep the original literal segments in the
   report. Keep offsets only where the parser or locator can establish them.
   `biscuit-file/lib/src/data_locations.rs::locate_toml` demonstrates the existing spanned TOML representation
   and `locate_json` uses RawValue; per-key full reparsing is unnecessary. Share the TOML value tree between
   generic diff and Cargo readers. Compare mappings independent of order, arrays atomically in order, and scalar
   types exactly, including integer versus float and TOML date/time. Report byte-only changes separately. A
   malformed side suppresses structured comparison for the changed file, retaining its file row and located
   limit. YAML aliases use the resolved values provided by the existing parser; do not expand YAML merge keys
   into another document shape. Other data formats get file-level coverage. Configuration records hold only
   literal key segments, types, locations, and change kinds.

8. **Derive ownership and dependency links from each captured side.** In `cargo.rs` find regular `Cargo.toml`
   manifests on that side. Read workspace root packages, explicit `package.workspace`, `workspace.members` and
   `exclude`, and auto-membership of in-root path dependencies, including inherited path dependencies. Use
   `glob::Pattern::matches_with` on slash paths and literal separators, and collect package roots by manifest
   path, preserving nested workspace boundaries. Include standalone manifests as standalone owners. Choose the
   deepest owning package directory and retain both sides of an ownership change. Classify ownership as
   member, standalone, excluded or unestablished. Keep excluded packages outside workspace membership. A resolvable in-repository path declaration can still
   link to an excluded or standalone package. Invalid membership, a missing
   explicit member, a nonmatching member glob, duplicate package identity within a workspace, and conflicting
   workspace claims get located limits; report valid independent packages and skip ambiguous assignments. Use
   Sniff's `make_package_area` convention by exposing `package_area_from_manifest_dir` at
   `sniff::filesystem::repo`; reuse that symbol alongside the planner port's already-specified export of the
   same name. Keep area a derived display property. The `advisory-manifest-source` ruling requires captured
   manifests. Sniff's `filesystem/repo/cargo.rs::detect_cargo_workspace` probes the live filesystem,
   `parse_cargo_dep_section` drops invalid shapes and omits target and inheritance facts, and `ownership.rs`
   consumes the live inventory. Reuse Sniff discovery and area derivation and keep the side-local spanned Cargo
   interpretation in the analyzer.

9. **Keep dependency declarations and resolutions separate.** Manifest keys are workspace-definition or owner
   manifest, dependency table kind, literal target expression, and alias. Normalize Cargo's hyphen/underscore
   spellings for dependency table aliases and `default-features`, diagnosing both spellings together. Report the
   alias, actual package, requirement, source class and safe locator, optional/default-feature state, features,
   target, and workspace inheritance. Distinguish declared fields from the effective inherited fields. Union
   workspace and member features, take member optional status, and keep feature/default-feature states explicit
   where an edition or an invalid override leaves effective behavior unestablished. Resolve direct paths
   relative to the declaring manifest and inherited paths relative to the workspace root. Treat path
   dependencies outside the captured repository as external. Admit only the unambiguous internal manifest
   target, and keep its declared target condition as a property of the edge. Match target manifests
   by captured path first and package name second. Treat external paths, registries and Git declarations as
   external; an invalid or unresolved internal path/inheritance has a diagnostic and no resolved edge. Report
   dependency links on both captured sides and traverse reverse edges separately per side with breadth-first
   search, choosing the shortest route and breaking ties by byte-sorted package identity; visit each node once
   per origin. Report package identity/version changes in `Cargo.lock` separately, comparing exact tuples first
   and reporting a version change only for a unique remaining old/new pair with the same name and source.
   Support unversioned legacy lockfiles and explicit versions 1–4, including legacy optional `[root]` and package identity
   arrays. Keep lock links advisory and avoid active resolution claims. Use full source spelling internally as
   identity; expose only sanitized locators. Remove URL userinfo, query and fragment with
   `biscuit_file::url::Url`; accept Cargo's `git+`, `registry+`, and `sparse+` wrappers around a URL, with file
   URLs and unparseable raw locators omitted with a location diagnostic. Cargo local path display is
   repository-relative only for resolved in-repo paths. Omit raw Cargo locator text from errors. The dependency
   section defines this distinction, and `scripts/ci/affected_scope.py` uses Cargo's resolved metadata for its
   separate authority.

10. **Project existing Tree Hugger facts from memory.** Add `SourceFile::from_identified_source(identity:
    PathBuf, language: ProgrammingLanguage, source: String) -> SourceFile` in
    `tree-hugger/lib/src/file/source_file.rs`, backed by the existing explicit-language construction path with
    no I/O. Add `TreeFile::captured_rust_analysis() -> Result<CapturedRustAnalysis, TreeHuggerError>` with a
    file-symbol index, syntax error spans and literal out-of-line module declarations from the same parsed tree.
    Run `analysis::run_query` with `Capability::{Occurrences, Semantics, StructuredDocs, Reexports, Flags}` and
    retain the unfinished index. The normal `TreeFile::query` invokes `SymbolQueryResult::finish`, which calls
    `is_test_file` and probes the live filesystem for Rust. The new API bypasses that step. Use
    `syntax_diagnostics()` only for locations and get module declarations from Rust `mod_item` nodes with no
    body, their inline-module ancestry and their attached literal path attributes. Keep existing source and
    query callers unchanged. Project `SymbolRecord` identity, containment, source/header/body/doc spans,
    visibility and attributes from the index. Only `Confidence::Scoped` occurrences with an in-file target ID
    become file-local facts, with occurrence location and a declaration or file-region origin. Keep ambiguous,
    unresolved, cross-file, trait, macro, build-script, generated and cfg-dependent semantics as limits or
    possible effects. Project reexports with their evidence and confidence. Never serialize extractor records or
    raw diagnostic/source text.

11. **Define declaration and test matching.** Pair declarations in the same file pair (including proven exact
    renames), by unique full containment chain, kind and in-file qualified name; use the chain of parent
    records, with file-local emitter IDs only to join facts. Leave ambiguous groups as separate old/new records
    with a limit. Compare body, signature, visibility, attributes and documentation independently from captured
    facts. An unsupported comparison facet is absent, and a change confined to other declaration text still
    marks it modified. Retain changed line ranges from the deterministic Myers line diff (`similar` 2.7.0);
    split hunks against the union of syntax declaration/attribute/doc spans to preserve unassigned ranges,
    including insertions and deletions. Outermost unmatched code and recovered syntax remain visible. Use test
    attributes for test declarations and test module/target context for test role; mixed files carry both
    production and test roles. Associate changed test declarations with all known targets and use module paths
    only where side-local Cargo target roots and literal Rust module declarations establish them, including
    literal `#[path]`; unresolved cases stay candidates with unknown target/module fields. Use
    `visibility.is_test`, `SourceFacet` and `RelationFacet` as the extractor's inputs, and classify visible
    header edits as possible interface changes. Changes to macro invocations, impls, cfg, constants and build
    scripts get structural observations or unassigned ranges and uncertainty. Emit unchanged declarations only
    for analyzed files in the changed file set. Analyze Rust bytes using the neutral internal identity
    `captured.rs`. Apply package and target roles after extraction and project every location into the actual
    byte-native Git path. Treat invalid UTF-8 Rust content as a file-level limit.

12. **Accept test-input facts only for matching sides.** Use a typed library input containing the side inventory
    ID, covered changed paths, producer/rule identity, and reference records containing original changed path,
    reader path, one-based line, package, target/test candidate or helper binary, and transclusion steps. Use
    rule identity `ci-test-inputs-v1` for the contract documented by `docs/cicd/test-inputs.md`. Represent full
    binary vs. exact test as distinct typed variants. Scope coverage and fact records by side ID and by exact
    path. Validate coverage, matching inventory, reader/package identities and connecting paths before applying
    records. A supplied covered path with zero records is distinct from missing coverage. Stale, unsupported,
    absent, or incomplete inputs yield a side/path limit, retaining all other findings. Classify captured valid
    `[package.metadata.ci.tests].source-inputs` as declared relations, and promote to a reader relationship only
    from matching facts. Honor the planner's source path restriction, helper binary scope, Markdown transclusion
    and internal prompt exclusions. `affected_scope.py::test_input_references` calls `test_inputs.py::scan` with
    a reader and metadata and has no reusable content-bound index artifact, and the planned Rust port owns that
    scanner migration. Ship no scanner port, Python launch, index file flag, or planner coupling in this
    feature. The standalone CLI reports the missing fact coverage; use a library fixture of matching old/new
    facts to prove embedded, helper, transclusion, and removal reporting.

13. **Use one Sniff metadata interpretation.** In `sniff/lib/src/filesystem/docs.rs` add
    `parse_blast_radius_detailed(value: Option<&YamlValue>, repo_root: &Path) -> BlastRadiusParse` with field
    presence, normalized entries, and typed whole-field or element issues (including indices). Call the existing
    `normalize_blast_radius_path` exactly once per string. Keep legacy `parse_blast_radius` projecting its prior
    values so the full and metadata-only loaders, `filesystem/blast_radius.rs::find_blast_radius_documents`, and
    `sniff/cli/src/commands/mod.rs` preserve filtering and malformed-input behavior. Advisory matching rejects
    empty, parent-bearing, outside-root, and non-file targets with located diagnostics; unresolved in both trees
    is a limit. Test an absolute in-root spelling and lexical `.` normalization. Use
    `biscuit_file::frontmatter::extract_frontmatter_block` and strict YAML for raw frontmatter. Inspect every
    regular `.md` input on each side, including unchanged documents, and cache parsed frontmatter by content
    identity. Compare the exact declaration against changed paths on its own side. Pair document locations by
    same path or proven rename and retain field/index, side, document existence, optional `kind` string, and
    target path. A missing declaration is ordinary. A removed declaration on an otherwise unchanged target
    remains visible when that target is among the observed changes, per the spec's own-side matching rule.

14. **Keep CLI arguments and outcomes explicit.** Accept bare `change`, `change --json`, `change --plain`, and
    explicit `change repo` with output flags and the three specified modes. Require the revision pair and reject
    mixing it with `--staged` or combining `--plain` with `--json`. Discover from the captured cwd using
    `GitRepo::discover`. The specified invocations take no user file reference, so the FileReference requirement
    introduces no CLI argument or resolution call. The supplied directory is a native discovery anchor. Git
    revisions, literal manifest paths and metadata list entries retain their own grammars. A future user
    file-reference input belongs at the adapter boundary, using `biscuit_file::FileReference` with a captured
    `FileResolutionContext`. Explicit repo or any output-option request outside Git returns 1; bare outside Git
    returns help and 0. Set Clap `bin_name = "change"`. Use `biscuit_terminal::Prose` and `UnorderedList` for
    output, with plain rendering that disables ANSI/OSC and preserves a text summary, limits, and effects. An
    accepted JSON analysis emits exactly one report to stdout and no analyzer diagnostics to stderr. Invalid
    arguments are Clap errors with exit 2; help and version are informational. Completed reports return 0 even
    with declared analysis limits. Required capture errors return 1, with partial when independently usable
    results exist and failed otherwise. Put operation, stable diagnostic code, side and path/location in
    structured diagnostics, and render only fixed messages plus safe typed fields. Evidence is the CLI and
    capture contract in the spec and the OS skill's Windows Clap behavior.

15. **Bound only work with a meaningful partial result.** Use iterative inventory/graph traversal with cycle
    guards and cache content parsing within a report. Retain the full stable file inventory and all observed
    path changes. Cap detailed analysis at 8 MiB per regular file per side, 1 MiB of Markdown frontmatter, and
    10,000 emitted relationship records per origin after deterministic ordering, with `analysis_limit_reached`
    at the affected path or origin. Oversized optional detail is a completed report with a limit; inability to
    read required raw evidence is partial or failed. A too-large workspace manifest cannot establish ownership
    and emits that explicit limit. Cache parsing by (parser, content digest) for native data and
    neutral-path Rust facts. Retain bounded Rust bytes from the worktree for later module and declaration
    lookup, manifest/config bytes and the frontmatter prefix for Markdown. Stream other regular data into
    its identity. Read Markdown bodies only for raw worktree equality, with no body parsing or storage.
    On committed sides share unchanged Markdown prefix reads by entry object ID. The spec requires visible
    truncation and one capture, and Tree Hugger's `stable_symbol_key` stays private to the neutral-path
    result.

16. **Run exactly one local savings study.** The spec's historical scheduling figures do not provide paired
    per-test execution data. Current durable XML staging in `just/devops.just::_stage_junit` overwrites the XML
    by package/tier, so require an exact comparison, execution cell and report provenance. Use the Phase 1 task
    below. Do not run the separate safety replay: the spec says file-local analysis establishes no admissible
    Rust source exclusion, and the final delivery ruling assigns any such future policy to a different spec.

- [x] **Freeze report contracts**
  - Write `change-detection/docs/report.md` and `change-detection/docs/change-report-v1.schema.json` with
    examples of clean, partial, failed, byte-encoded paths, a restored staged path, and an old-side-only effect.
    Use JSON Schema Draft 2020-12. Define the top-level keys `schema_version`, `analyzer_version`, `outcome`,
    `comparison`, `files`, `config_changes`, `declarations`, `dependency_changes`, `test_changes`,
    `relationships`, `limits`, and `diagnostics`; use empty arrays for empty result collections. Allow absent
    comparison fields for unresolved/failed capture. Document enum values, the relationship origins
    `file_local`, `cargo_declared`, `documentation_declared`, `test_input`, `candidate`, the content-identity
    generations, and the Rust limits in Rules 10–12. Mark the pages planned until Phase 3.
  - Create `features/2026-10-26-change-detection/implementation-log.md` with the spec's resolved boundary,
    analysis capability notes, and the verification table that Phase 3 completes.

- [x] **Measure potential savings**
  - Read up to five newest current-schema resolved plans with available local provenance, newest first by
    associated run/time then stable path. Search JSON under `target/ci-local`, the staging directory and the
    optional existing `BISCUIT_CI_PLAN_OUT` file for persisted `just ci-local --plan-out` plans with report
    metadata. Read nextest staging (`BISCUIT_JUNIT_STAGE_DIR` or `target/nextest/ci-reports`), plus resolved
    plan/completion documents in those same saved run directories. Exclude fixtures, reused cells,
    failed/skipped cases, non-L1 cells, narrowed cells, wrong digests or revisions, and unbound/overwritten
    reports. Use at most ten passing full executed L1 reports. Use read-only R2 as a fallback for missing paired
    XML only, with `evidence_client::config::load` admitting `Access::ReadOnly`, exact report descriptors
    already referenced by bound observations, `Keys::blob` and bounded `ObjectStore::get` with stored
    size/digest verification. Do not list the bucket, acquire credentials, write evidence, or dispatch CI.
    Missing/inaccessible inputs count as missing.
  - Estimate one counterfactual on pairs with changes confined to bodies of named ordinary test functions inside
    standalone Rust integration targets and no other edits. Map those names to exact binary/module/test names in
    the passing JUnit; keep changed tests and any unmapped tests. Sum only the durations of other mapped passing
    cases within the affected binaries as an optimistic test-process-work estimate, and record observed
    execution duration separately where known. Record compilation separately and credit zero compile savings.
    Mark this estimate as hypothetical and do not derive or install a selector.
  - With at least two usable plans and three fully mapped eligible reports, time a quick one-host approximation
    against up to three sample comparisons. Materialize captured Git tree inputs in temporary directories from
    object bytes, then time the bounded read/parse workload for the changed Rust source plus visible Cargo
    manifests and Markdown frontmatter using existing repository parsers and Tree Hugger. Take three warmed
    samples per comparison, record median elapsed time and describe the approximation's omissions and extra I/O.
    Record aggregate modeled test-process work and take the median of the per-comparison modeled work before
    comparing it to the median analysis proxy. Keep the study driver and data local. Use `promising` when
    modeled seconds removed per comparison exceed twice the median analysis proxy across the sample, and
    `little-benefit` otherwise. Below the minimum, with unavailable timing, or without corroborated per-test
    timing, record `insufficient-data`. Log plan/report counts, missing and excluded counts, candidate count,
    timings, assumptions and verdict; all three verdicts proceed directly to Phase 2.

**Checkpoint.** The v1 contract and limits are written, and the implementation log contains a study verdict with counts. No planner work is on the critical path.

## Phase 2 — Deliver advisory reports

- [x] **Scaffold workspace crates**
  - Add `change-detection/lib` and `change-detection/cli` to the root workspace and the package area to the root
    `justfile` list. Add area `justfile` using the shared canonical recipes in `just/devops.just`, with local
    installation of `change` and the same L1 recipe shape as `evidence-client/justfile`. Use Cargo edition 2024
    and the workspace's crate conventions. Wire package manifests and lockfile. Keep report serialization in the
    library via Serde and serde_json, CLI argument parsing in Clap, and rendering in biscuit-terminal. Set
    package test metadata through the existing autodiscovery contract for the lib and CLI suites. Leave central
    distribution channels untouched.
  - Implement the public request/report contract and private interfaces for snapshot reads, side-bound facts and
    diagnostic collection as specified in Phase 1. Keep report types owned by the library and CLI-specific types
    in the CLI.

### Wave 1 — Shared inputs and analyzers

These tasks own disjoint implementation files after scaffolding. Their integration starts after all Wave 1 tasks finish.

- [x] **Capture Git inputs**
  - Own the Sniff Git extensions in Rules 3–6 and `change-detection/lib/src/capture.rs`. Preserve the original
    Sniff callers and add byte/mode/object coverage alongside `sniff/lib/tests/l1/committed_tree.rs`. Return a
    side catalog plus captured changed bytes and lazy pinned-object access for selected analysis inputs; resolve
    each distinct required object once per report.
  - Include index/HEAD races, worktree capture failure injection at the inventory/read boundary, raw disk bytes,
    clean filter nonexecution, independent nested repositories, and entry type changes. Preserve the distinction
    between a missing object and an absent entry.

- [x] **Compare structured data**
  - Own `config.rs` and `cargo.rs` and implement Rules 7–9. Reuse the side's parsed TOML for config changes,
    workspace membership, target roots, lock package rows and declared dependency graphs. Add the Sniff area
    helper in `filesystem/repo/detection.rs` and re-export it from `filesystem/repo/mod.rs`, keeping its current
    caller and result.
  - Build package/target facts from the captured Cargo conventions: explicit lib/bin/test/example/bench targets
    and paths, implicit conventional roots and auto-discovery flags, gated targets as candidates, and literal
    module edges from Tree Hugger. Walk from each applicable target root with a visited set of path/module
    contexts. Resolve unannotated out-of-line modules using Rust's adjacent `name.rs` or `name/mod.rs`
    conventions. Two matching files or an unsupported path attribute leave the module path unknown. Use
    the deepest package root for ownership even when the target cannot be established. Keep
    ambiguous target identities as separate contextual candidates.

- [x] **Compare Rust declarations**
  - Own Tree Hugger's captured-text constructor and `change-detection/lib/src/source.rs`. Implement Rules 10–11
    with in-memory extraction, location-only projections, test-role tracking and explicit limits. Use
    snapshot-derived target facts via the Phase 1 library interface.
  - Exercise the public constructor with a nonexistent logical file identity and verify the same extraction
    facts as a matching file read through the existing API. Keep Tree Hugger's CLI and persistent cache out of
    this path.

- [x] **Match documentation declarations**
  - Own Sniff's shared metadata parser and `change-detection/lib/src/documentation.rs`. Implement Rule 13 and
    verify Sniff's legacy projection and CLI source-only contract.
  - Match additions, deletions and rename endpoints on their own sides. Distinguish an invalid element from a
    well-formed absent target and keep valid elements in both cases.

- [x] **Implement report command**
  - Own `change-detection/cli/src/{main,args,render}.rs`. Implement Rule 14, a direct call into the public API
    and one output adapter for JSON, plain text and normal terminal output. Use structured rendering to keep
    labels and paths separate from terminal control sequences.
  - Cover valid commands, help/version, conflicts, output routing and exit codes through a hermetic command
    builder using the runtime `biscuit_test_harness::bin_exe!` contract. Use synthetic capture errors through the library for the full failure matrix.

### Join analyzers

- [x] **Assemble advisory reports**
  - Wire capture, structured loaders, source and documentation facts in `lib.rs`. Implement `impact.rs` for
    side-local reverse Cargo edges and bound test-input facts. Attach old/new owners to applicable records and
    keep old-only effects. Emit origins, connecting paths, limits, and diagnostics with deterministic ordering
    and escaped human-visible path spellings.
  - Keep errors independent across paths and analyzers. A failed Git comparison yields no empty success, a known
    malformed data file retains its path row, and a regular file type replacement preserves each separately
    analyzable side.
  - Exercise all three entry modes with a smoke fixture and validate outputs against the v1 schema before
    handing off verification.

**Checkpoint.** The CLI provides text and versioned JSON from each comparison mode. An old-only dependency, declaration, documentation match or test-input relationship remains visible, with its side and supporting facts.

## Phase 3 — Verify and document

### Wave 2 — Independent verification and documentation

- [x] **Verify capture contracts**
  - Create hermetic Git fixtures with object authorship/config independent of the host. Construct committed
    symlinks, gitlinks, invalid UTF-8 names, and names unmaterializable on Windows directly in Git objects.
    Exercise live symlink and chmod behavior with platform-specific assertions, plus an exact committed object
    fixture across all hosts.
  - Cover staged vs disk, restored staged adds/edits, intent-to-add, unborn, sparse index, conflict,
    missing/corrupt objects, invalid and noncommit revisions, bare repo and direct comparisons of diverged
    commits. Prove committed JSON equality under clean and dirty local states with identical captured context.
    Include a move with unique identical content, an ambiguous move, a chmod-only change, a type replacement,
    ignored paths and nested repositories. Verify capture hooks never run or mutate refs, the index or files;
    use a fixture clean-filter marker and deterministic mutation injection rather than sleeps.

- [x] **Verify analysis contracts**
  - Run public-result fixtures for declaration flags, duplicate names, changed ranges outside nodes, mixed
    roles, test module/target identities, file-local evidence and limits from macros, traits, cfg, generated
    code and runtime reads. Exercise unchanged facts, same-source caching and repeated byte-identical output.
  - Exercise workspace membership changes across commits and staged edits, nested/standalone ownership,
    exclusions, inheritance, side-local reverse graph cycles and deterministic paths, target conditions, lock
    version pairs and duplicates, and exact old/new test facts with stale/partial/missing cases. Verify metadata
    comparisons retain unchanged documents, removed metadata, deleted inputs, manifest links, malformed entries
    mixed with valid entries, and legacy Sniff behavior on the same inputs.
  - Implement the input robustness matrix below through `analyze`, using the unmodified control and one edit per
    input. Use one positive CLI fixture and one representative invalid case per loader to verify wiring,
    location, redaction and lack of side effects.

- [x] **Publish developer docs**
  - Complete `change-detection/README.md`, `docs/cli.md`, `docs/report.md`, `docs/dependencies.md` and root
    `docs/dependencies.md`. Explain comparison modes, the schema and exit meanings, what a developer can do with
    evidence, and limits using examples and a Mermaid flow for capture through report. Remove planned markers
    after the feature passes.
  - Update Sniff's Git/doc metadata topic pages and repo skill, Tree Hugger's library topic page and repo skill,
    and their dependency docs where dependencies change. Add the `change-detection` repo skill and
    `change-detection/docs/use-skills/use-change-detection` caller skill based on the topic pages. Wire and run
    the package's `just publish-skills`. Existing caller skills for unchanged CLI contracts need no rewrite.

### Input robustness matrix

Run the validators against Cargo-authored workspace/member/lock fixtures captured as bytes and the
documentation fixture's actual YAML frontmatter. An invalid shape produces a located diagnostic for
the affected analysis. The advisory report includes independently sound results and the file row.
The analyzer publishes nothing, runs no subprocesses or repository code, and omits raw loader or
validator error text from both formats.

- **Native document loaders.** Test TOML duplicate fields/tables and trailing garbage, JSON nested duplicate
  keys (including escaped equivalent keys) and trailing tokens, YAML duplicate keys, malformed trailing content,
  explicit empty YAML values, a second document, a tag and a non-string key. The two YAML suffixes and
  Markdown's YAML payload share the loader. For Markdown test fence offset translation, absent frontmatter, and
  a malformed fenced document. For valid configs compare arrays, literal dotted keys, string/numeric values, key
  reordering, YAML aliases, and TOML dates. Generic configuration values form data: absent keys are semantic
  additions/removals and explicit null, empty string, array and mapping are distinct retained types.
- **Cargo shape validators.** Share table, required/optional nonempty string, boolean, string-list,
  string-or-dependency-table, lock version, and package-record-list validators. Exercise whole-field wrong
  types, absent/empty outcomes and wrong element shapes for each collection, with both mixed and all-invalid
  arrays. TOML has no null literal. Prove each consumer with its control and a wrong-type value: root
  `workspace` and `package`, `members`, `exclude`, package `name`, `version`, `workspace`, target tables/arrays
  and target `name`, `path`, `required-features`, auto flags, each dependency table including target and
  workspace tables, dependency source/package/requirement/inheritance/optional/default-features/features, CI
  `source-inputs`, and lock version/root/package plus record
  name/version/source. Include inherited package version/edition table shapes and the corresponding
  `[workspace.package]` values wherever used to describe the owner or resolve dependency semantics. Validate string spelling or
  shape before defaults. Unknown unrelated Cargo fields are ignored.
- **Cargo field exceptions.** An absent root package describes a virtual workspace or a non-package manifest; an
  absent workspace table permits standalone package discovery. Absent member, exclude, dependency, feature,
  source-input and target declaration collections contribute no explicit entries; explicitly empty collections
  remain valid and distinguishable in the structural diff. An omitted optional boolean follows Cargo defaults
  (auto discovery and default features on, optional and workspace inheritance off), including the edition-specific
  Cargo behavior for explicit target declarations. Carry version/edition inheritance only through
  `{ workspace = true }` with a matching valid workspace value. Omitted `package` in a
  dependency uses the dependency key. Omitted version/source for a path dependency leaves the requirement
  unspecified and derives source from the path. Absent target names/paths follow Cargo conventions only where
  the target kind supplies a default; unresolved target declarations produce a limit. Absent lock version denotes the legacy unversioned form,
  and an explicit empty package list is valid. An omitted lock source is local; an omitted package list on a
  lockfile without legacy `root` cannot establish resolutions. A malformed dependency or lock package retains
  independent valid siblings and never silently becomes empty. A malformed workspace list makes that membership
  field unknown and preserves independently authorized ownership.
- **Documentation list exceptions.** Absent `blast_radius` means no declaration; `[]` declares zero targets.
  Explicit `null`, one bad element, all bad elements, empty strings and wrong whole-field types produce
  field/index diagnostics. Keep valid strings alongside malformed entries, and leave Sniff's legacy projection
  compatible. `kind` is classification only; absent means unclassified and an invalid written value gets a
  location without suppressing matches. Match exact targets including existing old-side deletions; report an
  unresolved path only after checking both sides.
- **Shared review checks.** Search the new loaders for `#[serde(default)]`, `Option<T>`, `filter_map` paired
  with `as_str`, `unwrap_or_default()` and `.ok()` masking load-bearing failures. A finding includes the state
  of the other shapes for that validator and the other fields using it. Redaction fixtures use distinguishable
  sentinel values in valid and malformed source/config, URL userinfo/query/fragment, and invalid locators;
  assert absence from stdout and stderr as well as the expected diagnostic.

### Final verification

- [x] **Run scoped verification**
  - From `change-detection/` run `just test` and `just lint`. Run the ordinary L1 and lint recipes for affected
    Sniff and Tree Hugger packages, including their CLI contracts where touched, and validate the report schema
    against the fixtures. Use nextest through the canonical recipes. Keep tests headless with no focus-changing
    harnesses. Reuse qualifying evidence per required CI cell.
  - Verify planner and evidence parity by reviewing the source diff against `affected_scope.py`, active callers,
    CI schemas and verifier boundaries, and run the existing focused resolved-plan and reuse tests on the same
    fixtures. In the current Python checkout run `python3 -I scripts/ci/test_resolved_plan.py` and `python3 -I
    scripts/ci/test_evidence_reuse.py`. A checkout on the landed Rust planner uses `just test` from
    `ci-planner/` and `evidence-client/` for the corresponding parity and qualification coverage. These are
    read-only checks of the active policy boundary and need no full-scope CI run.
  - Record local results and the ordinary CI proof split in the implementation log. Linux and macOS are covered
    by scheduled pull request cells, Linux supplies lint/check, and the post-merge run supplies Windows and
    WSL2. This planning checkout still declares a nightly in `.github/workflows/ci.yml`. The merge-triggered
    OS feature owns replacing it with manual dispatch recovery. Follow the active schedule and leave its
    rollout outside this feature. Remaining hosted proof belongs to the ordinary repository lifecycle and
    does not interrupt
    implementation. Show the final CLI examples and any spec departures with evidence in the implementation log
    for the final review.

**Checkpoint.** The implementation is ready for review with all local verification complete, final docs/schema published in the workspace, a completed savings study, and no changed scheduling or evidence contract.