---
spec: /Volumes/coding/rusty-biscuit/features/2026-11-06-publish-more-channels/spec.md
plan: /Volumes/coding/rusty-biscuit/features/2026-11-06-publish-more-channels/plan.md
implemented_by: claude/opus
started_phase: 1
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
decisions_for_review:
- 'dist 0.34.0 lists its raw npm wrapper in sha256.sum without a .sha256 sidecar, so the published checksum file would name a file that is not a Release asset. I added `distribution.py detach-npm-sum`, which checks the raw tarball''s digest against its line and then drops that line before `installers.py check-sums`. Alternatives were teaching check-sums to ignore the npm line, or publishing the raw tarball as a Release asset. Redo: if you prefer either, remove the detach step and its contract ordering check and adjust check-sums or the asset list.'
- 'The hardened npm package keeps dist''s generated `fmt`/`fmt:check` scripts and every entrypoint unchanged; hardening only patches binary.js and binary-install.js. The alternative was to strip non-install scripts from package.json. Redo: drop them in `npm_package.harden` and update the manifest-identity tests.'
- 'The npm hardener refuses any `supportedPlatforms` entry beyond the four exact Rust targets, including dist''s compatibility aliases, so the wrapper never routes a host to a target we did not intend. The alternative was to keep aliases that point to one of the four archives. Redo: relax the exact-set check in `npm_package.py` and its tests.'
- 'The wheel builder requires the Cargo license to already be in canonical SPDX form (`canonicalize_license_expression(x) == x`) instead of rewriting it. The alternative was to write the canonical form into METADATA. Redo: canonicalize in `pypi_wheel.py`, and the bundle check would then compare canonical forms.'
- 'Any non-empty auditwheel `external_libs` refuses the wheel, even when the overall tag is at or below manylinux_2_35, because rule 9 forbids repair and a wheel that needs an unbundled library is not self-contained. The alternative was to accept libraries the manylinux policy allows. Redo: loosen that check in `pypi_wheel.py`; claudine''s ALSA case would still be refused by the policy tag.'
- 'The existing portable-name rule (`_CHANNEL_NAME`) still applies to brew, binstall, and pending ledger identifiers. npm and uv use their own registry grammars, and `true` is validated for every channel after it expands to the crate name. The alternative was validating `true` only for npm and uv. Redo: narrow `resolve_channel_name`''s call site in `_channel`.'
- '`verify-select --npm/--uv` and the workflow inputs take literal destination names (empty means off) rather than `true`, so a verify run always says which name it builds. Redo: accept `true` and expand it in `select_verification`.'
- 'Revocation during bundle reuse: a stored npm/uv destination may be absent from the fresh selection only when fresh `revoked_channels` names it; every other identity field, including every other channel, must match exactly. Alternative: treat any missing registry channel as revoked. Redo: `_check_identity` and the revoked-registry test.'
- '`build.sh build|container` take the selection as an optional sixth argument instead of a new subcommand or an environment variable, so callers without registry channels are unchanged. Redo: the build-job step, `stage_tools`, and the contract that checks the selection is passed.'
- 'The wheel tools install from hash-pinned, binary-only requirement files (`scripts/distribution/requirements-wheel.txt`, and `-linux.txt` with auditwheel and pyelftools) into a temporary venv per build. The alternative was adding auditwheel to the shared distribution requirements and the pinned build image. Redo: move the pins into the image and drop the venv step.'
- 'Stable-version errors name where the version came from. In preflight they name the tag (version) and the Release (prerelease flag). In `verify-select` they name the manifest''s `package.version`. In `Selection.from_json` they name the selection''s `version` and `prerelease` fields. The alternative was a single fixed location. Redo: only the `version_where`/`release_where` arguments and their tests.'
- 'The registry rollout gate (bh base chain; bh before bf before the rest, per channel) is enforced by the publisher at write time, not at preflight, so a missing npm or PyPI pass never blocks the GitHub assets, Homebrew, binstall, or the other registry. The alternative was failing preflight early, which would block the whole release on one channel. Redo: pass the selection''s registry channels to `gate_rollout` in `_command_preflight`.'
- 'The rollout candidate already collects registry receipts (both npm job results, one complete publication receipt from this run matching the bundle''s exact npm file by size and SHA-256, and a public, native, pass install receipt per target), although the plan lists that under the Phase 3 PyPI workflow. Without it an npm release would mint a ledger entry silent about npm. Redo: nothing for Phase 3 beyond wiring uv; to defer, drop the npm arguments from the candidate step.'
- '`upload` rechecks approval and channel names from freshly fetched main before each missing asset, but the Release, tag commit, and publication proof once before the first asset; npm rechecks all of them before its write; the tap rechecks approval and the brew name right before its commit. The alternative was the full check before every single write, at one extra evidence-client and GitHub round trip per asset. Redo: call `check_release_identity` inside the upload loop.'
- '`read_main_policy` fetches canonical main into the job''s existing `current` checkout, checks it out detached, and runs `cargo metadata` on each authorization. The alternative was a separate temporary worktree per call (cleaner, slower) or reading only `docs/deployment.yaml` via `git show` without Cargo (cheaper, but loses the workspace validation the plan asks for). Redo: `read_main_policy` only.'
- 'npm-publish is split into a read-only `npm-plan` step and two route-specific write steps, so the first-publish token is bound to exactly one step that runs only when the plan saw a 404 (and the publisher re-requires a fresh 404). The alternative was one step holding the token and letting Python choose. Redo: merge the steps and the contract that counts the token''s binding.'
- 'Node 24.14.0 and npm 11.21.0 come from the setup-dist composite action (new `npm` input), downloaded from nodejs.org and the npm registry and checked against pinned SHA-256s, instead of `actions/setup-node` plus `npm install -g npm@11.21.0`. This matches how every other distribution tool is pinned. Redo: replace the action step and the pinned-tools contract counts.'
- 'The publisher strips every `npm_config_*` variable (not only auth/token ones) and replaces both npm config files, and after any failed write it polls the registry the full five reads (about 15 s) before reporting pending or failed. Pending requires npm output matching auth markers (E401, E403, ENEEDAUTH, E404, OIDC); anything else unmatched is failed. Alternatives: strip only auth keys; skip polling after an auth refusal. Redo: `npm_env` and the outcome classification in `registry_publish.py`.'
- 'The candidate is strict about receipts: a second publication receipt for a channel, or a counted (public, native) install receipt with the wrong identity, run id, or a fail result is an error rather than being ignored; wsl2 and fixture receipts are ignored. `npm-install` itself only checks the receipt''s status with jq before installing; the candidate re-validates strictly. Redo: `rollout_candidate`''s receipt selection.'
- 'The install verifier treats a `--target` that is not this host''s target as invalid input (exit 2, no receipt) instead of a fail receipt, and writes no receipt for any exit-2 input error. Redo: `verify_registry_install.py` input loading.'
- 'Offline npm install tests use a checked-in, unmodified `detect-libc-2.1.2.tgz` (MIT, 7776 bytes, sha512 equal to dist''s shrinkwrap integrity) seeded into a temporary npm cache; a nested `.gitignore` un-ignores it against the root `*.tgz` rule. The alternative was letting those tests reach the public registry. Redo: drop the fixture and mark the real-npm tests as network-dependent.'
- |-
  The PyPI install check runs `uv tool install --no-build` where the plan says `--only-binary
  :all:`. uv 0.9.5's `tool install` has no `--only-binary` option (it fails with "unexpected
  argument"), and `--no-build` is uv's switch for wheels only, never building from source. The
  alternative is a different uv version or `uv pip install` into a venv, which is not how a user
  installs a tool. Redo: `uv_install_argv` in `verify_registry_install.py`, its tests, and the
  documented command.
- |-
  uv 0.9.5 is pinned as hash-checked PyPI wheels in `scripts/distribution/requirements-uv.txt` and
  installed beside the distribution interpreter by `pinned-python.sh` (the test suites, so CI's
  companion cell runs real uv) and by setup-dist's `uv` input. The verifier always runs
  `Path(sys.executable).parent / "uv"`. The alternative was downloading uv's GitHub release
  archive with per-platform SHA-256s in setup-dist, as Node is pinned, plus a separate path for
  the suites. Redo: setup-dist's uv step, `pinned-python.sh`, the verifier's uv lookup, and the
  pinned-tools contract.
- |-
  When the PyPI upload action fails and PyPI holds none of the staged wheels, the receipt is
  `pending` (exit 3), because PyPI's reason (no matching trusted publisher, or a storage-limit
  rejection) appears only in the action's log and both are setup to finish before recovering with
  the same bundle. Some staged wheels present is `partial` (exit 1); an action that reports
  success but whose wheels never appear is `failed`. The alternative was `failed` for every
  unexplained refusal, which is more conservative but contradicts the rules that a quota rejection
  and missing trust are pending. Redo: the refused branch in `reconcile_pypi` and three reconcile
  tests.
- |-
  `pypi-plan` exits 2 and writes no plan or receipt for invalid input (bad selection, non-uv or
  unpublishable selection, missing GITHUB_RUN_ID, a bundle that fails its check, a non-empty
  stage), as `npm` does; once the bundle is verified it always writes both. The pre-write receipt
  for a planned upload says `failed` (or `partial` with reused wheels) with a reason saying it
  precedes the upload, and `pypi-reconcile` replaces it. Refused registry states (bad metadata,
  unexpected or yanked files) exit 1, a revoked authorization exits 2. Alternatives: a receipt for
  every input error, or a distinct pre-write status. Redo: `_pypi_main`/`prepare_pypi` exit
  mapping and their tests.
- |-
  `pypi-plan` authorizes a second time only when it staged something, since a `complete` plan has
  no write after it. The alternative was always authorizing twice. Redo: `prepare_pypi`.
- |-
  The PyPI storage-limit check applies the per-file limit only to missing wheels, counts yanked
  files in the project total, and keys `PYPI_STORAGE_LIMITS` on the exact canonical project name;
  a pending plan beside reused wheels gets receipt status `partial` and still exits 3. Redo:
  `plan_pypi_publish`'s limit block and its tests.
- |-
  The uv verifier treats a missing uv beside the interpreter as invalid input (exit 2, no receipt)
  but a uv of another version as a failure with a receipt whose transcript shows which uv ran; it
  adds `--offline` in fixture mode only; and it strips every inherited `UV_*`, `PIP_*`, `PYPI*`,
  `TWINE*` variable and any name containing TOKEN, PASSWORD, CREDENTIAL, or SECRET. Alternatives:
  exit 2 for both uv problems; `UV_OFFLINE=1` to keep the two argvs identical apart from the
  index; a narrower credential filter. Redo: `verify_registry_install.py` uv inputs and env, and
  their tests.
- |-
  The PyPI job and artifact names are `pypi-publish`, `pypi-install`, `pypi-fixture-install`,
  `distribution-pypi-publication`, and `distribution-pypi-install-<target>` (the plan's names),
  and the candidate's error messages now name those jobs while its CLI flags stay `--uv-publish`/`--uv-install` (channel names). The previous phase's handoff suggested `distribution-uv-*` artifacts. Redo: the workflow names, the candidate download pattern, the job labels in
  `rollout_candidate`, and the contracts.
completed_phase: 3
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
phase_result:
  phase: 3
  status: complete
  checks:
  - command: just distribution-check
    outcome: passed
    evidence: 736 Python tests OK in 36.4 s; 14/14 distribution_* workflow contracts passed
  - command: git diff --check
    outcome: passed
    evidence: exit 0, no whitespace errors
  - command: just _lint repo-deps && just _lint test-toolkit
    outcome: passed
    evidence: both exit 0 (/tmp/pmc-p3/final/lint-*.log)
  - command: just test repo-deps test-toolkit
    outcome: passed
    evidence: 1775/1775 passed, 5 tier-filtered skips, 37.4 s; L1 run recorded none at or above 5.0s
  - command: just check-tier-coverage scripts tools/test-toolkit
    outcome: passed
    evidence: 0 stranded tests
  - command: cargo nextest run --locked -p darkmatter --test l1 -E 'test(/shipped_markdown_inline_schemas_parse_passively|shipped_markdown_named_type_references_resolve/)'
    outcome: passed
    evidence: 2/2 passed (narrowed test-input cell for the .claude/skills edits)
  - command: credential-free bh/bf flow (/tmp/pmc-p3/final/accept.py) and native npm/uv fixture installs
    outcome: passed
    evidence: both bundles check-bundle valid; scripted revocation exit 2 with no write on npm and PyPI; partial PyPI upload retried to complete; 12/12 native receipts pass (macOS arm64, build-linux x86_64, build-wsl wsl2)
implemented: true
---

# Implementation Log for 2026-11-06-publish-more-channels (3 phases)

## Phase 1

- Started 2026-11-23. The working tree already carries a large amount of
  unrelated uncommitted work (evidence-client, CI workflows, os-failure
  reports). `tools/test-toolkit/tests/ci_workflow_contracts.rs` was already
  modified before this phase began; only the distribution contract sections
  are touched here.

### Channel policy (rules 1–3, 14) — done

- `scripts/ci/distribution.py`: `SUPPORTED_CHANNELS` gains `npm`, `uv`;
  `REGISTRY_CHANNELS = ("npm", "uv")`; one boundary `resolve_channel_name`
  (npm grammar with optional `@scope/`, 214-char limit, reserved and built-in
  names; PyPI grammar stored canonically) used by `_channel`,
  `select_verification`, and `Selection.from_json`; `install` accepts only a
  boolean; duplicates keyed by `(channel, canonical name)`;
  `require_registry_stable` (public, for the Phase 2/3 publishers) applied in
  `select_release` after the tagged/current intersection, in
  `select_verification`, and in `Selection.from_json`; `Package.license` from
  cargo metadata and a `license` field on every new selection record (absent
  allowed for legacy selections without uv); `verify-select --npm/--uv`.
- `NPM_BUILTIN_NAMES`: 42 of the 72 entries of
  `validate-npm-package-name` 7.0.2's `builtin-modules.json` as vendored by
  npm v11.21.0 (the 30 others start with `_`, contain `/`, or start with
  `node:` and cannot pass the grammar).
- Tests: `RegistryChannelTests` (16 tests) and
  `LoaderWiringTests.test_verify_select_registry_names`;
  `test_distribution` 253 tests OK (236 before). YAML duplicate key /
  second document / trailing content were already covered by
  `YamlLoaderTests`.

### npm artifact (rule 7) — done

- `scripts/distribution/npm_package.py` (stdlib, standalone):
  `harden(raw, selection, archive_sha256, output_dir) -> Path` and
  `npm_package.py harden --raw … --selection … --checksums SHA256SUM
  --output-dir DIR` (exit 1 on refusal, like `installers.py`). Container
  validated before any JSON is read; `package.json`/shrinkwrap identity,
  canonical repository and one tagged download base; exactly the four
  `supportedPlatforms`; each archive digest embedded as
  `supportedPlatforms[target].sha256`; deterministic repack (ustar, sorted,
  fixed mtime 499162500, gzip mtime 0).
- Patches: `scripts/distribution/npm/dist-0.34.0/{binary.js,binary-install.js}.patch`
  in an anchor/replacement block format; each anchor must match exactly once.
  The installed wrapper refuses unsupported CPU/OS/libc, unknown glibc,
  glibc < 2.35, and Darwin < 24 before any download; verifies the archive
  SHA-256 before `tar`; extracts into a temporary sibling and renames into
  place; cleans up on failure; exits `128 + signal` on signal termination.
- Real dist 0.34.0 output for a scoped `bh` package (generated here with the
  pinned dist, SHA-256 checked) is the fixture
  (`scripts/distribution/fixtures/npm/`).
- `test_npm_package`: 30 tests, ~3.6 s total; slowest
  `test_refuses_unsupported_hosts_before_download` 0.86 s (7 Node runs).

### Wheel artifact (rules 9–10) — done

- `scripts/distribution/pypi_wheel.py` (stdlib + `packaging==25.0`, Python
  3.10-compatible, independent of `distribution.py`): `build_wheel(archive,
  selection, target, out_dir, *, inspection_report | auditwheel)` and
  `pypi_wheel.py build --archive --selection --target --out-dir
  [--inspection-report | --auditwheel]`; writes the wheel,
  `audits/{target}.json` (kept on refusal too), and `wheel-{target}.json`.
  Exit 0 built, 1 refused, 2 invalid input.
- Linux: intermediate `py3-none-linux_{arch}` wheel → `auditwheel show --json`
  → final `manylinux_2_35_{arch}` wheel with the same bytes. Validated
  keys: `version` 1, `wheel`, `pure: false`, `overall_tag` ≤ 2.35 for the
  same arch, `sym_tag`, `pyfpe`/`ucs2`/`unsupported_isa` false,
  `versioned_symbols`, `external_libs` (empty map passes, any entry refuses),
  `policy_upgrades`, and no `error`. macOS: the target build's
  `inspect_archive.py` report, re-checked against the archive, with
  `linkage.minos` ≤ 15.0.
- `inspect_archive.check_archive`/`check_zip_archive` gain an optional
  `members` out-parameter holding the validated member bytes; default
  behavior and report output unchanged (asserted by a test).
- Fixtures captured with the real tools in the pinned Ubuntu 22.04 image
  (arm64): auditwheel 6.8.2 on a `bh`-like ELF (`manylinux_2_34_aarch64`,
  no external libs) and on a `-lasound` ELF (`linux_aarch64`,
  `libasound.so.2` external → refused, audit retained). Docker bind mounts
  from `/Volumes` hung on this host, so the agent used `docker create` +
  `docker cp`.
- `test_pypi_wheel`: 46 tests, ~0.45 s; `test_inspect` 58 tests still pass.
  The agent also installed the built macOS wheel with pip here and the Linux
  wheel in the container; `bh` ran from both.
- `packaging==25.0` added to `scripts/ci/requirements-distribution.txt`.

### Build integration (rules 6, 14) — done

- `distribution.py` plan section: `render_dist_config` adds the `npm`
  installer with `npm-scope`/`npm-package` from the selected name;
  `expected_dist_artifacts(selection)` (Release assets plus the raw
  `{package}-npm-package.tar.gz` for npm) drives `validate_plan`, which
  checks each installer's kind and its four `target_triples`.
  `expected_release_assets`, `bundle_assets`, `upload_order`, and provenance
  still name GitHub files only.
- dist 0.34.0 lists the raw npm wrapper in `sha256.sum` but writes no
  `.sha256` sidecar for it, so `installers.py check-sums` would refuse the
  set. New `distribution.py detach-npm-sum`: requires exactly one line for
  the raw tarball, checks the raw file's digest against it, then drops it;
  the file is unchanged on refusal. The published `sha256.sum` names only
  Release files.
- Bundle: schema 1 unchanged when no registry is selected; schema 2 adds
  `registries/{npm,uv,audits}` and a `registries` record (per channel
  exactly `name` and `files`; per file `size`, `sha256`, and for uv
  `audit_sha256`). `write_bundle(…, registries=)` requires the directory
  exactly when a registry channel is selected. `check_bundle` reads the
  stored `selection.json` first, derives the expected schema, payload names,
  plan, provenance, and payload contents from it, and re-derives every
  payload: the npm tar's container shape, `package.json` identity and the
  four embedded archive digests (equal to the bundled `sha256.sum`); each
  wheel's METADATA name/version/license, single `Tag`, non-purelib, script
  bytes equal to the archive's command, and its RECORD row; each audit is
  strict JSON whose digest is recorded. Identity: a fresh selection must
  equal the stored one except that a stored npm/uv destination that fresh
  lists in `revoked_channels` is dropped; a changed or newly enabled
  destination refuses. `Bundle.registries` exposes the paths for Phase 2.
- `build.sh build|container` take an optional 6th argument
  `<selection.json>`; when it names uv the build creates a temporary venv,
  installs `requirements-wheel[-linux].txt` (hash-pinned, binary-only), and
  runs `pypi_wheel.py build` right after archive inspection: with
  `auditwheel` inside the pinned Ubuntu 22.04 container on Linux, with the
  target's inspection report on macOS. `stage_tools` copies the helper, its
  requirements, and the selection into the mount.
  `build-images.json` adds `python3-venv` to the Linux tool packages.
- Workflow: `verify` inputs `npm`/`uv` (passed through `env:` to
  `verify-select --npm/--uv`), preflight outputs `npm`/`uv`, the build job
  passes the selection to `build.sh`, `package` collects the four wheels and
  audits, runs `detach-npm-sum` → `check-sums` → `npm_package.py harden`,
  and bundles `registries/` before `check-bundle`. No registry token,
  publisher command, or `id-token` is added (contract
  `distribution_registry_payloads_reach_the_bundle_with_no_registry_writer`).
- Tests: `RegistryPlanTests` (5) and `RegistryBundleTests` (6). The bundle
  tests cover the round trip, schema 1 without registries, a revoked
  registry, changed or newly enabled destinations, a schema-1 bundle carrying
  a record, and 26 one-edit refusals: a tampered or padded npm tarball,
  wrong embedded archive digests, a missing or extra wheel, a missing,
  changed, or duplicate-key audit, an extra directory, an unreadable wheel, a
  substituted command, the schema version, absent/null/empty/list
  `registries`, a missing channel, a wrong name, an unknown key, empty files,
  a missing `audit_sha256`, an uppercase digest, a string size, a missing
  file record, and a wrong commit or version. All are built from real
  `npm_package.harden` and `pypi_wheel.wheel_bytes` outputs over the
  captured dist plan `dist-plan-biscuit-hash-cli-npm.json`. Both new suites
  registered in `run_suites.py`.

#### Real staged builds (rule 14)

`verify-select` ran for `biscuit-hash-cli` and `biscuit-file-cli` with
`--npm @yankeeinlondon/{package} --uv {package}`; then `build.sh` with the
pinned dist 0.34.0 for every target, and the package job's exact command
sequence (`/tmp/pmc-scripts/package_sim.sh`, a line-for-line mirror) on the
four outputs:

| Package | Target | Built on | Audit / floor | Result |
| --- | --- | --- | --- | --- |
| both | aarch64-apple-darwin | this Mac, native | `minos` 15.0 | wheel |
| both | x86_64-apple-darwin | this Mac, `DIST_ALLOW_CROSS=1` | `minos` 15.0 | wheel |
| both | aarch64-unknown-linux-gnu | pinned Ubuntu 22.04 image, native arm64 | `manylinux_2_34_aarch64`, no external libs | wheel |
| both | x86_64-unknown-linux-gnu | pinned image under `linux/amd64` emulation | `manylinux_2_34_x86_64`, no external libs | wheel |

Both packages then produced a `check-bundle` `status: valid` schema-2
bundle: 11 Release assets, one npm tgz, four wheels.

Isolated installs of those bundled payloads (the command's SHA-256 equals
the archive member in every row):

| Host | Payload | Result |
| --- | --- | --- |
| this Mac (arm64, Darwin 27) | npm tgz, `npm install --ignore-scripts` + wrapper; archive served by the test seam's HTTPS stub | `bh 0.1.0`, `bf 0.1.0` |
| this Mac | macOS arm64 wheels, pip in a temp venv | `bh`, `bf` |
| pinned Ubuntu 22.04 container (arm64, glibc 2.35) | Linux arm64 wheels | `bh`, `bf` |
| `build-linux` (x86_64, Debian glibc 2.41, Node 22.23) | npm tgz + x86_64 Linux wheel | `bh`, `bf` |
| `build-wsl` (x86_64 WSL2 Ubuntu, glibc 2.43, Node 22.22) | npm tgz + x86_64 Linux wheel | `bh`, `bf` |

Not covered locally (pending infrastructure, as rule 14 anticipates): a
native x86_64 macOS host (no second Mac rig) and a native, non-emulated
x86_64 build in the pinned image (the rigs have no Docker). The hosted
`verify` dispatch from the merged workflow covers both. The npm wrapper's
download used the test seam's HTTPS stub because no Release holds these
archives yet; the real `github.com` download is Phase 2's install proof.
Evidence files: `/tmp/pmc-e2e/evidence/` (temporary; not committed).
## Phase 2

- Started 2026-11-23. Three subagents worked in parallel on disjoint files
  against a fixed interface note (receipt shapes and the authorization
  hook); the orchestrator then wired the workflow, contracts, setup-dist,
  docs, and the real runs.

### Registry foundation (rules 4, 5, 8, 11) — done

- `scripts/ci/distribution.py`:
  - Ledger: optional `registries` entry field (`{channel: {name, publication:
    "complete", targets: {4 × "pass"}}}`); absent is legacy-valid, null/empty
    or any other shape is a located error; `incomplete` still reads only the
    original four channels.
  - Gates: `rollout_supporters(package, ledger, channels)` returns every
    entry a write depends on: for any registry channel a complete
    biscuit-hash-cli base chain (bh included); per channel, bf needs a bh
    entry recording that channel and everything else needs bh and bf.
    `gate_rollout(..., channels=())` checks every distinct supporting run
    through `check_rollout_run`; preflight still passes no channel, so a
    registry blocker never stops GitHub assets or another channel.
    `check_policy_rollout` also checks each approved package's enabled
    registry channels.
  - Receipts: strict `parse_publication_receipt` / `parse_install_receipt`
    (exact keys, status/outcome consistency, digests, run ids) and
    `load_receipts(dir)`.
  - Candidate: `rollout_candidate` takes `npm_publish`/`npm_install`/
    `uv_publish`/`uv_install` results (default `skipped`), receipts, and the
    bundle's registry payloads; a selected registry channel needs both jobs
    `success`, one complete publication receipt from this run covering the
    bundle's exact files (size and SHA-256), and one public/native/pass
    install receipt per target. Entries without a registry are byte-identical
    to before. CLI: `--npm-publish --npm-install --uv-publish --uv-install
    --receipts DIR --bundle DIR`.
  - Fresh authorization: `MainPolicy`, `read_main_policy(root)` (fetches
    canonical `main` into the checkout, checks it out detached, loads policy
    against main's own Cargo workspace and the ledger), `authorize_write`,
    `registry_authorizer`, and `check_release_identity` (the Release/tag/
    proof comparison factored out of `publish_release_assets`).
    `publish_release_assets` now takes a policy reader and rechecks approval
    and channels before each missing-asset upload; `_command_publish` reads
    main through `read_main_policy`.
- `scripts/distribution/tap.py`: `publish(read_policy=…)` rechecks approval
  and `brew` immediately before `create_commit`; `tap.py publish` takes
  `--current-root` (required unless `--dry-run`) and `--current-metadata`
  (test seam). `publish-tap.sh` header updated.
- `scripts/distribution/registry_publish.py` (new): `RegistryReader` (HTTPS
  only, same host and port 443 across ≤5 redirects, 404 = missing, 3 attempts
  for transport/429/5xx then fail closed, full-body digest compare),
  `NpmRegistry`, strict `parse_packument`, `choose_dist_tag`,
  `plan_npm_publish`, `publish_npm`, receipts, and the CLI (`npm-plan`, `npm
  --route trusted|first-publish`). Post-write reconciliation: five reads with
  waits 1, 2, 4, 8 s through an injected sleep.
- Tests: `test_distribution` 293 (was 264) — `RegistryLedgerTests`,
  `RegistryGateTests` (FixtureForge: missing chain, missing channel pass,
  failed/cancelled supporting run, legacy base evidence, a uv blocker not
  stopping npm or brew), `ReceiptTests`, `RegistryCandidateTests`,
  `ReadMainPolicyTests` (local file:// remote), `AuthorizeWriteTests`,
  `PublishRevocationTests` (a revocation after the 2nd upload stops the 3rd).
  `test_tap` 71 (was 67). `test_registry_publish` 40, each receipt also
  round-tripped through `parse_publication_receipt` (added by the
  orchestrator; it caught one inconsistent test fixture whose tag did not
  follow its version, fixed in the test).

### npm publisher (rules 3, 11, 12) — done

- Workflow `npm-publish`: after `upload` and `install` succeed, production
  event, `publishable`, npm destination set; `ubuntu-latest`, environment
  `npm`, permissions `contents: read`, `actions: read`, `id-token: write`;
  concurrency `npm-publish-${{ needs.preflight.outputs.npm }}` without
  cancellation. Steps: checkouts (workflow revision and `current`), selection,
  bundle, original-run records when reused, setup-dist with `npm: "true"`,
  the evidence reader, a read-only `npm-plan`, then exactly one of "First
  publish to npm" (route `first-publish`; the only step with
  `NPM_FIRST_PUBLISH_TOKEN`) or "Publish to npm with trusted publishing"
  (no token), a step summary, and `distribution-npm-publication` kept on
  `always()`.
- `.github/actions/setup-dist`: new `npm` input installs Node 24.14.0 from
  nodejs.org and npm 11.21.0 from its registry tarball, each checked against
  a pinned SHA-256 (digests taken from nodejs.org's SHASUMS256.txt and the
  tarball whose sha512 equals the registry integrity). The exact install
  sequence was run on this Mac and on both rigs.
- Fake-registry cases covered in `test_registry_publish` (fresh publish,
  equal-byte retry with no write and no tag write, byte conflict, 404 vs
  401/403 vs network/5xx, stale/malformed metadata and redirects, revocation
  between prepare and upload, concurrent identical/conflicting publish,
  eventual consistency, older missing version under newer `latest` →
  `release-0.1.0`, token reaches only a fresh-404 first publish, OIDC
  failure never falls back to a token, `--ignore-scripts` plus
  `npm_config_ignore_scripts=true` on every publish, wrong npm version,
  prerelease).
- Live, read-only checks (no credential): `npm-plan` against
  registry.npmjs.org for both real bundles → `first-publish`, `latest` (both
  names 404). The production reader parsed the real `detect-libc` packument
  and byte-matched the genuine 2.1.2 tarball (SHA-256 `270dec0f…9427`).

### npm install proof (rule 14) — done

- `scripts/distribution/verify_registry_install.py npm --bundle --selection
  --target --mode public|fixture --out [--environment native|wsl2]
  [--run-id]`: fresh HOME/cache/prefix/npmrc, no tokens; `public` runs
  `npm install --global --prefix DIR --registry https://registry.npmjs.org/
  NAME@VERSION`; `fixture` installs the bundle tgz with the test-only
  preload `scripts/distribution/npm/fixture-route.js`, which answers only the
  canonical archive URL from the bundle's bytes. Checks: installed name and
  version, exactly one exposed command, `--version`, executable SHA-256 =
  archive member, equal nonzero exit for direct and wrapped
  `--no-such-distribution-option`. The executable lives at
  `<prefix>/lib/node_modules/<name>/node_modules/.bin_real/<command>`.
- Tests: `test_verify_registry_install` 14, offline via a checked-in genuine
  `detect-libc-2.1.2.tgz` seeded into a temporary npm cache (sha512 checked
  against the shrinkwrap); `fixtures/registry-install/.gitignore` un-ignores
  it (the root `.gitignore` ignores `*.tgz`).
- Workflow: `npm-install` (every build target, after a successful
  publisher, requires a `complete` receipt, `--mode public`, keeps
  `distribution-npm-install-<target>`), `npm-fixture-install` (verify mode
  only, `--mode fixture`), and `rollout-candidate` now needs both npm jobs,
  downloads `distribution-npm-*` through `.github/actions/download-artifacts`
  (the repo rule for pattern downloads), and passes the results, receipts,
  and bundle. `homebrew-tap` checks out main as `current` and passes
  `--current-root current`.
- Native dry-run installs (fixture mode, pinned Node 24.14.0 / npm 11.21.0,
  real Phase 1 bundles; every receipt validated by `parse_install_receipt`):

| Host | Target | Environment | bh | bf |
| --- | --- | --- | --- | --- |
| this Mac (arm64, Darwin 27) | aarch64-apple-darwin | native | pass, `33684c78…` | pass, `a701c3e8…` |
| `build-linux` (Debian glibc 2.41) | x86_64-unknown-linux-gnu | native | pass, `c1b9b5d6…` | pass, `f04aabc4…` |
| `build-wsl` (WSL2 Ubuntu glibc 2.43) | x86_64-unknown-linux-gnu | wsl2 | pass, `c1b9b5d6…` | pass, `f04aabc4…` |

  Receipts: `/tmp/pmc-p2/receipts-pinned/` (temporary). Not covered locally
  (pending infrastructure, as in Phase 1): native x86_64 macOS and native
  aarch64 Linux; the hosted `verify` dispatch covers them. The first rig
  copy failed the strict bundle check on macOS bsdtar's `._*` AppleDouble
  members; recorded in the os skill (`COPYFILE_DISABLE=1 tar --no-xattrs`).
- Unsupported host and wrong digest: covered by
  `test_verify_registry_install` (Darwin 23 refused before any request; a
  tampered archive fails with "checksum mismatch … nothing was installed").

### Contracts

- `tools/test-toolkit/tests/ci_workflow_contracts.rs`: credentials contract
  admits `npm-publish`'s permissions and secrets; verification contract adds
  `npm-publish`; serialize contract adds the npm group; the payload contract
  is renamed `distribution_registry_payloads_reach_the_bundle_before_any_registry_writer`
  and confines `id-token`, `NPM_FIRST_PUBLISH_TOKEN`, `registry_publish.py`,
  and `environment:` to `npm-publish`; the pinned-tools contract counts the
  Node and npm digests; the entry-point contract lists both new scripts
  (their parsers now use literal `add_parser("…")` calls so it can check
  them). New `distribution_npm_publishes_once_from_the_bundle_and_installs_on_every_target`.

### Verification

- Scope: `affected_scope.py` over this phase's files → `packages:
  [repo-deps, test-toolkit]`, `change_class: package` (the whole dirty tree
  also carries unrelated earlier work). Gates run.
- `just distribution-check`: 692 Python tests OK (35.7 s; slowest single
  test 1.16 s), then 13/13 `distribution_*` workflow contracts.
- `just _lint repo-deps`, `just _lint test-toolkit`: pass.
- `just test repo-deps test-toolkit`: first run 1773/1774 — the new
  receipt download used `actions/download-artifact` with a pattern, which
  `every_pattern_download_places_each_artifact_in_its_own_directory`
  forbids; switched to `.github/actions/download-artifacts` (key
  `rollout-candidate-npm`). Two reruns then timed out wholesale in
  untouched `ci-rollup`/`ci_plan_render` tests: every process was parked at
  `_dyld_start` behind a backlogged `syspolicyd` (≈27 s per first exec,
  load 6–7). Pre-warming the 31 test binaries serially (194 s) fixed it;
  the final run passed 1774/1774 (5 tier-filtered skips), none at or above
  5 s. Recorded in the os skill (`macos.md`).
- `just check-tier-coverage scripts tools/test-toolkit`: no stranded tests.
- Dependents: only test-only Rust (`ci_workflow_contracts.rs`) and Python
  scripts changed; no library symbol any other package uses changed, so no
  dependent package tests were run.
- Cross-OS: no Rust or path code changed; the new verifier ran natively on
  macOS arm64, Linux x86_64, and WSL2 x86_64 (table above). No Windows
  cross-check (the distribution scripts never run on Windows for npm).

### Requirement → test map

| Behavior | Tests |
| --- | --- |
| Ledger `registries` shape (absent/null/empty/wrong types/unknown keys) | `RegistryLedgerTests` |
| bh base chain before any registry; bh → bf → rest per channel; supporting runs checked; uv blocker does not stop npm | `RegistryGateTests` |
| Receipt validators, full shape matrix | `ReceiptTests`; every publisher scenario round-trips (`test_registry_publish.Harness.publish`); verifier receipts parsed in `test_verify_registry_install` |
| Candidate needs complete publication + four public native passes from this run; failure/cancel never `pass` | `RegistryCandidateTests` |
| Fresh main read; mid-run revocation stops the next write | `ReadMainPolicyTests`, `AuthorizeWriteTests`, `PublishRevocationTests`, `test_tap` revocation tests |
| Reuse/conflict/first-publish/trusted, dist-tag, polling, token isolation, no scripts, npm version | `test_registry_publish` `PublishTests`, `PlanTests`, `PackumentTests`, `ReaderTests`, `CliTests` |
| npm install checks, fixture routing, wrong digest, unsupported host | `test_verify_registry_install` (real npm/Node, offline) |
| Workflow wiring, credentials, pins, dry-run boundary | `distribution_*` contracts incl. the new npm contract |
## Phase 3

- Started 2026-11-23. Two subagents worked in parallel on disjoint files
  against a fixed interface note (the `pypi-plan`/`pypi-reconcile` CLI, plan
  JSON, exit codes, and the `uv` verifier CLI); the orchestrator then wired
  the workflow, setup-dist, contracts, docs, and the real runs.
- uv 0.9.5 is pinned, hash-checked, in the new
  `scripts/distribution/requirements-uv.txt` (PyPI's SHA-256 for the macOS
  arm64/x86_64 and manylinux aarch64/x86_64 wheels). `pinned-python.sh`
  installs it beside the pinned interpreter on macOS and Linux, so the
  distribution suites (and CI's `distribution` companion cell) run the real
  uv; setup-dist's new `uv` input installs the same file into the workflow's
  distribution venv. The verifier always runs `Path(sys.executable).parent /
  "uv"`.

### PyPI publisher (rules 8, 10, 11, 13) — done

- `registry_publish.py`: `PypiRegistry` (a pypi.org reader for JSON and a
  separate files.pythonhosted.org reader for bytes), strict
  `parse_pypi_project` / `parse_pypi_release`, `plan_pypi_publish`,
  `prepare_pypi`, `parse_pypi_plan`, `reconcile_pypi`; `PYPI_FILE_LIMIT`
  (100 MiB), `PYPI_PROJECT_LIMIT` (10 GiB), and the empty reviewed
  `PYPI_STORAGE_LIMITS` map. CLI `pypi-plan` (authorize, read, compare,
  quota, stage only missing verified wheels, authorize again last, write the
  plan and the pre-write receipt) and `pypi-reconcile` (after the action,
  bounded polling, final receipt and verdict). Exit codes 0 publish/complete,
  1 conflict/partial/failed/refused registry state, 2 invalid input or
  refused authorization, 3 pending (storage limit or setup).
- Fixtures: `scripts/distribution/fixtures/pypi/uv.json`,
  `uv-0.9.5.json`, trimmed from real read-only responses.
- `test_registry_publish`: 69 tests (was 40), 0.19 s.

### PyPI install proof (rule 14) — done

- `verify_registry_install.py uv`: same arguments and receipt as npm. Public:
  `uv --no-config tool install --no-build --python <interpreter>
  --no-python-downloads --index-url https://pypi.org/simple NAME==VERSION`;
  fixture: the same against a `file://` PEP 503 index holding only the
  target's bundle wheel, plus `--offline`. Fresh HOME, TMPDIR, XDG dirs,
  `UV_CACHE_DIR`, `UV_TOOL_DIR`, `UV_TOOL_BIN_DIR`, `UV_PYTHON_INSTALL_DIR`,
  `UV_PYTHON_DOWNLOADS=never`; every inherited `UV_*`, `PIP_*`, `PYPI*`,
  `TWINE*` and credential-like variable removed. Checks: the bin dir exposes
  exactly the command, linked into the tool venv; `--version`; the
  executable's SHA-256 equals the archive member.
- **Departure from the plan:** uv 0.9.5's `tool install` has no
  `--only-binary` flag (`unexpected argument '--only-binary' found`; `uv tool
  install --help` lists only `--no-build`/`--no-binary`). `--no-build` is
  uv's equivalent ("never build from source"); with an sdist served it
  refuses with "building from source is disabled". The spec and plan are
  left as decided; the docs state the real command.
- `test_verify_registry_install`: 24 tests (was 14), 2.6 s, real uv 0.9.5
  offline. Native dry run on this Mac (fixture mode, real Phase 1 bundles):
  bh pass `33684c78…c0e4` (`bh 0.1.0`), bf pass `a701c3e8…44ce` (`bf 0.1.0`),
  the same digests as the npm proof for the same archives.

### PyPI workflow (rules 8, 10, 11, 13) — done

- `distribute-binaries.yml`:
  - `pypi-fixture-install` (verify mode only, every target, setup-dist
    `uv: "true"`, `verify_registry_install.py uv --mode fixture`, artifact
    `distribution-pypi-fixture-install-<target>`).
  - `pypi-publish`: needs `upload` and `install` successful, production event,
    `publishable`, `uv` set; `ubuntu-latest`, environment `pypi`,
    permissions `contents: read`, `actions: read`, `id-token: write`;
    concurrency `pypi-publish-${{ needs.preflight.outputs.uv }}` without
    cancellation. Steps: checkouts (workflow revision and `current`),
    selection, bundle, original-run records when reused, setup-dist, the
    evidence reader, `pypi-plan` (authorize → read → stage → authorize last;
    sets `upload=true` only for `action: publish` with a nonempty `staged`),
    `pypa/gh-action-pypi-publish@7245906f…` (v1.14.3; `packages-dir` = the
    stage, `attestations: true`, `skip-existing: false`,
    `continue-on-error: true`), `pypi-reconcile` on `always()` with
    `--action-outcome ${{ steps.upload.outcome }}` (via env), a step summary,
    and `distribution-pypi-publication` kept on `always()`. No token exists
    on this path. The pinned action's own container is pulled when its step
    starts, i.e. after the final authorization; it is pinned by commit SHA.
  - `pypi-install`: every build target after a successful publisher; jq
    requires a `complete` uv receipt; `--mode public`; artifact
    `distribution-pypi-install-<target>`.
  - `rollout-candidate`: needs both PyPI jobs, downloads `distribution-pypi-*`
    through `.github/actions/download-artifacts` (key
    `rollout-candidate-pypi`), passes `--uv-publish/--uv-install`.
  - Header comments: flow diagram, verify-mode reach list, credentials.
- `.github/actions/setup-dist`: new `uv` input installs
  `requirements-uv.txt` hash-checked into the distribution venv and checks
  `uv --version`.
- **Defect found on the rigs and fixed:** the Linux uv wheels print
  `uv 0.9.5` with no `(commit date)` suffix, so both the verifier's
  `startswith("uv 0.9.5 ")` and setup-dist's first pattern refused the
  pinned uv on Linux (both rigs: "is 'uv 0.9.5' (exit 0), not the pinned uv
  0.9.5"). Added `is_pinned_uv` (first two words `uv`, `0.9.5`), tests for
  both forms and near misses (`uv 0.9.50`, `uvx 0.9.5`), and the
  `"uv 0.9.5" | "uv 0.9.5 "*` pattern in setup-dist.
- **Reconcile change (orchestrator, after the doc review):** a failed upload
  action that left none of the staged wheels on PyPI is now `pending`
  (exit 3), not `failed`; rules 10 and 13 make a quota rejection and missing
  trust pending setup, and PyPI's answer is visible only in the action log.
  Some staged wheels present → `partial` (exit 1, preserved); a "successful"
  action whose wheels never appear → `failed`. Tests:
  `test_a_wholly_refused_upload_is_pending_setup`,
  `test_a_refused_upload_beside_reused_wheels_is_still_pending`,
  `test_a_successful_action_whose_wheels_never_appear_fails`.
- `distribution.py`: the candidate's job labels now name the real jobs
  (`pypi-publish`, `pypi-install`); the CLI flags stay `--uv-publish` /
  `--uv-install` and their validation errors name the flag. New
  `RegistryCandidateTests.test_both_registries_are_recorded_only_when_both_succeed`
  (both registries recorded and parsed back by the ledger; PyPI
  failure/cancel/skip, partial write, pending quota, missing uv target, and
  npm-only receipts each mint nothing).
- Contracts (`ci_workflow_contracts.rs`): credentials (permissions and the
  read-only evidence secrets for `pypi-publish`; the three PyPI jobs must
  exist), verification (`pypi-publish` needs a publishable production
  event), serialize (`pypi-publish-<uv>` group), payload (only the two
  publishers may name `id-token`, `registry_publish.py`, `environment:`;
  `NPM_FIRST_PUBLISH_TOKEN` only npm, `gh-action-pypi-publish` only PyPI; no
  `password:`/`PYPI_API_TOKEN`), entry points (`pypi-plan`,
  `pypi-reconcile`), pinned tools (`requirements-uv.txt` exact pin with
  hashes, installed by setup-dist and `pinned-python.sh`), recovery (both
  publishers pass `--bundle-run/--bundle-jobs` in every bundle-reading step),
  candidate needs line, and the new
  `distribution_pypi_publishes_missing_wheels_once_and_installs_on_every_target`.
  Mutation check: flipping the action's `continue-on-error` fails the new
  contract.

### Update release guides — done

- A Documenter subagent updated `docs/distribution.md` (current-state
  callout tied to the ledger, PyPI platform floors and claudine's ALSA
  exclusion, the uv install route, the extended Mermaid flow from preflight
  through both registry publishers and install matrices to the ledger entry,
  "Publishing to PyPI" with trusted publishing/OIDC, storage limits and
  overrides, the real `--no-build` command, verify-mode local index,
  candidate rules, the initial-rollout operator sequence, "When a registry
  publication fails" status table, PyPI setup with the pending publisher),
  `docs/releases.md`, `.claude/skills/rust-devops/SKILL.md` (a short
  Registries pointer; also corrected "only brew and binstall are
  publishable" and "No package is approved", which `docs/deployment.yaml`
  contradicts), and `.claude/skills/rust-devops/ci-cd.md` (npm/PyPI no
  longer "planned").
- Drift found and resolved in favor of the code: every "PyPI planned / not
  wired" statement; credentials lists missing `pypi-publish`; the
  `registry_publish.py` docstring's exit-3 text (npm-only) now covers PyPI.

### Final acceptance — done

- Resumed 2026-11-25 in a new session. The earlier Phase 3 session had
  checked off every task except this one and recorded no gate results or
  `phase_result`. No repository source changed in this session. The work
  here was verification, plus the plan checkbox and this log.
- **Contracts.** The `distribution_*` contracts already cover the PyPI jobs
  in each area the task names. Job dependencies: `pypi-publish` needs
  `[preflight, upload, install]`, `pypi-install` needs the publisher, and
  `rollout-candidate` needs both. Credentials: only the two publishers may
  name `id-token`, `environment:`, or `registry_publish.py`, and no
  `password:` or `PYPI_API_TOKEN` exists. Tool pins: uv 0.9.5 with hashes,
  and the action pinned by commit SHA. Bundle reuse: both publishers pass
  `--bundle-run`/`--bundle-jobs` in every step that reads the bundle. Entry
  points: `pypi-plan`, `pypi-reconcile`, and the verifier's `npm`/`uv`.
  Nothing needed extending.
- `just distribution-check`: **736 Python tests OK (36.4 s)**, then **14/14
  `distribution_*` workflow contracts** (each 0.01–0.08 s).
  `git diff --check`: clean (exit 0).
- **Credential-free end-to-end flow.** The driver (`/tmp/pmc-p3/final/accept.py`,
  temporary; output in `accept.json`) ran with the current scripts against
  the real Phase 1 schema-2 bundles (`bundle.json` run IDs as stored;
  `bh` bundle.json `3882bfde…5a39`, `bf` `f6c95efd…2afb`):

  | Step | bh | bf |
  | --- | --- | --- |
  | `distribution.py check-bundle` (CLI) | exit 0, `valid`, 11 Release assets | exit 0, `valid`, 11 Release assets |
  | npm tgz | `bbbd7066…c926`, 20383 B | `7bf86fad…ccde`, 20235 B |
  | live read-only npm plan (registry.npmjs.org) | `publish`, route `first-publish`, dist-tag `latest` (404) | same |
  | live read-only PyPI plan (pypi.org) | exit 0, `publish`, 4 staged, 2 authorizations | same |
  | revocation after the first authorization, through `_recheck_policy` on the real `docs/deployment.yaml` text (PyPI) | exit 2, stage empty, receipt `failed`: "main: packages.biscuit-hash-cli.uv: resolved to 'biscuit-hash-cli' at preflight but is now None; nothing more is written" | same for bf |
  | same revocation (npm, first-publish route) | exit 2; npm only ran `npm --version`, and `npm publish` never ran | same |
  | partial PyPI upload (one wheel from an earlier run, the action uploads one more and fails) | plan stages 3 → reconcile exit 1 `partial` (reused, uploaded, missing ×2) → retry stages 2 → reconcile exit 0 `complete` | same |

  Wheel digests (bh): arm64 `001aa798…8052`, macOS x86_64 `4198a574…43e5`,
  manylinux aarch64 `c06a8d7b…11b7`, manylinux x86_64 `9b949017…33b4`.
  (bf): `bb936637…ce18`, `84e585ba…c390`, `1095dbdb…b13c`, `8f8c7e61…6e96`.
  Every receipt parsed with `parse_publication_receipt`.
- **Native fixture installs with the current verifier** (pinned Node
  24.14.0, npm 11.21.0, uv 0.9.5). All 12 receipts passed
  `parse_install_receipt`:

  | Host | Target / env | npm bh | npm bf | uv bh | uv bf |
  | --- | --- | --- | --- | --- | --- |
  | this Mac (arm64, Darwin 27, Python 3.12.5) | aarch64-apple-darwin / native | pass `33684c78…c0e4`, `bh 0.1.0` | pass `a701c3e8…44ce`, `bf 0.1.0` | pass, same digest | pass, same digest |
  | `build-linux` (Debian glibc 2.41, Python 3.13.5) | x86_64-unknown-linux-gnu / native | pass `c1b9b5d6…2e7d` | pass `f04aabc4…f110` | pass, same | pass, same |
  | `build-wsl` (WSL2 Ubuntu glibc 2.43, Python 3.14.4) | x86_64-unknown-linux-gnu / wsl2 | pass, same as Linux | pass, same | pass, same | pass, same |

  The digests match the Phase 1 and Phase 2 records for the same archives.
  The rig bundles are byte-identical to the local ones (same `bundle.json`
  and payload SHA-256s). Receipts: `/tmp/pmc-p3/final/receipts/`
  (temporary). Still pending infrastructure, as in Phases 1–2: native
  x86_64 macOS and native aarch64 Linux. The hosted `verify` dispatch from
  the merged workflow covers both.
- **Refused cases (transcripts).**
  - A `--target` that is not this host:
    `error: --target: is x86_64-unknown-linux-gnu, but this host installs
    aarch64-apple-darwin`, exit 2, no receipt written.
  - An index holding only the manylinux wheel, installed on this Mac with
    the verifier's exact uv argv:
    `× No solution found … biscuit-hash-cli==0.1.0 has no wheels with a
    matching platform tag (e.g., macosx_27_0_arm64) … hint: Wheels are
    available … on the following platform: manylinux_2_35_x86_64`. It exits
    1, installs nothing, and does not fall back to building from source.
- **Old shapes.** The live `.github/distribution/rollout.json` (`69cc5f6f…3e79`)
  is unchanged: first package `biscuit-hash-cli`, 0 verified entries, and
  the pending list as found. It parses with the current `parse_rollout`, and
  the live `docs/deployment.yaml` parses with `parse_policy`. The tests that
  compare the GitHub asset set and the legacy shapes:
  `test_a_build_without_registries_stays_schema_1`,
  `test_a_schema_1_bundle_refuses_a_registry_record`,
  `test_no_registry_keeps_the_legacy_candidate_byte_identical`,
  `test_legacy_base_evidence_still_permits_preflight`, and
  `test_first_upload_identical_partial_and_unrelated`. The four-target
  receipt fixtures are covered by
  `RegistryCandidateTests.test_both_registries_are_recorded_only_when_both_succeed`
  and `test_failed_or_mismatched_evidence_proposes_nothing`.

### Verification

- Scope: `affected_scope.py` over the whole working tree reports
  `[evidence-client, evidence-client-cli, release, release-guard, repo-deps,
  sniff, test-toolkit, darkmatter]`, `change_class: package`. The tree also
  carries unrelated uncommitted work, and none of this feature is committed
  yet. Over this feature's 58 files only: `[repo-deps, test-toolkit,
  darkmatter]`. `darkmatter` comes from a narrowed test-input cell: its
  `shipped_schema_corpus` tests scan `.claude/skills/`, which this feature
  edits. Gates were run for those three.
- `just _lint repo-deps` and `just _lint test-toolkit`: pass.
- `just test repo-deps test-toolkit`: **1775/1775 passed**, 5 tier-filtered
  skips, 37.4 s. Recorded: "L1 run recorded: 1775 test(s), none at or
  above 5.0s" (`target/slow-tests/current.md`: `slow: 0`). Load average 3–7
  on this Mac. `just slow-tests fresh` afterwards named only `plan.md` as
  changed since the run (this session's checkbox and frontmatter). No test
  reads that file.
- `just check-tier-coverage scripts tools/test-toolkit`: 0 stranded tests.
- darkmatter test-input cell: `cargo nextest run -p darkmatter --test l1 -E
  'test(/shipped_markdown_inline_schemas_parse_passively|shipped_markdown_named_type_references_resolve/)'`
  ran 2/2 passed (0.84 s and 0.86 s). These are the two tests that read
  `.claude/skills/`. Darkmatter's source was not touched, so the cell is
  exactly those tests.
- Dependents: only Python scripts and test-only Rust
  (`ci_workflow_contracts.rs`) changed. No library symbol another package
  uses changed, so no other dependent tests apply.
- Cross-OS: no Rust or path-handling code changed. The verifier ran natively
  on macOS arm64, Linux x86_64 (`build-linux`), and WSL2 x86_64
  (`build-wsl`), as tabulated above. No Windows cross-check was run: no
  touched package compiles new code, and the npm/PyPI routes never run on
  Windows. Hosts declared: `BUILD_LINUX`, `BUILD_WIN`, `BUILD_WSL`. No
  second macOS host is declared.
- No failures, skips, or load-sensitive tests in this session.

### Requirement → test map (Phase 3)

| Behavior | Tests / evidence |
| --- | --- |
| PyPI plan: all missing, partially present, all identical, wrong bytes, unexpected wheel or sdist, yanked file | `test_registry_publish` `PypiPublishTests` (`test_a_new_project_stages_all_four_wheels_and_reconciles_them_as_uploaded`, `test_a_partially_present_release_stages_only_the_missing_wheels`, …), `PypiMetadataTests` |
| Quota pending (project and per-file limits), then the same bundle publishes after an override | `PypiPublishTests` storage-limit tests |
| Revocation before staging or at the final check leaves the stage empty; npm revocation between prepare and upload | `test_revocation_before_staging_or_at_the_final_check_leaves_the_stage_empty`, `test_revocation_between_prepare_and_upload_stops_the_write`; scripted run above (both packages, both channels) |
| Raced upload, failure after one wheel, refused upload is pending, a "successful" action whose wheels never appear fails | `PypiReconcileTests` (`test_a_raced_identical_upload_after_a_failed_action_is_complete`, `test_a_failure_after_one_wheel_preserves_the_partial_upload`, `test_a_wholly_refused_upload_is_pending_setup`, …); scripted partial → retry above |
| Stable-version, scope, unpublishable selection, and schema-2 substitution are refused before any read | `test_a_prerelease_unpublishable_or_uv_less_selection_is_refused_before_any_read`, `PypiCliTests`, `test_distribution` bundle tests |
| uv install proof: fresh dirs, pinned uv, `--no-build`, digest, version, incompatible tag refused, credential stripping | `test_verify_registry_install` `UvFixtureModeTest`/`UvPublicModeTest` (real uv 0.9.5, offline); native receipts above; incompatible-wheel transcript above |
| Candidate: four-target receipts per registry; failure, cancel, partial, or pending never mint `pass`; legacy candidate byte-identical | `RegistryCandidateTests.test_both_registries_are_recorded_only_when_both_succeed`, `test_failed_or_mismatched_evidence_proposes_nothing`, `test_no_registry_keeps_the_legacy_candidate_byte_identical` |
| Workflow: job dependencies, credentials, pins, bundle reuse, entry points, dry runs never reach a publisher | the 14 `distribution_*` contracts, including `distribution_pypi_publishes_missing_wheels_once_and_installs_on_every_target` and `distribution_verification_runs_cannot_reach_publication` |
| Old shapes unchanged | `test_a_build_without_registries_stays_schema_1`, `test_a_schema_1_bundle_refuses_a_registry_record`, `test_legacy_base_evidence_still_permits_preflight`; live ledger and policy parse (above) |