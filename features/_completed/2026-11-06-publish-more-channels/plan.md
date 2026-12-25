---
kind: plan
total_phases: 3
created: 2026-11-19
status: planned
phase: 4
agent: codex/gpt-6.2-sol
yolo: true
source_files_during_phase_1:
- scripts/ci/distribution.py
- scripts/ci/test_distribution.py
- scripts/ci/fixtures/distribution/dist-plan-biscuit-hash-cli-npm.json
- scripts/ci/requirements-distribution.txt
- scripts/distribution/npm_package.py
- scripts/distribution/test_npm_package.py
- scripts/distribution/npm/dist-0.34.0/binary.js.patch
- scripts/distribution/npm/dist-0.34.0/binary-install.js.patch
- scripts/distribution/fixtures/npm/
- scripts/distribution/pypi_wheel.py
- scripts/distribution/test_pypi_wheel.py
- scripts/distribution/fixtures/wheel/
- scripts/distribution/inspect_archive.py
- scripts/distribution/requirements-wheel.txt
- scripts/distribution/requirements-wheel-linux.txt
- scripts/distribution/run_suites.py
- scripts/distribution/build.sh
- .github/distribution/build-images.json
- .github/workflows/distribute-binaries.yml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_1:
- docs/distribution.md
docs_created_during_phase_1:
- scripts/distribution/fixtures/wheel/README.md
skills_files_updated_during_phase_1:
- .claude/skills/os/build-hosts.md
- .claude/skills/os/macos.md
packages:
- repo-deps
- test-toolkit
source_files_during_phase_2:
- scripts/ci/distribution.py
- scripts/ci/test_distribution.py
- scripts/distribution/registry_publish.py
- scripts/distribution/test_registry_publish.py
- scripts/distribution/verify_registry_install.py
- scripts/distribution/test_verify_registry_install.py
- scripts/distribution/npm/fixture-route.js
- scripts/distribution/fixtures/registry-install/detect-libc-2.1.2.tgz
- scripts/distribution/fixtures/registry-install/.gitignore
- scripts/distribution/tap.py
- scripts/distribution/test_tap.py
- scripts/distribution/publish-tap.sh
- scripts/distribution/run_suites.py
- .github/workflows/distribute-binaries.yml
- .github/actions/setup-dist/action.yml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_2:
- docs/distribution.md
- docs/releases.md
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
- .claude/skills/os/macos.md
source_files_during_phase_3:
- scripts/ci/distribution.py
- scripts/ci/test_distribution.py
- scripts/distribution/registry_publish.py
- scripts/distribution/test_registry_publish.py
- scripts/distribution/verify_registry_install.py
- scripts/distribution/test_verify_registry_install.py
- scripts/distribution/fixtures/pypi/uv.json
- scripts/distribution/fixtures/pypi/uv-0.9.5.json
- scripts/distribution/requirements-uv.txt
- scripts/distribution/pinned-python.sh
- .github/workflows/distribute-binaries.yml
- .github/actions/setup-dist/action.yml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
docs_updated_during_phase_3:
- docs/distribution.md
- docs/releases.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/rust-devops/ci-cd.md
source_code:
- scripts/ci/distribution.py
- scripts/ci/test_distribution.py
- scripts/ci/fixtures/distribution/dist-plan-biscuit-hash-cli-npm.json
- scripts/ci/requirements-distribution.txt
- scripts/distribution/npm_package.py
- scripts/distribution/test_npm_package.py
- scripts/distribution/npm/dist-0.34.0/binary.js.patch
- scripts/distribution/npm/dist-0.34.0/binary-install.js.patch
- scripts/distribution/npm/fixture-route.js
- scripts/distribution/fixtures/npm/
- scripts/distribution/pypi_wheel.py
- scripts/distribution/test_pypi_wheel.py
- scripts/distribution/fixtures/wheel/
- scripts/distribution/inspect_archive.py
- scripts/distribution/requirements-wheel.txt
- scripts/distribution/requirements-wheel-linux.txt
- scripts/distribution/requirements-uv.txt
- scripts/distribution/registry_publish.py
- scripts/distribution/test_registry_publish.py
- scripts/distribution/verify_registry_install.py
- scripts/distribution/test_verify_registry_install.py
- scripts/distribution/fixtures/registry-install/detect-libc-2.1.2.tgz
- scripts/distribution/fixtures/registry-install/.gitignore
- scripts/distribution/fixtures/pypi/uv.json
- scripts/distribution/fixtures/pypi/uv-0.9.5.json
- scripts/distribution/tap.py
- scripts/distribution/test_tap.py
- scripts/distribution/publish-tap.sh
- scripts/distribution/pinned-python.sh
- scripts/distribution/run_suites.py
- scripts/distribution/build.sh
- .github/distribution/build-images.json
- .github/workflows/distribute-binaries.yml
- .github/actions/setup-dist/action.yml
- tools/test-toolkit/tests/ci_workflow_contracts.rs
documentation:
- docs/distribution.md
- docs/releases.md
- scripts/distribution/fixtures/wheel/README.md
- .claude/skills/os/build-hosts.md
- .claude/skills/os/macos.md
- .claude/skills/rust-devops/SKILL.md
- .claude/skills/rust-devops/ci-cd.md
implemented: true
completed_phase: 3
---

# Publish CLIs through npm and PyPI

## Summary and Definition of Done

Extend the existing binary distribution workflow to publish a checksum-verifying npm installer and four platform-specific PyPI wheels. Both channels ship the command from the exact GitHub Release build. The deployment policy at the tag and on main controls publication, and recovery reuses the original bytes. The rollout begins with `bh`, then `bf`, for each registry.

- Credential-free verification covers the four-target matrix for both commands, installs real payloads in isolation on the implementation hosts, and exercises unsupported-platform errors, policy refusals, conflicts, and interrupted publication. Existing binary distribution, recovery bundles, and rollout evidence continue to work.
- The same workflow can publish an approved stable version and verify an exact-version public install on each of the four native targets. It records the upload state separately from each installation result and produces a rollout candidate tied to the tag, commit, and run.
- All three implementation phases run unattended. Production acceptance is part of operating the released workflow after implementation review. The current `bh` and `bf` v0.1.0 Releases have zero assets, the checkout's deployment policy disables both packages, and the rollout ledger has zero verified entries. Review receives dry-run evidence and the exact production sequence below. Mark a channel live only with the stated registry evidence.

## Phase 1 — Establish approval, packaging, and recovery contracts

### Necessary Rules

1. **Keep the release owners and rollout order.** Use the handwritten `.github/workflows/distribute-binaries.yml` and its existing `release: published`, `recover`, and `verify` paths. `_command_preflight` → `select_release` → `gate_rollout` keeps its release proof, tag and checkout identity, and two policy snapshots. Keep the existing recovery proof variants and the assets-only exception for `evidence-client-cli`. Rulings `pypi-wheel-source` and `crates-io-deferred` require wrapping existing binaries, keeping `install` disabled, and leaving crates.io, the release-plz allowlist, and Git-only mode outside this change. The current allowlist has `sniff-detection-cli`, `git-wt-cli`, and `evidence-client-cli` overrides. Implementations leave production approvals and the live ledger as found. The first-chain and channel gates below consume the real rollout evidence once it exists.

2. **Resolve names at one boundary.** In `scripts/ci/distribution.py`, share a channel-aware name validator across `parse_policy`/`_channel`, `select_verification`, and `Selection.from_json`. npm accepts lowercase names with an alphanumeric first character in each component and only ASCII alphanumeric characters, dots, underscores, or hyphens thereafter. Allow an optional single `@scope/`, limit the entire name to 214 characters, and reject unscoped `node_modules`, `favicon.ico`, and Node built-in module names. Use the reserved built-in names from `validate-npm-package-name` 7.0.2 as vendored by npm 11.21.0, limited to names the distribution grammar accepts. Keep the checked-in set in `distribution.py` with its source. PyPI accepts ASCII letters, digits, dots, underscores, and hyphens, with an alphanumeric first and last character. Store PyPI destinations in canonical lowercase with each run of `[-_.]+` replaced by a single hyphen. Apply the same rules to `true` after expanding it to the Cargo name. Key duplicate detection by channel and canonical destination, so equivalent PyPI spellings compare equal across tag and main and duplicate owners fail at the second field. Preserve `_CHANNEL_NAME` for existing portable names and ledger pending identifiers. Reject string values for `install` as required by the spec. Leave other channel semantics as implemented. Evidence comes from `_channel`, the exact name comparison in `select_release` and `_recheck_policy`, [npm naming guidance](https://docs.npmjs.com/package-name-guidelines/) [Pinned built-in names](https://github.com/npm/cli/blob/v11.21.0/node_modules/validate-npm-package-name/lib/builtin-modules.json), and [PyPA name normalization](https://packaging.python.org/en/latest/specifications/name-normalization/).

3. **Enforce stable versions on the new routes.** Add npm and uv to `SUPPORTED_CHANNELS`. Require the version text to equal the parsed numeric major, minor, and patch joined by dots for a selection with at least one active registry. Reject prerelease and build metadata and reject a GitHub Release flagged as prerelease. Apply the shared check after tagged/current channel intersection in `select_release`, when creating or reading a registry-enabled `Selection`, and immediately before publisher commands. Preserve prerelease handling for the existing routes. Preserve the ignored result for unapproved tags, channel dropping for revocation observed at preflight, located mismatched-name errors, and errors for active unsupported channels. Evidence comes from `recognize_tag`, the manifest-version comparison and `prerelease` record in `select_release`, and the spec's stable-only requirement.

4. **Gate claims using actual installs.** Keep `RolloutEntry.incomplete` based on `ROLLOUT_CHANNELS`' original archive, shell, brew, and binstall results. Require a verified complete `bh` chain before any registry publication, including for `bh` itself. Within each new channel require a verified `bh` pass before `bf`, and both passes before the other six roster commands may use it. Extend `check_rollout`, `check_policy_rollout`, and `gate_rollout` with active channels. The runtime gate validates each distinct supporting run through `check_rollout_run`. The policy check validates ledger contents locally. Apply gates only to requested channels, so a PyPI blocker cannot prevent npm or ordinary distribution for other packages. Evidence comes from `check_rollout`'s first-package bypass, `gate_rollout`'s successful-run check, and the spec's first-chain and per-channel sequence.

5. **Preserve ledger entries and expose per-target results.** Add one optional entry field `registries` to `_rollout_entry`. When present it is a nonempty map keyed by the active registry channels `npm` and `uv`, each with exactly `name`, `publication: complete`, and `targets` mapping the four selected Rust targets to `pass`. Omit this field for older entries and for new entries with no active registry. Retain the existing `channels` and `targets` shapes and one-entry-per-tag invariant. A matching prior pass needs the appropriate package and registry, and the earlier package's own destination as recorded at its qualifying release. Extend `rollout_candidate` and `_command_rollout_candidate` to require a complete publication receipt covering the exact bundle file set plus four identity-matching install receipts for each enabled registry. The workflow's separate artifacts and step summaries carry failed, partial, or pending outcomes. The verified ledger carries successful runs only, consistent with `check_rollout_run` and the existing candidate job.

6. **Separate GitHub assets from registry payloads inside the same bundle.** Keep `expected_release_assets`, `bundle_assets`, and `upload_order` scoped to GitHub files. Add `expected_dist_artifacts(selection)` for `validate_plan` and require the raw `{package}-npm-package.tar.gz` installer entry for npm, with kind `installer`. The pinned `DistGraphBuilder::add_npm_installer` derives the artifact ID from the Cargo package and produces a `package/` root. Check the effective four target mappings in the generated wrapper; dist's platform fragments can describe compatibility aliases. Keep `build_provenance` and `assets/` tracking the GitHub files only. Use schema 1 with its unchanged layout for releases that select neither registry. For registry builds write schema 2, adding `registries/` and a required `registries` map in `bundle.json`, keyed by active channel and exact filename with byte size and lowercase SHA-256. Each channel record has exactly `name` and `files`; each filename in `files` maps to `size` and `sha256`, with `audit_sha256` additionally required for uv. The package, tag, version, and commit come from the surrounding bundle record. npm has one deterministic `{package}-npm-package.tgz`; uv has exactly the four wheel filenames from rule 9. Keep the existing 90-day `distribution-bundle` artifact and require origin run validation through `check_bundle` and `check_bundle_run`. With an original bundle, accept only a fresh selection identical to the stored build identity, allowing removal of a stored npm or uv destination explicitly shown in fresh `revoked_channels`. Validate the original payloads, plan, and provenance against the stored selection, and derive publish eligibility solely from the fresh one. A newly enabled channel or changed destination never borrows old bytes. Evidence comes from `BUNDLE_IDENTITY`, the exact file checks, `reuse-bundle` and the spec's original-bundle retry rule.

7. **Generate and harden npm in the existing package step.** Emit `installers = ["shell", …, "npm"]`, `npm-package` for the leaf and `npm-scope` for the scoped prefix in `render_dist_config`; no publish-job setting. Harden the real dist output with `scripts/distribution/npm_package.py` and version-specific checked-in patches for its `binary.js` and `binary-install.js`. Check that required patch anchors match exactly once and that the generated manifest and shrinkwrap agree on name, version, single command and expected scripts. Require the canonical repository URL and exactly one canonical artifact download base, ending in `/releases/download/{tag}`. Keep the generated entrypoints, shrinkwrap, and proxy/HTTPS download path. Restrict selection to the four exact target mappings, with `os.release()` Darwin major at least 24 and glibc at least 2.35 via `detect-libc`; report an actionable refusal for unsupported CPU, OS, libc, unknown floor, and below-floor cases before downloading. At package time embed each archive SHA-256 from `read_checksums` after `installers.py check-sums`; at install time verify the downloaded archive before tar extraction. Extract into a temporary sibling and expose the executable only after successful extraction and validation; clean temporary files on failure. Keep argv/stdin/stdout/stderr forwarding and preserve numeric exit codes, reporting signal termination with exit `128 + signal number`. Repack in sorted order with fixed tar and gzip metadata. The upstream templates extract immediately after writing the download, do not check Darwin's floor, and pass `spawnSync().status` directly to `process.exit`. [Pinned dist npm sources](https://github.com/axodotdev/cargo-dist/tree/v0.34.0/cargo-dist/templates/installer/npm)

8. **Reconcile exact bytes before writing.** In `scripts/distribution/registry_publish.py`, use the npm full packument and PyPI's project/version JSON APIs with public production HTTPS endpoints. Accept a 404 as missing, refuse invalid metadata, yanked expected wheels, unexpected files for the exact PyPI version, and all transport errors after bounded retries. Download each existing expected file from `registry.npmjs.org` for npm and `files.pythonhosted.org` for PyPI. Enforce HTTPS and the same host across redirects, stream-compare the full bytes to the bundle, and retain the digest. Compare the entire current release file set before starting a registry write. On a write error or a concurrent existing-version response, repeat read-only reconciliation with bounded polling and accept success only after all expected remote bytes match. Never republish an identical file or overwrite, yank, or delete a conflicting one. Produce a separate per-channel publication receipt with tag, commit, package, version, name, run ID and per-file digest, byte length and outcome `uploaded`, `reused`, `missing`, or `conflict`. Preserve partial receipts on failure and fail closed on ambiguous responses. Recovery uses the existing `recover` dispatch with the original Package run ID. The existing GitHub asset flow already requires that bundle once the Release holds an expected asset. [npm publish behavior](https://docs.npmjs.com/cli/v12/commands/npm-publish/) [PyPI JSON API](https://docs.pypi.org/api/json/)

9. **Create wheels from inspected archives.** Use `scripts/distribution/pypi_wheel.py`, the standard-library ZIP writer, and the member validation in `inspect_archive.py::check_archive`. Extract only validated regular members. Copy the exact command bytes with executable mode to `{distribution}-{version}.data/scripts/{command}`. Use the same `{distribution}-{version}` stem for `.dist-info`. Use the normalized PyPI name with hyphens replaced by underscores in the filename and paths. Write deterministic ZIP metadata, `WHEEL` with `Root-Is-Purelib: false`, Core Metadata 2.4 with project/version, manifest SPDX license expression and a tagged source URL, `LICENSE` and `THIRD-PARTY-NOTICES.md` declared as License-File entries under `.dist-info/licenses/`, `SOURCE.txt` under the same dist-info directory, and a complete URL-safe SHA-256 `RECORD` with byte lengths and a blank self-entry. Read the Cargo-resolved license from tagged Cargo metadata. Require the registry-enabled selection to carry the resolved license, and check it with `packaging==25.0`'s `canonicalize_license_expression` before wheel creation. Apply the license requirement only to uv and bind it to the stored selection at bundle readback. For each uv payload record also require `audit_sha256`, with one corresponding audit JSON file named for that target under `registries/audits/`. Use the native linkage inspection report for macOS and the auditwheel JSON result for Linux. Use `py3-none-macosx_15_0_arm64`, `py3-none-macosx_15_0_x86_64`, `py3-none-manylinux_2_35_aarch64`, and `py3-none-manylinux_2_35_x86_64`. Reuse the target build job's Mach-O deployment-target inspection. On each native Linux build, audit an intermediate `linux_{arch}` wheel with `auditwheel==6.8.2 show --json`, running on that target in the pinned Ubuntu 22.04 build environment. Require a successful non-pure result with an overall manylinux policy at or below 2.35 for the same architecture. Only then write the final wheel with the intended tag, using the same executable bytes. Never repair or relink as part of wheel generation. Evidence comes from the `NOTICE_FILES` contract, existing build inspection, [wheel format](https://packaging.python.org/en/latest/specifications/binary-distribution-format/), and [auditwheel's pinned JSON interface](https://github.com/pypa/auditwheel/blob/6.8.2/src/auditwheel/main_show.py).

10. **Treat compatibility and quota failures as pending publication.** Keep `claudine-cli.uv` disabled and document that the current Linux build intentionally permits `libasound.so.2` in `.github/distribution/build-images.json`, which the manylinux audit rejects. S14a found ALSA and PCRE2 on a different build and obtained a compliant label only by patching the executable, which the wheel-source ruling precludes. Cover a forbidden-library audit failure in tests, retain the actual audit report wherever a uv wheel is attempted, and refuse uv publication for an enabled package whose audit fails. Do not repeat S14a, rebuild with maturin, change native audio, or run a wider timing or wheel-size spike. Measure every final wheel in the real packaging step. In the publisher, enforce the default personal-project limits of 100 MiB per file and 10 GiB for the project, counting existing PyPI file sizes plus only missing wheels. Allow an exact normalized project override in a reviewed `PYPI_STORAGE_LIMITS` code map in `registry_publish.py`, initially empty. An over-limit release is pending with measured sizes and no PyPI write. Preserve its original bundle for retry after a granted quota increase is reflected in the map. Treat a registry quota rejection as pending with its response, and preserve any files already uploaded by the registry. [PyPI storage limits](https://docs.pypi.org/project-management/storage-limits/)

11. **Authorize immediately before a write.** Add a reusable fresh-authorization check to `distribution.py` for the two publishers. Factor the Release, tag, and proof comparison out of `publish_release_assets`; use that same guard and `_recheck_policy` before registry writes. Fetch canonical main's current revision and reload its policy against its Cargo workspace at write time, rather than depending on the preflight file or the initial job checkout. Repeat for any new write after a retry. Treat one PyPI action call as the write invocation for its reconciled set. Use the same current-policy reader in `publish_release_assets` immediately before each missing-asset upload and in `tap.py::publish` immediately before `client.create_commit`. Keep the existing proof and byte or tap reconciliation. Tests inject the fresh-policy reader and verify a mid-run revocation prevents the next external write. Verify original bundle identity and the rollout proof before preparing the writes, and verify the GitHub upload and existing installer matrix succeeded. Names and versions travel through env variables or argv, never shell-interpolated workflow expressions. Expose only `npm-publish` and `pypi-publish` to the `npm` and `pypi` environments, respectively. Configure these environments without required reviewers and keep tokens and OIDC permissions out of verify, smoke and install jobs. Use publisher-specific, destination-keyed concurrency with `cancel-in-progress: false`. Preserve the existing Release upload and tap gates. The jobs run on GitHub-hosted Linux, from the existing workflow, with read-only repository access and only job-local `id-token: write`. Reuse the evidence client's read-only proof setup in those two jobs. The independent npm and PyPI jobs and their read-only verification jobs can report results separately.

12. **Publish npm once with a monotonic tag.** Use Node 24.14.0 with npm exactly 11.21.0 on the publisher and `npm publish <verified.tgz> --ignore-scripts --access public --tag <tag> --registry https://registry.npmjs.org/`. Recheck the packument immediately before publishing while holding the destination's concurrency group. Assign `latest` only when the candidate is strictly greater than all existing stable versions and any current `latest` value, using parsed SemVer order. Require an existing `latest` to name a parseable version present in the packument. For an older missing version use `release-MAJOR.MINOR.PATCH`. An identical published version is reused without any tag write. The sole automated writer is this workflow, and registry operators restrict publishing access to its trusted publisher after bootstrapping. npm trusted publishing binds owner `yankeeinlondon`, repository `rusty-biscuit`, workflow filename `distribute-binaries.yml`, environment `npm`, and direct publish permission. For a project absent from the public registry, use `NPM_FIRST_PUBLISH_TOKEN` in the single first-publish step, authorized for the intended scope, and require a fresh 404 there. Use no token for existing projects and never fall back to token after OIDC failure. The token step strips OIDC request variables from npm's subprocess environment. Missing trust or first-publish credentials report pending setup. npm's current first-trust instructions start in an existing project's settings. Public lookups for both chosen names returned 404. [npm trusted publishing](https://docs.npmjs.com/trusted-publishers/) [Pinned npm publish command](https://github.com/npm/cli/blob/v11.21.0/lib/commands/publish.js)

13. **Publish wheels with PyPI trusted publishing.** Bind pending publishers to owner `yankeeinlondon`, repo `rusty-biscuit`, workflow `distribute-binaries.yml` and environment `pypi`. Call `pypa/gh-action-pypi-publish@7245906fb61fa33a13554f9d5fb856fe61758086` (v1.14.3) with a fresh directory containing only the missing, verified wheels, default public endpoint, attestations enabled, and skip-existing disabled. Set `continue-on-error: true` on the action alone and run postflight reconciliation for every attempted upload. Its verdict determines job success from byte equality and reports any race or partial upload. No API token path. The official action supports this top-level workflow shape and signs publish attestations by default. [PyPI pending publishers](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/) [Pinned publishing action](https://github.com/pypa/gh-action-pypi-publish/releases/tag/v1.14.3)

14. **Keep the dry-run boundary explicit.** Add string inputs `npm` and `uv` to `verify` and corresponding switches to `verify-select`; empty means off, with each nonempty value interpreted as a destination name. The build, packaging, bundle checks, and isolated local package installs share the production paths. Dry runs use fixture responses and temporary directories, have no registry credentials or publisher dependency path, and never mint rollout evidence. Before the workflow revision is published, exercise the real staged build entry points and installs for both packages on the local arm64 Mac and the configured native Linux and WSL2 rigs. For local native package tests, use the newly built archive or wheel for the running target and the four-target fixture for the rest of the contract. The npm package test replaces the host target's fixture SHA-256 with the newly built archive's digest before hardening. The uv install test serves only the native wheel from the fixture index. Complete bundle and job contracts use the four-target fixture independently. The local shell configuration has no second Mac rig, so the full native matrix runs via the hosted `verify` dispatch from the merged workflow before registry enablement. A missing or unavailable host is named as pending infrastructure; its fixture results never count as native evidence. Run staged dist verification for both packages with `npm=@yankeeinlondon/{package}` and `uv={package}`. Current supported commands and targets come from `ROSTER`, `TARGETS`, and `.github/distribution/build-images.json`.

### Input Robustness Matrix

Every invalid shape produces a located error through the public result and starts no build, install, or publish operation that uses that input. Test shapes once per changed validator through `parse_policy` and preflight, `Selection.from_json`, `check_bundle`, `parse_rollout`, or the public publisher and receipt validation functions. For fields sharing a validator, use a positive control and one malformed wiring case per additional field. Begin each mutation with a control fixture from the actual policy, pinned tools, or a captured and sanitized registry response.

- **Policy YAML.** Absent channel and explicit `false` mean disabled. `true` expands and validates the crate name. Null, non-string and non-boolean types, empty string, malformed scope/name, reserved npm names, and normalized duplicate destinations produce field-located errors. Test explicit YAML null and empty-value YAML null, duplicate key, a second document, and trailing invalid content once through the shared loader. Preserve existing `$schema` and `types` handling.
- **Selection, bundle, ledger, and receipts.** Shared JSON loader tests cover duplicate keys, trailing garbage, and nonfinite constants once. Walk absent, null, wrong whole type, mixed or all-invalid elements for each collection validator, and empty for each changed shared validator. A selection's empty channel map is valid. A schema-1 bundle has no registry records; a schema-2 bundle requires nonempty records for exactly the stored channels and payloads. An absent ledger `registries` field is valid for legacy entries; explicit null or empty is invalid. A complete publication or rollout receipt cannot have an empty file or target map. Dry-run and revoked-channel behavior use selection fixtures, never a null sentinel.
- **Registry and audit responses.** An authoritative registry 404 means missing. A valid PyPI project can have an empty release map and a valid audit can have an empty external-library map. A 200 exact-version payload must identify the expected name and version and list the real files, with well-typed filenames, artifact kind, size where supplied, yanked status for PyPI, and canonical artifact URLs. For npm accept ordinary packuments that omit `latest` while treating any present `latest` value as a required nonempty SemVer pointing to an existing version. Explicit null is invalid for these fields. Validate the audit result's schema version, `pure` value, and `overall_tag` through the wheel packaging result, covering malformed and wrong-architecture results. Treat absent, empty or malformed load-bearing data as an error except for the stated cases. Cross-check the name, size, and digest of every registry artifact against the checked bundle.
- **Package containers.** Validate npm tar roots, duplicate names, regular files and paths before interpreting `package.json` or shrinkwrap; test a real generated tarball, a traversal or linked member, and missing or malformed metadata. Inspect wheel ZIP entries and `RECORD` against the actual release byte fixture. Reuse the existing archive reader's shape coverage when exposing its validated notice bytes.
- **CLI wiring and review.** Extend the existing CLI loader smoke cases near the end of `scripts/ci/test_distribution.py`: a control and one or two located malformed cases per loader through the applicable entry point, with no launch. Exercise remaining shapes in-process. Search modified parsers for defaulted load-bearing fields, missing/null conflation, filtering of bad elements, and parse errors discarded by defaulting or exception suppression. Review findings list every other shape in the affected validator row and loader column.

### Wave 1 — Independent foundations

Run these three tasks concurrently. Each subagent owns only its named files and tests and works non-interactively.

- [x] **Channel policy**
  - Edit only the policy, selection, and verify CLI sections of `scripts/ci/distribution.py` and their tests in `scripts/ci/test_distribution.py`. Implement rules 1–3 and 14. Add `license` to the loaded Cargo package metadata and `Selection` for uv. Carry an omitted license for legacy selections and require a nonempty value for uv; the wheel builder checks the SPDX expression.
  - Cover scoped and unscoped name resolution, equivalent PyPI spellings across policies, collisions, unapproved tags, current revocation, changes in ownership or destination, unsupported channels, prerelease flags, build metadata, and version/manifest mismatches.

- [x] **npm artifact**
  - Own `scripts/distribution/npm_package.py`, the version-specific template patches, `test_npm_package.py`, and its fixtures. Implement rule 7. Take a validated selection and verified archive checksum map from the caller. Return the path to the repacked tarball.
  - Record the pinned dist plan and real wrapper for a scoped `bh` fixture. Assert exact generated entrypoints, manifest/shrinkwrap identity, archive download via Node's HTTPS client, and deterministic outputs. Test supported target routing, glibc 2.34 and 2.35, Darwin 23 and 24, Windows, musl, checksum mismatch before extraction, cleanup and retry, exact argv forwarding, numeric status, and signal status. Test target and network seams without enabling endpoint overrides in production.

- [x] **Wheel artifact**
  - Own `scripts/distribution/pypi_wheel.py`, the narrow reusable archive-member access in `inspect_archive.py`, `test_pypi_wheel.py`, and its fixtures. Implement rules 9–10 for wheel preparation. Return each per-target wheel and audit record to the build caller.
  - Use a real tagged-layout archive control and a pinned auditwheel JSON fixture. Assert repeatable bytes, filename and tags, complete `RECORD`, intact license, notices and source, exact executable bytes and mode, and rejection for a too-high floor or forbidden native dependency.

### Checkpoint 1 — Join the build paths

- [x] **Build integration**
  - Own the remaining `distribution.py` plan and bundle sections, the workflow through `package`/`reuse-bundle`, and the matching fixture tests. Implement rules 6 and 14 and wire both builders. Set npm/uv outputs and preserve the existing build matrix. Feed the real raw dist npm artifact from the global build to the hardener after archive checksum checks. Pass the selection and verified archive to wheel generation through `scripts/distribution/build.sh` immediately after archive inspection. Invoke it inside the existing build container on Linux and on the native runner on macOS. Extend `stage_tools` to copy the wheel helper and the selected wheel inputs into the container mount. Keep the helper compatible with Ubuntu 22.04's Python 3.10 and independent of `distribution.py`'s TOML loader. Install pins in a temporary wheel-tool venv using `python3-venv` in the Linux container, with `auditwheel==6.8.2` only on Linux and `packaging==25.0` on both OSes. Collect the four wheel and audit pairs in `package`; require the identical archive and wheel provenance to survive bundle validation.
  - Keep stable digests and file sizes in schema 2. Validate filename, payload content metadata and digest at assembly and readback. Verify original and reused schema-1 bundles, registry-only revocation against schema 2, changed destination rejection, wrong commit and version, missing wheel and tampered tarball. Update the bundle-related workflow contracts in `tools/test-toolkit/tests/ci_workflow_contracts.rs` and register both new Python suites in `scripts/distribution/run_suites.py`.
  - Run `just distribution-test` and exercise `verify-select` for both commands with both channel inputs, following rule 14. Retain each plan, archive checksum verification, wheel audit, package manifest, and checked bundle. Keep each raw audit report with the target artifacts and in the bundle as specified in rule 9. The workflow contract must reach the build artifact with every live writer skipped.

## Phase 2 — Publish and verify npm

- [x] **Registry foundation**
  - Add `scripts/distribution/registry_publish.py` with `plan_npm_publish` and shared byte reconciliation. Use injectable in-process registry reads, an argv-based writer, and an independent clock for bounded visibility retries. Use five reads with waits of 1, 2, 4, and 8 seconds for eventual consistency after a write. Implement the receipt, comparison and authorization rules using `test_registry_publish.py`, registered by `run_suites.py`.
  - Add the registry-aware rollout gates to `distribution.py` as specified in rules 4–5. Wire the fresh-policy checks for existing Release and tap writes, including `homebrew-tap`, `publish-tap.sh`, and `tap.py::main`. Use no additional write permission in those jobs. Extend `check_policy_rollout`'s existing test caller, and verify `gate_rollout` with `FixtureForge` reports the missing chain or missing channel result, refuses an unsuccessful supporting run, and accepts legacy base evidence. Accept an empty legacy ledger without changing its entries or blessing any live release.

- [x] **npm publisher**
  - Add `npm-publish` to `distribute-binaries.yml` after successful `upload` and `install`; guard on its active channel, production mode and `publishable`. Wire original-bundle validation, fresh authorization, and the OIDC and first-publish paths from rule 12. Upload `distribution-npm-publication` even on a failed attempt, and gate verification on a complete publication receipt.
  - Exercise the fake-registry cases for a fresh publish, an equal-byte retry without writes, byte conflict, 404 vs auth and network errors, stale registry metadata, revocation between prepare and upload, concurrent identical/conflicting publish, and retrying an older missing version under newer `latest`. Assert only the first public publish can consume the scoped token, and verify publisher commands cannot run package scripts.

- [x] **npm install proof**
  - Add `npm-install` using the existing native target matrix and a credential-free helper in `scripts/distribution/verify_registry_install.py`. Use a fresh temporary HOME, npm cache and global prefix. In production run `npm install --global --prefix DIR --registry https://registry.npmjs.org/ NAME@VERSION`. Check that the installed wrapper points to that version and exposes only the intended command. Compare the installed executable's SHA-256 to the archive member, run `--version`, and compare the exit status of a direct and a wrapped invocation with `--no-such-distribution-option`. Record per-target named artifacts with route, package, version, tag, commit, run ID, target and result.
  - Add the dry-run local-tarball path on the same matrix and install the real package with npm. Expose both production and dry-run invocations through `verify_registry_install.py npm --bundle DIR --selection PATH --target TARGET --mode MODE --out PATH`, with the modes `public` and `fixture`. Route the canonical archive request to the exact bundle bytes using a test-only Node preload in the dry-run harness. Test wrong digest and a clear unsupported-platform refusal without invoking a compiler, pulling a wrong archive, or relying on an emulated pass. Keep WSL2 on the corresponding Linux artifact and record a WSL2 install separately from the native four-target ledger.
  - Run `just distribution-check` and retain npm fixture results and native install receipts from the dry run. Production evidence will be generated by the same install job after the live npm rollout.

## Phase 3 — Publish and verify PyPI

### Wave 2 — Independent PyPI routes

Run these two tasks concurrently after Phase 2. Each subagent edits the named helper and tests only, leaving shared workflow and suite registration to the checkpoint.

- [x] **PyPI publisher**
  - Add `plan_pypi_publish` to `registry_publish.py`. Read project and version metadata, compare all existing exact-version wheels, account for project quota, stage and verify only missing wheels, and reconcile again after publishing. Exercise all-missing, partially present, all-identical, wrong-byte, unexpected wheel or sdist, quota pending, raced upload, and failed-after-one-wheel responses. Keep the verified bundle usable after a later quota increase.
  - Verify the planner rejects revocation, scope or stable-version mismatch, and schema-2 artifact substitution before exposing any files to the action.

- [x] **PyPI install proof**
  - Add the `uv` subcommand with the same verifier arguments, using a fresh temporary HOME, `UV_CACHE_DIR`, `UV_TOOL_DIR`, and `UV_TOOL_BIN_DIR`. Use uv 0.9.5 and an explicitly provisioned Python interpreter, with managed Python downloads disabled during the check. In production run `uv --no-config tool install --only-binary :all: --index-url https://pypi.org/simple NAME==VERSION`; in verify mode use a local simple index containing the exact bundle wheels. Execute the installed single command from the temporary bin directory, verify its version, and compare the installed executable's SHA-256 to the archive member. Check that an incompatible tag gives a clear no-compatible-wheel refusal without a source fallback or registry write.
  - Retain the same per-target receipt format as npm. Exercise native installs on the implementation hosts from rule 14. In the hosted verify matrix, verify both macOS CPU tags and both Linux GNU tags, and record WSL2 separately against the same Linux wheel.

### Checkpoint 3 — Validate the complete release path

- [x] **PyPI workflow**
  - Add `pypi-publish`, `pypi-install`, and the credential-free verify install routes in the same workflow. Follow rules 8, 10, 11, and 13. The publish action runs only for a nonempty missing-wheel set after fresh authorization. Always reconcile after an attempted upload and upload `distribution-pypi-publication`. The read-only install job requires a complete receipt and successful publisher verdict. Reuse the existing target matrix and place all tool setup before the final policy and identity check.
  - Extend `rollout-candidate` and `_command_rollout_candidate` to collect registry receipts by identity and exact target coverage. Assert failure and cancellation do not mint `pass`, a partial registry write preserves evidence, one registry's failure leaves other successful results visible, dry runs never reach any publisher, and no untrusted contents can reach a privileged job as commands. Keep aggregate workflow success required for candidate verification.

- [x] **Update release guides**
  - Update `docs/distribution.md`, `docs/releases.md`, and `.claude/skills/rust-devops/SKILL.md` with the registry names, platform floors, OIDC setup and first npm publish, project limits, pending statuses, receipts, and immutable-bundle recovery. Include a Mermaid diagram from preflight to both install matrices and their candidate ledger entry. Replace stale statements that only two channels are implemented. Distinguish examples from live installations using ledger-backed status.
  - Document the production sequence outside the implementation phases. Run hosted `verify` on the merged workflow for both packages and retain all four native install receipts for both channels. During each live rollout, run the verifier's `public` mode on the configured WSL2 rig for the matching Linux artifact and record it alongside hosted results. Use the existing reviewed release path to ship a new stable `bh` version with brew and binstall and record its successful base-chain candidate. Then ship a new stable version with `npm: "@yankeeinlondon/biscuit-hash-cli"`, verify its four exact-version npm installs, and record its candidate. Repeat for `bf` with `npm: "@yankeeinlondon/biscuit-file-cli"`. Next ship a new stable `bh` version with `uv: true`, verify its four exact-version PyPI installs and record its candidate. Repeat for `bf` with `uv: true`. Configure the scoped first-publish token before each new npm project, switch that project to the trusted publisher after the first upload, and create each PyPI pending publisher before its release. Use the actual release-plz versions, never retag the empty v0.1.0 Releases. Each rollout addition uses the existing reviewed ledger update and a successful run. Keep other package entries out of the initial rollout.

- [x] **Final acceptance**
  - Extend the existing `distribution_*` workflow contracts for job dependencies, allowed credentials, exact-tool pins, verified bundle reuse, and declared CLI entry points. Run `just distribution-check` and `git diff --check`. Verify a complete `bh` and `bf` credential-free flow for both routes, including native install receipts from the implementation hosts, four-target receipt fixtures, scripted mid-run revocation, and partial retries. Compare old fixtures against the original GitHub assets and rollout shapes. Retain test counts, run IDs, bundle and registry digests, installed-command transcripts, and refused-case output in the implementation log.
  - Report dry-run and live evidence separately at final review. The live acceptance criteria are successful public exact-version installs on all four native targets per registry for `bh` followed by `bf`, an unsupported-host rejection, and signed or checksum-backed publication receipts. The current repository state leaves that production rollout pending.