---
kind: plan
created: 2026-11-19
status: planned
phase: 6
total_phases: 5
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- sniff/lib/src/network/mod.rs
docs_updated_during_phase_1:
- schematic/fixes/2026-10-12-windows-aws-lc-entropy-abort/spec.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
- .claude/skills/os/macos.md
source_files_during_phase_2:
- release/lib/src/lib.rs
- release/lib/src/manifests.rs
- release/lib/Cargo.toml
- release/lib/tests/contracts.rs
- release/lib/examples/version_bump_check.rs
- release/guard/src/main.rs
- release/guard/Cargo.toml
- release/guard/tests/committed.rs
- Cargo.lock
docs_updated_during_phase_2:
- release/docs/guard.md
- release/docs/dependencies.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2: []
packages:
- sniff
- release
- release-guard
- test-toolkit
- repo-deps
- evidence-store
- evidence-client
- evidence-client-cli
source_files_during_phase_3:
- .github/actions/draft-release-notes/action.yml
- .github/actions/draft-release-notes/notes.ts
- .github/actions/draft-release-notes/notes.test.ts
- .github/actions/draft-release-notes/package.json
- .github/lib/strict-json/json.ts
- .github/lib/strict-json/loader.ts
- .github/lib/strict-json/package.json
- .github/actions/setup-release-plz/action.yml
- .github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- scripts/ci/release_path.py
- prompts/release.md
- release/guard/tests/draft_content.rs
- release/guard/tests/fixtures/draft-report/report.json
- release/guard/tests/fixtures/draft-report/edit.json
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- tools/evidence-store/src/contracts/json.ts
- tools/evidence-store/src/contracts/loader.ts
docs_updated_during_phase_3:
- docs/releases.md
- release/docs/guard.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/ci-cd.md
- .claude/skills/os/windows.md
source_files_during_phase_4:
- evidence-client/lib/src/release/comparison.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/proposal.rs
- evidence-client/lib/src/release/reviewed.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/tests/l1/release_comparison.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/release.rs
- scripts/ci/affected_scope.py
- scripts/ci/schema.py
- scripts/ci/release_path.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- scripts/ci/test_local_evidence.py
- .github/ci/schemas/contract.json
- .github/workflows/ci.yml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
docs_updated_during_phase_4:
- evidence-client/docs/release.md
- evidence-client/docs/cli.md
- evidence-client/docs/overview.md
- docs/cicd/schema-versions.md
- docs/releases.md
- docs/topics/ci-cd.md
docs_created_during_phase_4: []
skills_files_updated_during_phase_4:
- .claude/skills/rust-devops/ci-cd.md
source_files_during_phase_5:
- scripts/ci/release_path.py
- tools/test-toolkit/tests/fixtures/release_path/driver.py
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_5:
- docs/releases.md
- docs/cicd/release-planning.md
- docs/cicd/evidence-ingestion.md
- docs/cicd/schema-versions.md
- evidence-client/docs/release.md
docs_created_during_phase_5: []
skills_files_updated_during_phase_5:
- .claude/skills/rust-devops/ci-cd.md
source_code:
- .github/actions/draft-release-notes/action.yml
- .github/actions/draft-release-notes/notes.test.ts
- .github/actions/draft-release-notes/notes.ts
- .github/actions/draft-release-notes/package.json
- .github/actions/setup-release-plz/action.yml
- .github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch
- .github/ci/schemas/contract.json
- .github/lib/strict-json/json.ts
- .github/lib/strict-json/loader.ts
- .github/lib/strict-json/package.json
- .github/workflows/ci.yml
- .github/workflows/release-plz.yml
- .github/workflows/release-publication.yml
- Cargo.lock
- evidence-client/cli/src/release.rs
- evidence-client/cli/tests/l1/release.rs
- evidence-client/lib/src/github.rs
- evidence-client/lib/src/release.rs
- evidence-client/lib/src/release/comparison.rs
- evidence-client/lib/src/release/proposal.rs
- evidence-client/lib/src/release/reviewed.rs
- evidence-client/lib/tests/l1/main.rs
- evidence-client/lib/tests/l1/release.rs
- evidence-client/lib/tests/l1/release_comparison.rs
- prompts/release.md
- release/guard/Cargo.toml
- release/guard/src/main.rs
- release/guard/tests/committed.rs
- release/guard/tests/draft_content.rs
- release/guard/tests/fixtures/draft-report/edit.json
- release/guard/tests/fixtures/draft-report/report.json
- release/lib/Cargo.toml
- release/lib/examples/version_bump_check.rs
- release/lib/src/lib.rs
- release/lib/src/manifests.rs
- release/lib/tests/contracts.rs
- scripts/ci/affected_scope.py
- scripts/ci/release_path.py
- scripts/ci/schema.py
- scripts/ci/test_affected_scope.py
- scripts/ci/test_local_evidence.py
- scripts/ci/test_resolved_plan.py
- scripts/ci/test_schema.py
- sniff/lib/src/network/mod.rs
- tools/evidence-store/src/contracts/json.ts
- tools/evidence-store/src/contracts/loader.ts
- tools/test-toolkit/tests/ci_workflow_contracts.rs
- tools/test-toolkit/tests/fixtures/release_path/driver.py
documentation:
- docs/cicd/evidence-ingestion.md
- docs/cicd/release-planning.md
- docs/cicd/schema-versions.md
- docs/releases.md
- docs/topics/ci-cd.md
- evidence-client/docs/cli.md
- evidence-client/docs/overview.md
- evidence-client/docs/release.md
- release/docs/dependencies.md
- release/docs/guard.md
- schematic/fixes/2026-10-12-windows-aws-lc-entropy-abort/spec.md
implemented: true
completed_phase: 5
---

# Release process implementation plan

## Summary and Definition of Done

CI uses release-plz to calculate a draft Release PR at the current proven main commit H. Its package versions, lockfile and changelog entries pass a Rust guard before the draft opens. The draft includes Z.ai notes where available and deterministic changelog notes elsewhere. The author can edit the draft on GitHub or push edits to its branch. The accepted commit A supplies versions and release bodies. R2 verifies and retains the original proof at H.

Implementation is ready for review when all of the following hold.

- The four existing test groups pass at their current and bumped versions. An opt-in local recipe reproduces the bumped run in a temporary copy.
- The guard gives the same verdict for the same Git objects across host checkout settings. It reports exact package bumps and located reasons for refusal. Outside the permitted release edit, ordinary scheduling applies.
- CI shows the guard result on the current Release PR head. A conforming PR and its accepted commit add zero test cells for the release edit. Earlier work, coverage-policy corrections, contradictory evidence and explicit full-workspace runs retain their ordinary behavior.
- Fixture workflows exercise draft creation, author edits, stale drafts, publication handoff, deterministic notes fallback and partial publication recovery. They demonstrate that the released text comes from A's changelog and that tags would target A. All phases execute non-interactively with fixture credentials, local objects and dry-run integrations. Production review and acceptance are repository operations outside implementation.

## Phase 1 — Establish contracts and repair version assertions

### Necessary Rules

1. **Use the latest rulings.** Ship `release/lib` (package `release`) and `release/guard` (package and binary `release-guard`), both private local crates. The author edits the existing draft directly. Evidence comes from `remove-release-prepare`, `release-package-placement`, `ci-ai-release-notes` and `notes-location` in the spec. The r2 plan's older `release/cli` spelling and H-keyed proposal record yield to this plan's guard path and the later `proven-commit-record` ruling. Use the checked-in Python planner and existing `release_path.py` calculation/publication adapter. The Rust planner migration inherits the comparison contract. Add no Python modules.
2. **Assign integration ownership.** This plan owns the four tests, the release area, the notes prompt and calculation export, the parsed edit, its planner projection, and the hosted guard job. The r2 implementation owns `evidence-client/lib/src/{release,keys,contracts}`, `evidence-client/cli/src/{release,forge}.rs`, and the protected draft and publish orchestration in `.github/workflows/{evidence-ingest,release-publication}.yml`. Use the existing evidence-client storage, qualification and keys as the baseline. Execute the paired release tasks here after the r2 authority and revision primitives are available. These tasks discharge the overlapping release work in r2 Phase 3 and its hosted release wiring in r2 Phase 4. Preserve the planner, scope-receipt restriction and shared notes loader in the staged r2 retirement patches. `release_path.py::_command_update` owns the existing calculation wrapper and `publish/_release_one` owns subprocess publication. Use those seams and keep the shared patched tool, three approved packages, existing bootstrap recovery, disabled crates.io publication and existing distribution policy. None requires a new release UI, command or workflow trigger.
3. **Keep tests meaningful.** Assert exact `queue <version>` and `unchained <version>` output, ignoring the line terminator, from the CLI tests' own `CARGO_PKG_VERSION`. Sniff compares the first line to `format!("sniff {}", env!("CARGO_PKG_VERSION"))` before replacing it with the literal `sniff <version>`; preserve the existing Windows usage normalization. Tree Hugger's structured goldens validate the version prefix against the library's version and retain the emitted `+rev.55` suffix in the golden. Add a public `tree_hugger::PACKAGE_VERSION` constant and use it inside `shared/schema_v2/mod.rs::extractor_version` and the two integration goldens. Normalize only `provenance.extractor_version` on each actual `files[].symbols[]` JSON report record and each JSONL record before the existing canonicalizer, using `<version>` plus the original suffix in both fixture formats. The CLI depends on `tree-hugger` and the producer uses that library's version. A crate version in the CLI tests would be the wrong source. Leave protocol version, generated-file and cache tests intact. S13a already established the defect. The bumped run is verification and no performance or discovery spike is required.
4. **Compare committed objects.** Expose `release::check(repo: &Path, base: &str, head: &str) -> Result<Verdict, GuardError>` and `release-guard check --repo DIR --base H --head COMMIT`. Require full lower-case SHA-1 commit IDs and distinct commits; topology and PR provenance are separate trusted checks described below. Open isolated `gix =0.90.0` with default features off and `sha1`, using `evidence-client/lib/src/git_inputs/gix_backend.rs::GixObjects::open` as the model. Compare trees recursively, skipping identical subtrees and comparing raw Git paths and modes. Do not follow links or do rename similarity detection. An addition plus deletion already fails. Legal edited blobs have mode `100644`; illegal paths identify their raw bytes with reversible escaping. Ignore the worktree and user Git configuration. Emit one JSON document `{schema_version:1,base,head,base_tree,head_tree,outcome,packages,paths,violations}`; `packages` is sorted by name with `{name,manifest,changelog,from,to}`; `paths` is the sorted changed-path set; `violations` contains sorted `{path,code,detail}`. Outcomes `conforming` and `rejected` exit 0 and 1 respectively. Errors exit 2 with one `{schema_version:1,outcome:"error",violations:[...]}` JSON document and available IDs. Distinguish `object-unavailable`, `invalid-input`, `unsupported-path`, `invalid-version`, `ineligible-package`, `manifest-change`, `dependency-requirement`, `lockfile-change`, `changelog-change` and `no-version-bump`. Reuse this typed verdict in publication. Ordinary planner fallback covers all errors.
5. **Read policy at H.** Use `toml 1.0`, `semver 1`, `globset 0.4` with literal separators, and the base Git tree for root manifest, members, package identities and release config. Resolve Cargo's member globs/exclusions over tracked manifest paths with case-sensitive slash matching. Include recursively admitted in-tree path dependencies and respect explicit `package.workspace` ownership; reject unresolved member declarations and ambiguous identity. Resolve path dependencies lexically against the declaring manifest or root for inherited workspace entries. A path through a link or outside the tree cannot establish a workspace identity. Read configuration using `release_path.py::load_release_config` as the behavior reference for workspace release default, named package overrides, duplicate names and repository-relative changelog paths. Read root `[workspace.package].version` for unchanged inherited identities, but accept bumps only to existing literal member versions. Require the root manifest and release config to stay byte-identical. Use `Version::cmp_precedence`, which excludes build metadata. Unknown TOML keys in Cargo manifests and lockfile entries are preserved in semantic comparison.
6. **Prove requirements and resolution.** Compare base and head TOML after subtracting only the proven version fields and the allowed internal requirement values. Walk root workspace dependencies and each member's normal, build, dev and target-qualified tables, preserving alias, source, path and every non-version attribute. An existing path resolves the dependency to its member name and manifest, including inherited workspace aliases and `package` renames. Requirements may change only on existing version-bearing requirements for bumped members. The new requirement must admit the new version even when its text stays the same. Pure path-only entries stay path-only. Root-owned requirements that exclude the new version fail with a located diagnostic that identifies the ordinary prerequisite change. Format-only manifest changes are allowed on manifests with a semantic release edit and are rejected on other manifests. The guard checks untouched dependents too, which catches newly excluded ranges.
7. **Prove the lock graph.** Require an existing root lockfile. Key entries by `(name, version, source)` and identify a bumped local entry by its source-less identity and unique workspace membership. Require a single exact base and head entry for every bump. Resolve each Cargo dependency string, including compact, version-qualified and source-qualified forms, to exactly one entry in its own graph. Apply the local version substitution to both node identities and resolved edges, then compare sorted graphs and every remaining TOML field, including format version, checksums, source and any extra metadata. Reject duplicate identities or edges and missing or ambiguous references. Regression evidence is `Cargo.lock`'s compact dependency strings and source-less workspace package entries. A replacement of a third-party resolution fails even when a local graph change is valid.
8. **Share one changelog reader.** Use `pulldown-cmark 0.13` offsets for top-level level-two headings and reference definitions. The released section is the first versioned heading, with an optional leading `Unreleased` section or header. Accept the configured bracketed version and optional inline comparison link and date. The version token must exactly match the new manifest version. Require one new heading per version and a distinct changelog for each bumped package. Preserve all preexisting content byte-for-byte after stripping the new section and any comparison definition keyed solely by its version, ignoring only blank lines at the splice boundaries. Preserve `Unreleased` content. Require first creation to contain exactly one release section and optional header/`Unreleased`. `sniff/cli/CHANGELOG.md` already has an `Unreleased` section. Pinned release-plz's `ChangelogBuilder::prepend` preserves the old header and inserts the new release above the older ones. Expose `release::changelog::release_section(input: &str, version: &Version)` returning heading and body byte ranges through the private `release-guard changelog-section --repo DIR --commit SHA --path PATH --version VERSION` JSON command for the deterministic draft commit. The command reads its named Git blob and returns `{schema_version:1,heading_start,heading_end,body_start,body_end}`. Prove the publisher uses the same section at A. Reject shared changelog paths for selected packages because the checked-in eligible packages use distinct paths and their notes have one authoritative section per package.
9. **Export release-plz history at the source.** Extend the pinned upstream patch with an opt-in `release-plz update --release-draft-report PATH`. Export `{schema_version:1,packages:[{name,manifest,changelog,from,to,boundaries,commits}]}` with package entries sorted by name. `boundaries` contains the actual historical boundary OIDs. Each `commits` entry is `{oid,paths}` with the package pathspecs as repository-relative literal paths, in release-plz's retained order before changelog message rewriting. Carry package scoping through `Updater::get_package_diff`, `fill_commits` and `calculate_update_result`; retain the path attribution of included commits and collect only real Git IDs. The dependency-only synthetic commit in `dependent_packages_update` is excluded from the provider payload; a dependency-only update with zero real commits uses deterministic notes. `PackagesUpdate::releases` exposes rendered notes and versions but no commit IDs. A reconstructed `git log` would include changes removed by the retained-history walk and miss the exact first-release input. Keep the current archive pin, add `.github/actions/setup-release-plz/release-plz-0.4.3-draft-report.patch`, and include both patch hashes in the cache key. The wrapper's `update --draft-report PATH` passes the flag and keeps `calculation_environment`'s Git attributes safeguards. Keep report data and provider traffic in a private temporary directory and exclude them from the uploaded release inventory.
10. **Generate a real first-release bump.** In draft-report mode only, use release-plz's existing `patch_increment` before changelogs and dependency propagation when a first release would retain its current version. Apply the same rule to a selected dependency-only first release. For an already-tagged package bearing an unpublished manifest version, use the same minimum increment when release-plz selected that package but calculated no movement from H. Ordinary tool invocations retain upstream calculation behavior. This reconciles the spec's requirement for first releases and a strictly increasing manifest version. Pinned `Diff::should_update_version` excludes new packages, `Updater::packages_to_update` still selects them, and the local tag inventory contains no `evidence-client-cli-v*` while its manifest is `0.1.0`. Existing evidence-client bootstrap at `v0.1.0` remains its separately scoped recovery path. Report selection and actual bumped set must match exactly before notes or opening a PR. Empty selection yields no draft. Source: [pinned updater](https://github.com/release-plz/release-plz/blob/release-plz-v0.4.3/crates/release_plz_core/src/command/update/updater.rs) and [version calculation](https://github.com/release-plz/release-plz/blob/release-plz-v0.4.3/crates/release_plz_core/src/version.rs).
11. **Store immutable provenance by PR number.** Use the repository-scoped evidence `Keys` method `release_proposal(pr_number)` for `rb/release-proposals/{number}.json`. Define kind `release-proposal`, schema version 1, and required repository numeric ID and full name, PR number, H, H tree, initial draft head, branch, numeric App bot account ID and sorted distinct package names. Write with `ObjectStore::put_create`; a precondition failure succeeds only on exact canonical body equality. Missing, malformed, foreign or conflicting records fail closed. Read under the read-only R2 credential. Keep proposed versions out of the immutable selection so the author can edit them. Name the branch `release-plz-<full H>-<run_id>-<run_attempt>` with the prefix from trusted configuration and an initial commit rooted directly at H. First look for an existing open App draft with an immutable record at H and preserve its branch. The run-specific suffix permits recovery without overwriting a branch that may have author edits. In the creating invocation recover a lost response by looking up the exact pushed branch and requiring the original head and selected set. On a later invocation, close a positively identified incomplete App draft and recalculate from current main on a new branch. A storage read error is neither a missing record nor authority to close anything. Give the first CI read of an App-created PR three retries at 2, 4 and 8 seconds for a missing record to absorb the open/record race. The remaining missing case runs ordinary CI and fails the release check. Same-H retries preserve edits to complete, recorded drafts and never repoint an edited or closed branch. Evidence is `ObjectStore::put_create`, `Keys` and the spec's final ruling.
12. **Prove the comparison before the planner invokes Rust.** Add an internal r2 command `evidence-client release comparison --event pull_request|push --head SHA [--pr NUMBER] --repo DIR --output json` using existing `GitHubForge`, read-only storage and committed Git objects. Build the comparison client from the trusted revision for this change and leave the installed pinned client in place for anchors, proof overlay and other existing routes. In CI prefilter using the pull-request author and same-repository ID in the event for PRs and GitHub's admitted-commit PR association endpoint for pushes. Treat a possible App match or a failed lookup as requiring fresh scope. Only the exact forge/record verification can enable the exception. For a candidate PR fetch live `GET /pulls/{number}` and current main; require exact event head and repository IDs, base ref main, current base H, App-author numeric ID matching the record and configured bot login/app identity, and merge-base H. For a push query `/commits/{A}/pulls`, require exactly one matching merged App PR, its final head tree equal to A's and its merge commit SHA equal to the admitted SHA. Verify A is on current main's first-parent chain. For a merge commit, require parents H and the final PR head; for a one-commit landed range require first parent H; for a multi-commit rebase compare the ordered first-parent trees of H..A one for one against the linear H..PR-head tree sequence and reject ambiguity. Check the entire landed range so intervening changes cannot appear as release edits. A later admitted tip never inherits an earlier release comparison. Return `{schema_version:1,outcome,reason,pr?,base?,base_tree?,head?,head_tree?,packages?}` with outcomes `ordinary`, `verified` and `unavailable`. Require all comparison fields on `verified`, preserve `pr` and `head` for classified failures, and omit absent fields. Use stable reasons `ordinary-change`, `verified`, `record-missing`, `record-invalid`, `association-mismatch`, `stale-base`, `tree-mismatch` and `comparison-unavailable`. App identity based on verified forge records can classify a release attempt before the storage read; a missing record must still produce a failed Release PR check. Branch, body, labels and event text supply no provenance. Existing `reuse.rs::find_validation` uses the commit-to-PR endpoint; extend `cli/src/forge.rs::pull_request_facts` for the required identity and exact head/base facts.
13. **Apply release equivalence inside the canonical planner.** In `affected_scope.py::main`, after loading candidate metadata/policy and anchor groups and before `calculate_scope`, call the trusted guard once for a verified comparison and verify JSON format, exit code and exact object bindings. A conforming verdict also requires exact package name equality. A rejected verdict still reports its located violations regardless of the partial package list. Use the trusted current main checkout for the planner, guard and comparison client on the classified path, with full history and the candidate commits fetched as Git objects. Add `affected_scope.py --repo DIR` for the candidate workspace. Thread that root through `main`, environment and policy loads, and the existing `read_at_ref`/`diff_against` subprocess readers instead of using their script directory. Keep credentials scoped to the comparison/evidence subprocesses and out of candidate-directed Git, Cargo and planner input reads. The trusted planner alone projects the result. The base rollout commit must contain both binaries' source before release creation is enabled. Under R2 every hosted push uses its fresh anchored scope and every possible App Release PR uses fresh scope, including failed proof lookup. Update `local_evidence.py::verify_scope` to reject a carried `release_comparison` explicitly, including on ordinary routes. Ordinary local planning remains conservative. A proof error retains ordinary selection. For conforming comparisons, call the existing `test_input_references` with the same package/policy arguments as `calculate_scope.select_group` and a reader of the exact candidate tree. An embedded or recognized test-read changelog changes the comparison outcome to rejected with reason `changelog-input` and its path and leaves the existing selection untouched. The guard verdict stays in the projection as the parsed edit result. At publication invoke the same planner in read-only `--event push --base H --head A --repo DIR` mode with the accepted comparison and the actual H..A diff. Require a conforming `release_comparison` even when no environment is available to trim. This proof is separate from the named-package readiness plan. This keeps the input graph in one authority and the guard's parsed comparison in Rust.
14. **Trim by range, not filename.** At the exact PR H..head select an empty diff. For an admitted push at A, keep the range's original base for provenance and select `git_changes(base,H)` for a direct incremental range or `git_changes(anchor,H)` for each incremental anchor group whose anchor is H or an ancestor of H. Leave full groups, incomparable/invalid anchors, explicit full dispatch and release-readiness plans on ordinary selection. An anchor at A already owes no release diff. Keep the actual plan head A, original anchor data, `apply_policy_delta` and inherited blocker checks. Recomputing the preceding diff preserves an earlier edit to a manifest or lockfile also touched by the release. Blind path subtraction would lose it. No new proof is synthesized for A, and descendant events use ordinary evidence matching. Existing `coverage_anchor_groups` owns per-anchor diffs, `calculate_scope` owns policy correction, and the R2 evidence client continues to supply anchors.
15. **Use one reporting projection.** Add optional `release_comparison` to resolved plan v7 with required `pr,head,outcome,reason,applied_environments` and optional `base,verdict`. Use outcomes `conforming`, `rejected` and `unavailable`. A nonempty application list requires a conforming result. An unavailable verdict is omitted. A conforming comparison with no incremental range to trim has an empty application list. Keep the actual net-diff inventory and preserve untrimmed group inventories through the existing merge and use the comparison metadata to describe the selection adjustment. Include it for classified release attempts only. Bind it to plan head and validate H, verdict/package ordering, permitted reasons and environment application. Update `schema.py::RESOLVED_PLAN_FIELDS`, the generated contract, the strict readers and fixtures that assert the optional field set, and `docs/cicd/schema-versions.md`. Keep generation 7 as an additive field like `release_scope`. `evidence-client::qualification::plan::read_plan` can continue reading older documents; any reader using the new field validates it. `apply_accepted_cells` preserves the field; a local scope receipt carrying it cannot be used in hosted selection. Show the projection in a `Release guard` job in `ci.yml` from the exact plan artifact, with path/code diagnostics in the summary. Use job status for the check and add its result to `ci-gate.needs` with the existing generic success/skipped fold. An ordinary PR skips the job. Carry the classified-PR flag from the trusted prefilter even on a failed scope step. A classified Release PR job runs after scope regardless of scope's success and fails on an absent, stale or unusable projection. A PR with unauthenticated provenance cannot get a green release check. No additional checks-write credential is needed. Keep sanitized run summaries and the existing plan and publication artifacts as the decision record.
16. **Bound the provider and confine its output.** Put the private CI notes adapter in `.github/actions/draft-release-notes/notes.ts` with a composite action using the existing `actions/setup-node@v6` Node 22 convention and `node --experimental-strip-types`. Use Node's fetch and the existing strict TypeScript loader at `tools/evidence-store/src/contracts/loader.ts::loadStrict`. Move that loader and its small JSON model to `.github/lib/strict-json/` and have the evidence-store tool re-export them for as long as it ships. This avoids a runtime dependency on the retiring tool. Pass only the trusted prompt and committed, package-scoped first-parent patches and full messages for the exported IDs (root against the empty tree). Restrict paths to the exported package inputs, disable external diffs/text conversion and omit binary patch bodies. Reject out-of-scope or missing objects, credential-like input, and oversize input to deterministic fallback. Apply the same scan to patches and messages. Refuse PEM private-key blocks, bearer headers, recognized provider key/token prefixes, and lines assigning a token, password, secret or API key to a non-placeholder literal. A secret-bearing filename also selects fallback. Binary bytes never enter the request. Never send env values, raw worktree files, config secrets, or unrelated history. Cap each package input at 256 KiB and the response at 64 KiB, set one 45-second timeout per package with no retry and disable redirects. Use non-streaming `POST https://api.z.ai/api/paas/v4/chat/completions`, Bearer `ZAI_API_KEY` and model `glm-5.3-flash`, with no tools. Read only the returned message content, requiring a completed reply and an exact JSON object of `{notes:string,bump:"patch"|"minor"|"major"}`. Require nonempty Markdown prose and reject extra top-level headings at levels one and two, raw HTML, link definitions and control characters other than tabs and line ends. Emit a bounded local result `{schema_version:1,packages:[{name,source,notes?,bump?,reason?}]}`; source is `ai` or `deterministic`, and failed or skipped packages carry a fixed reason only. Treat quoted input as data in the prompt and never evaluate returned text. Package-specific fallback preserves release-plz's generated section and reports a short fixed reason without raw request, response or key. Hold the key in that one step's environment. The draft-writing steps alone receive App or writer credentials. Keep final notes in the changelog section. List versions, note sources and any recommended bump in the draft body together with a copy of each section's prose. Cap the generated body at 60 KiB by omitting copies in sorted package order from the end and linking to their changelog paths. Build the body with safe Markdown escaping for metadata. Provider behavior follows the [model documentation](https://docs.z.ai/guides/vlm/glm-5.3-flash) and [chat API](https://docs.z.ai/api-reference/llm/chat-completion).
17. **Enforce the handoff at publication.** The protected job recalculates the expected scope and requalifies H on every required environment for the selected set, including the planner's actual consumer compile seam. Capability gaps fail release readiness. Before any new tag, bind the accepted comparison and its input-safety outcome to A, require exact selected names and valid new tags, then pin the guard verdict and H proof using r2's authorization. Hash the canonical verdict bytes with the same `biscuit_hash::sha256_hash_bytes` already used by `release/authorize.rs` for evidence pins. Never publish from a draft, an ordinary manual bump, a failed guard or a stale comparison. Reuse existing prepared-batch recovery only after its first matching authorized tag, as specified by r2, and keep the authorized A as release and distribution target. Keep `release-plz.yml::release-dry-run` credential-free for App and R2 writes. `release_path.py::_release_one` runs from the authorized checkout and obtains notes from its changelog; test a changed PR description and an edited changelog to distinguish their effects.

### Input Robustness Matrix

Default for every invalid shape is a located error, no equivalence, no provider launch for malformed input, and no release side effect. The hosted planner still runs its ordinary work. A malformed provider response falls back for that package. Test each shared validator once with a valid, real-tool control and one edit per cell. Each additional caller gets its control and one malformed field. Assert through `release::check`, comparison and storage public results, the planner's resolved plan or the notes adapter's result.

- **TOML loader.** Use real Cargo/release-plz excerpts and exercise duplicate keys, trailing garbage and TOML dotted/inline-table spelling. Shared structural validators cover required text/SemVer, booleans, integer format version, table, and array of nonempty strings/tables. Cover missing, wrong whole value, wrong one/every element and empty where the type permits them. TOML has no null literal. Missing release config workspace/package override uses release-plz defaults; empty package override list means no overrides. An omitted changelog override uses the member directory. Omitted Cargo dependency tables mean no declarations, omitted path-dependency versions mean no version requirement, and omitted lock edge lists mean zero edges. Empty dependency tables and edge lists explicitly express zero members. Absent lock source represents local identity; empty source is invalid. Required member name/version and lock format/package identities have no defaults. An empty exclusion list means no exclusions.
- **Strict JSON loaders.** For new Rust wire commands validate exact types/fields and reject duplicate keys, trailing garbage, non-finite literals and invalid UTF-8 at the loader. Reuse the evidence client's strict canonical readers for evidence records and forge comparison data. Use existing `schema.loads_strict` for Python's verdict and plan reads. Use a duplicate-aware JSON parser for the notes adapter, including the nested model content. Run the common field matrix for object, nonempty string/OID/path, enum, positive integer, string/object array and required package set. Explicit null is invalid except GitHub's documented unmerged state and missing/deleted fork repository; those cases are recognized as unmerged or ineligible. Older/ordinary plans may omit `release_comparison`; a present null is invalid. An empty changed-path/package array can occur on rejection, never on a conforming verdict. A valid draft report may contain zero packages, and a selected package may have zero real commits, which selects deterministic notes. Optional missing provider key is the deterministic no-request path. Check unsupported versions before reading contract fields.
- **CLI wiring and review.** Exercise one control and one malformed or unavailable input per distinct loader at its command boundary. Assert location and zero side effects. Search new loader paths for load-bearing `serde(default)`, absence-collapsing `Option<T>`, `filter_map` on typed elements, `unwrap_or_default()` and parse `.ok()`. A finding must report every peer shape of the affected validator and loader. Changelog and prompt syntax are text grammars and use the focused behavior fixtures below.

### Wave 1 — Independent version repairs

- [x] **Queue versions**
  - Update `cli_shows_version` and `cli_short_version_works` in `queue/cli/tests/cli_integration.rs`. From `queue/` run `just test -E 'test(=cli_shows_version) | test(=cli_short_version_works)'`.
- [x] **Unchained version**
  - Update `test_version` in `unchained-ai/cli/tests/cli.rs`. From `unchained-ai/` run `just test -E 'test(=test_version) & package(unchained-ai-cli)'`.
- [x] **Sniff banner**
  - Update `help_output_snapshot` and its snapshot in `sniff/cli/tests/l1/`. Run `just test -E 'test(=snapshots::help_output_snapshot) & package(sniff-detection-cli)'` from `sniff/`.
- [x] **Extractor goldens**
  - Update `tree-hugger/lib/src/{lib.rs,shared/schema_v2/mod.rs}`, `tree-hugger/cli/tests/symbols/golden.rs` and the `symbols.json` and `symbols.jsonl` goldens. Run `just test -E 'test(=golden::json_symbols_over_multi_match_the_golden) | test(=golden::jsonl_symbols_over_multi_match_the_golden)'` from `tree-hugger/`.

### Checkpoint 1

- [x] **Verify current versions**
  - Collect passing results from all four groups and confirm the modified snapshots preserve all version-independent fields.

## Phase 2 — Build and verify the release guard

- [x] **Scaffold release area**
  - Register the two crates in root `Cargo.toml` and update the root lockfile. Set `publish = false`, canonical area Just recipes, CI L1 metadata, the area README and dependency documentation. Keep `release` independent of evidence-client and HTTP, and use `gix`, `toml`, `semver`, `globset`, `serde`, `serde_json`, `thiserror` and the changelog parser. Put module wiring and shared verdict/path types in `release/lib/src/lib.rs` before dispatching the module work.

### Wave 2 — Independent guard modules

- [x] **Read Git trees**
  - Implement `git.rs` for isolated Git object access, exact commit and tree identities, and raw path/mode enumeration. Test dirty checkout, CRLF checkout, unreadable object, deletion, addition, executable change and symlink refusal with temporary Git repos. Use existing `git_metadata` tests as the Git-object parity model.
- [x] **Validate Cargo manifests**
  - Implement `manifests.rs` and its real-tool fixtures for eligibility, exact manifest/dependency equality, inherited/renamed target dependencies and located malformed input. Include a dev or build dependency incompatible after the bump and a build-metadata-only edit.
- [x] **Compare lock graphs**
  - Implement `lockfile.rs` and tests for matching substitution, version-qualified edges, same-name external entries, changed registry version/source/checksum/edge/format, duplicate edges and unresolved identities.
- [x] **Verify changelog sections**
  - Implement `changelog.rs` with read/replacement spans and preserve the historical body. Cover first creation, edited prose, version override, invalid heading, historical rewrite, unrelated reference changes, and heading-like text inside a fence.

### Wave 3 — Independent verification tools

- [x] **Assemble guard command**
  - Assemble the modules behind `release::check` in `guard.rs` and the thin binary. Build Git-object fixtures covering a release-plz-shaped edit, valid author overrides including dependencies and lockfile, formatting within a valid bump, an independent format-only edit, ineligible bump, root change, extra paths, rename, branch spoofing, and every outcome in the input matrix. Assert only versioned data on stdout and 0/1/2 exit codes.
- [x] **Add bump rehearsal**
  - Add `just -f release/justfile test-version-bumps`, wrapping a private Rust example `release/lib/examples/version_bump_check.rs`, with `test-toolkit`/temporary-directory support for host-independent paths and cleanup. Copy tracked files from the current checkout plus untracked nonignored files, including the just-edited fixtures and excluding build outputs and Git admin files. Initialize a scratch Git repository for tools requiring Git discovery. Use Git with NUL-delimited file lists only at the rehearsal's copy boundary, preserve executable bits and symlinks without following them, and reuse the invocation's existing Cargo target directory. Bump `queue-cli`, `unchained-ai-cli`, `sniff-detection-cli`, `tree-hugger`, and `tree-hugger-cli` by one patch, updating existing incompatible path requirements and replacing corresponding local lock entries and qualified edges. Check the semantic lock delta with the Phase 2 lock comparator and run the Phase 1 filters through their area recipes with `--locked --offline`. Require pre-cached dependencies and run with Git prompts disabled. Keep all writes under the temporary copy or ordinary build cache. The recipe is local and opt-in, with no CI suite registration.

### Checkpoint 2

- [x] **Prove guard prerequisites**
  - Run `just test` and `just lint` in `release/` and run the opt-in bump rehearsal. Confirm the lean guard dependency tree with `cargo tree --locked -p release-guard`. The prerequisite test groups and guard pass before CI can use equivalence.

## Phase 3 — Generate and validate draft content

### Wave 4 — Calculation and provider

- [x] **Export calculation report**
  - Add the second release-plz patch and modify the setup action cache/test steps. Enable the draft-report mode only in the protected calculation and its dry run. Extend `release_path.py::_command_update` to pass through `--draft-report`, covering history selection, paths, no selection, first-release bump, dependency-only bumps and renamed historical manifests. Add a fixture from the pinned patched tool with a first release, a tagged package, a reverted change and a dependency-induced selection. Keep release calculation and output validation in disposable copies.
- [x] **Draft scoped notes**
  - Add `prompts/release.md` and the provider adapter. The prompt asks for functionality, changed public interfaces and migration steps, fixes and one bump suggestion. Implement Rule 16 with a dependency-injected transport in tests. Exercise success, missing key/prompt/history, provider/model refusal, timeout, truncation, malformed or unusable output and attempted extra headings. Test per-package fallback with successful siblings. Run the provider fixtures with `node --experimental-strip-types --test .github/actions/draft-release-notes/notes.test.ts`. No fixture calls the provider. Ensure the action uses only the trusted prompt and bytes obtained from the verified calculation's committed inputs.

### Draft assembly

- [x] **Assemble draft content**
  - Add the private `release_path.py draft-content --repo DIR --head H --report PATH [--notes PATH] --output PATH` operation. With the report alone it validates the guarded deterministic commit and writes a draft summary. After the notes step it joins the report and validated notes against that same deterministic commit and passes exact section spans to the TypeScript splicer. Return `{schema_version:1,base,head,packages,body}` with package names and provenance metadata sorted by name. Make that narrow command private to the hosted notes/content path, with TypeScript splice logic receiving byte offsets and revalidating the output through the guard. Preserve deterministic bytes on fallback. Stage the draft content in the disposable calculation checkout and guard the resulting candidate commit against H. Build the PR description from that result, with package names/versions and provider or deterministic notes source. Guard both deterministic calculation and final draft. Failure in validated notes application restores the deterministic section before the second guard.

### Checkpoint 3

- [x] **Rehearse draft calculation**
  - Extend `release-plz.yml::release-dry-run` locally through the existing dry-run fixtures so the report, guarded diff and fallback PR description can be inspected without a release credential. Exercise an AI-success fixture and verify that its returned bump does not alter versions. Assert no proposed draft for an empty selection and a calculation error for ineligible, changelog-only or root-manifest changes.

## Phase 4 — Connect trusted comparison and CI planning

### Wave 5 — Planner and provenance

- [x] **Verify release provenance**
  - Implement the paired r2 record and comparison contract (Rules 11–12) in the existing evidence-client entry points. Use fake forge and memory store fixtures for conditional creation, retries, missing and foreign records, concurrency, App identity, current/stale base, force-pushed head, merge, squash and linear rebase; a retargeted base, a later tip and any accepted-tree mismatch fail provenance.
- [x] **Project guard verdict**
  - Implement the narrow invocation and exact comparison in `affected_scope.py::{main,coverage_anchor_groups,calculate_scope}`, retaining the existing input detector and policy corrections. Add v7 metadata validation in `schema.py`, regenerate `.github/ci/schemas/contract.json`, and extend `test_affected_scope.py` and `test_resolved_plan.py`. Fixture tests inject the comparison adapter and fake only external process results. Include a real guard fixture for the full admissible handoff. Cover older range that touches the same lockfile, exact-H anchor, older anchor, full anchor fallback, reopened cell, known embedded/test input, explicit full dispatch, scope receipt refusal, malformed verdict, ordinary PR and zero execution cells on a fully proven release.

### Workflow projection

- [x] **Report guard check**
  - Wire fresh scope, trusted build, read-only comparison and `Release guard` projection into `ci.yml`. Fetch immutable candidate objects without building guard code from the PR. Grant only pull-request read in scope alongside its existing permissions. Keep untrusted candidate strings out of inline shell and escape annotation bodies. Use the published plan for guard job output through each PR synchronization. Keep `ci-gate`'s fold and add the job to its dependencies. Extend `tools/test-toolkit/tests/ci_workflow_contracts.rs` and the existing companion suites with trust-source, exact-SHA, secret separation and no-unplanned-work assertions.

### Checkpoint 4

- [x] **Verify CI projection**
  - Run `python3 scripts/ci/test_affected_scope.py`, `python3 scripts/ci/test_resolved_plan.py` and `python3 scripts/ci/test_schema.py` and the focused Rust workflow contracts via `cargo nextest run --locked -p test-toolkit --test ci_workflow_contracts -E 'test(release) | test(plan_schema)'`. The root `just test` accepts package selectors only, so the focused workflow run uses nextest directly. From `evidence-client/` run `just test`. Check both rejection and success with a written plan and the same projected job result. The production job becomes eligible when the trusted guard and record reader are present in the main checkout. Fixture activation exercises the same branch without a publication credential.

## Phase 5 — Integrate publication and validate the rollout

- [x] **Connect draft lifecycle**
  - Wire the r2 protected creation job to calculate at H, call the canonical release plan and readiness reader for the reported package set, draft notes, prove the final edit and recheck current main immediately before opening. Serialize with the existing `r2-release-publication` concurrency group. Mint the App token only at the write boundary, open a draft with the configured prefix, and create the immutable record with the protected writer. Recheck main after the write and close a stale draft from verified provenance. A newer ordinary merge closes the verified stale draft, and a same-H rerun preserves edits. A stale H or credential/record error cannot authorize release. Keep `evidence-ingest.yml`'s post-merge call and protected dispatch as the orchestration entry points. Exercise all write calls through the in-memory fixture path.
- [x] **Bind accepted publication**
  - Connect r2's `release/{readiness,authorize,reconcile,publication}.rs` and `contracts/release_manifest.rs` to the Rule 17 handoff. Run publication against authorized A with the existing per-package command and recovery logic. Assert in the release-path driver that a tag and body would use A, with the accepted author edit from the correct version heading and no use of PR-body prose. Cover selection mismatch, unusable tag, conflicting H evidence, no authorization on ready-for-review alone, stale calculation during the provider call, replay after the first authorized tag, and a fixture publication refusal on an embedded/read changelog. Keep existing distribution-proof validation, release authority, bootstrap path and crates.io disablement.

### Wave 6 — Independent closure work

- [x] **Document release behavior**
  - Update `docs/releases.md`, `docs/cicd/{release-planning,evidence-ingestion,schema-versions}.md`, the resolved-plan schema docs, `evidence-client/docs/release.md` and the rust-devops skill. Coordinate schema-doc ownership with Phase 4. Explain the author workflow, draft edit/version constraints, recovery and fallback, exact comparison/coverage preservation, publication proof at H and A, and intentional version-dependent output and tree-hugger cache misses. Keep current behavior in the docs and record the first-release generator detail and r2 contract adjustments in the implementation log.
- [x] **Rehearse release handoff**
  - Run focused release workflow contracts, the release/evidence-client L1 suites, linters and the credential-free dry-run fixture. Verify configured changelogs, valid version edits, fallback text, unchanged older entries and final published content from A. Verify with Git fixtures that candidate scripts cannot return an accepted guard result or bypass the planner via a scope receipt. Use the Phase 2 local bump results for final evidence. The handoff rehearsal covers the changed workflow and authorization surfaces. Do not trigger a live release or full-scope hosted CI for this rehearsal.

### Checkpoint 5

- [x] **Record implementation proof**
  - In the implementation log record commands and results, an example guard verdict, a valid and rejected canonical-plan projection, the dry-run release inventory and example draft descriptions for drafted and deterministic notes. Include evidence for every Summary item. Production rollout uses the existing protected main workflows after review. This implementation ends ready for review with `plan.md` checked off and the feature in its active directory.