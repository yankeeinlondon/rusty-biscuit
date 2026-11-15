---
kind: plan
name: publish-more-channels
spec: 2026-11-06-publish-more-channels
total_phases: 4
created: 2026-11-12
phase: 1
agent: claude/sonnet
yolo: true
---

# Plan: publish CLIs through npm and PyPI

## Summary and Definition of Done

### What the work is

`2026-10-28-publish` built the distribution automation: `scripts/ci/distribution.py`
decides, `.github/workflows/distribute-binaries.yml` builds four targets, uploads
Release assets, and proves installs. Only `brew` and `binstall` are publishable
channels today. This work adds two more registry channels, **npm** and **PyPI
(`uv`)**, as extensions of that same handwritten workflow and decision module.
crates.io is deferred by ruling `crates-io-deferred`, so `install` stays disabled
and nothing in this plan touches release-plz or `publish = false`.

Concretely the work adds:

1. Channel-specific name validation and per-registry duplicate detection for `npm`
   (scoped names) and `uv` (PEP 503 normalization), in `parse_policy`.
2. Selection, asset, provenance, bundle, upload-order and rollout-ledger support
   for the npm package tarball and four platform wheels.
3. An npm path: dist's npm installer, a deterministic hardening step that adds the
   checksum verification and refusal behavior dist's wrapper lacks, a publisher
   job, and a per-target install proof.
4. A PyPI path (ruling `pypi-wheel-source`: wrap the verified release binaries, no
   maturin): a stdlib-only wheel builder, a manylinux audit, a publisher job, and a
   per-target install proof. `claudine-cli` is refused for `uv` until its ALSA
   dependency is resolved.
5. Registry readers that decide, per package file, `publish`, `reuse`, or `conflict`
   from the registry's own recorded digest, so a retry publishes only what is missing.
6. Tests, the docs (`docs/distribution.md`, `docs/releases.md`), and the
   `rust-devops` skill.

### What this implementation cannot do, stated up front

No package is approved (`docs/deployment.yaml`), the rollout ledger holds no
verified release (`.github/distribution/rollout.json`: `"verified": []`),
`RELEASE_APP_BOT_LOGIN` is unset, and registry accounts, trusted publishers, and
the npm scope do not exist. Therefore a live publication is impossible during this
implementation, and the spec's "prove from the live registry" acceptance is an
**author action after the review**, not a phase task. This plan delivers
everything that can be proven offline plus a nonpublishing `verify` mode, and it
records the live steps as ledger `pending` items and a runbook in
`docs/distribution.md`. The implementation never edits `docs/deployment.yaml` to
enable `npm` or `uv`, never contacts npm or PyPI with a write, and never creates a
tag or Release.

### Definition of done

1. `just distribution-test` passes with the new suites registered; `just
   distribution-check` passes including the updated `distribution_*` workflow
   contracts; `just lint` is clean for `scripts/` and `tools/test-toolkit/`.
2. The focused tests the spec lists exist and pass: scoped and normalized names,
   unapproved packages, version mismatches, revocation, conflicting existing
   uploads, partial retries (each for npm and `uv`).
3. A `verify` dispatch design is in the workflow: `verify-select` accepts `--npm` and
   `--uv`, and the verify path builds the npm tarball and the four wheels and runs
   every check that needs no registry (hardened-wrapper tests, wheel install into an
   isolated `uv tool` directory on each runner's own target).
4. `docs/distribution.md`, `docs/releases.md`, and
   `.claude/skills/rust-devops/SKILL.md` describe the new channels, the pending live
   steps, and the crates.io deferral, with no mention of a feature directory.
5. Existing ledger entries and every existing test still pass unchanged (the ledger
   extension is additive).
6. The implementation log lists, for the author's review: the dist spike outcome,
   the `claudine-cli` `uv` refusal, the python-retirement interaction (Rule 18), and
   the live steps still owed.

## Phase 1: Rules, spike, and decision-layer foundations

### Necessary Rules

**R1. Scope: npm and `uv` only; crates.io is out.** Ruling `crates-io-deferred`.
`install` stays `false` in `docs/deployment.yaml`; `SUPPORTED_CHANNELS` becomes
`{"binstall", "brew", "npm", "uv"}`; `install` and every other channel remain
refused by the existing "this workflow publishes only ..." error (update its text
to list the four). No changes to `release-plz.toml`, `Cargo.toml` `publish`, or
dependency versions.

**R2. Implementation language is Python in the existing modules.** The spec names
`scripts/ci/distribution.py` and the handwritten workflow. New code goes in:
`scripts/ci/distribution.py` (decisions), and three new stdlib-only modules in
`scripts/distribution/`: `wheels.py`, `npm_package.py`, `registries.py`. No new
third-party Python dependency except two exact pins added to
`scripts/ci/requirements-distribution.txt`: `auditwheel==6.8.2` and `uv==0.13.8`
(the latest versions `pip index versions` listed on 2026-11-12). Evidence: the
repo's existing `installers.py`/`tap.py` pattern and `run_suites.py`'s exact-pin
check.

**R3. Existing channel names and approval stay as-is.** `npm` and `uv` already
exist in `CHANNELS` and `ENTRY_FIELDS`; no schema change in
`docs/deployment.yaml`. `install`/`binstall` semantics unchanged. `binstall`
still does not authorize crates.io.

**R4. Channel-specific name validators.** `_channel()` in
`scripts/ci/distribution.py:692` keeps `_CHANNEL_NAME` for every other channel and
dispatches `npm` and `uv` to new validators (a dict `_NAME_RULES: Mapping[str,
Callable[[str], str | None]]` returning an error message or `None`):

- `npm_name_problem(name)`: lowercase only; optional `@scope/` prefix; scope and
  package each match `[a-z0-9][a-z0-9._-]*` with no leading `.`/`_`; total length
  at most 214; no `+`, `~`, `'`, `!`, `(`, `)`, `*`, no uppercase, at most one `/`,
  and a `/` only after an `@scope`. Evidence: npm's name rules for new packages;
  `_CHANNEL_NAME` rejects `@` and `/` (spec sentence).
- `python_name_problem(name)`: matches `^[a-z0-9]([a-z0-9._-]*[a-z0-9])?$`
  (lowercase subset of the PyPI name grammar; the repo's crate names are
  lowercase, and `true` resolves to the crate name which satisfies it). Reject
  empty, leading/trailing `.`/`-`/`_`.
- A boolean `true` keeps resolving to the crate name, which must then also pass
  the channel's validator (so a crate name that PyPI or npm would reject is a
  located error, not a late registry failure).
- The shared `_CHANNEL_NAME` regex is **not** loosened.

**R5. Per-registry duplicate detection.** In `parse_policy` the `claimed` key
becomes `(channel, canonical(channel, name))` where `canonical` is: `npm` → the
name unchanged (already lowercase by R4); `uv` → PEP 503 `re.sub(r"[-_.]+", "-",
name).lower()`; every other channel → the name unchanged. The error text stays
`resolves to {name!r}, already used by {owner!r}` and for `uv` adds `(normalized
{canonical!r})` when it differs from `name`. Two packages whose names normalize
equal (`my_cli` and `my-cli`) therefore collide.

**R6. Stable versions only for registry channels.** In `select_release` and
`select_verification`, when `npm` or `uv` is in the selected channels and the
version has a prerelease or build component, raise `DistributionError(f"{package.
manifest_path}: package.version", "is {version}; npm and uv publish only stable
major.minor.patch versions")` before anything builds. Evidence: spec "reject other
forms before uploading". This is an error, not an ignore, because the channel was
approved for a release the registry channel cannot carry.

**R7. `claudine-cli` is refused for `uv`.** Add `UV_BLOCKED: Mapping[str, str] =
{"claudine-cli": "links libasound.so.2, which manylinux_2_35 does not allow as an
external dependency"}`. `select_release` and `select_verification` raise
`DistributionError(f"{policy}: packages.claudine-cli.uv", "<reason>; leave uv false
until the ALSA dependency is bundled or removed")` when `uv` is selected for a
blocked package. Evidence: `docs/distribution.md` ("`claudine` needs ALSA on
Linux") and the spec's manylinux paragraph. The spec's own fallback ("leave its
`uv` entry disabled and report the blocker") is the decision: no audit of the real
executable is attempted for it at planning time because no Linux executable
exists on this host. Every other package is audited per wheel by the audit step
(R15) with no static exception.

**R8. Rollout gating for registry channels, additive to the ledger.** The first
chain gate (`ROLLOUT_CHANNELS`, `check_rollout`) is unchanged. A new optional
ledger entry field `registry_channels` holds per-channel evidence, and a new
`REGISTRY_ORDER = ("biscuit-hash-cli", "biscuit-file-cli")` defines the spec's
"`bh`, then `bf`, then the rest":

- `npm`/`uv` on `biscuit-hash-cli`: needs only the existing first-chain rule (none
  for `bh` itself).
- on `biscuit-file-cli`: needs a verified `biscuit-hash-cli` entry whose
  `registry_channels[<channel>]` is complete (R9).
- on any other package: needs complete entries for **both** `biscuit-hash-cli` and
  `biscuit-file-cli` on that channel.
- Each qualifying entry's `run_id` is confirmed by `forge.workflow_run` through the
  existing `check_rollout_run` in `gate_rollout`; `check_policy_rollout` also
  refuses an approved entry that enables a channel the ledger does not permit.
- The gating function is `check_channel_rollout(channel, package, ledger) ->
  tuple[RolloutEntry, ...]`, a sibling of `check_rollout`.

**R9. Ledger entry shape for registry evidence.** `ROLLOUT_ENTRY_FIELDS` keeps its
nine required fields; a new `ROLLOUT_ENTRY_OPTIONAL = frozenset({"registry_
channels"})`. `_exact_keys` gains an `optional` parameter (absent optional keys are
allowed; unknown keys still error). `registry_channels` is a mapping whose keys are
a nonempty subset of `("npm", "uv")` and whose values are exactly
`{"upload": "published"|"reused", "installs": {<each of TARGETS>: "pass"}}`.
`upload` and `installs` are separate keys so upload success and verified
installation are recorded separately (spec). A channel is **complete** when it
appears in the entry (every key already forces `pass` on every target). An empty
`registry_channels` mapping is an error ("omit it"). `RolloutEntry` gains
`registry: tuple[tuple[str, str], ...]` of `(channel, upload)`. Existing entries
without the field stay valid; `incomplete` is unchanged.

**R10. Selection and asset model.** `Selection.from_json` accepts `npm` and `uv`
channels (string names). New helpers in `distribution.py`:

- `npm_package_name(selection)` → `(scope|None, package)` split from
  `channels["npm"]`.
- `npm_asset_name(package)` → `f"{package}-npm-package.tar.gz"` (confirmed or
  replaced by the Task 1.1 spike, which writes the observed name into
  `scripts/ci/fixtures/distribution/npm-spike.json`; the function returns the
  fixture's value so code and fixture cannot disagree).
- `wheel_distribution(selection)` → PEP 503 name with `-`→`_` (e.g.
  `biscuit_hash_cli`); `wheel_name(selection, target)` → `f"{dist}-{version}-py3-
  none-{WHEEL_PLATFORM[target]}.whl"` where `WHEEL_PLATFORM` maps
  `aarch64-apple-darwin`→`macosx_15_0_arm64`, `x86_64-apple-darwin`→
  `macosx_15_0_x86_64`, `aarch64-unknown-linux-gnu`→`manylinux_2_35_aarch64`,
  `x86_64-unknown-linux-gnu`→`manylinux_2_35_x86_64`. The macOS `15_0` comes from
  `installers.macos_floor()` (`.github/distribution/build-images.json`), and the
  glibc `2_35` from `MIN_GLIBC`; `WHEEL_PLATFORM` is computed from them, not
  hard-coded.
- `dist_release_assets(selection)` = today's `expected_release_assets` plus the npm
  tarball when `npm` is selected. `expected_release_assets` becomes
  `dist_release_assets ∪ wheels` (four wheels when `uv` is selected).
  `validate_plan` and the plan-artifact check use `dist_release_assets`
  (dist does not know wheels); provenance, `bundle_assets`, `upload_order`, and
  `publish_release_assets` use the full set. Wheels and the npm tarball are
  therefore bundle members and Release assets, byte-reconciled by the existing
  `reconcile_assets` machinery (spec: "keep the generated packages and checksums in
  the existing build bundle").
- `upload_order`: archives and sidecars, `sha256.sum`, installer, npm tarball,
  wheels (sorted), formula, provenance last.
- Provenance `assets` already records size and `sha256`; wheels and the npm tarball
  get their `sha256` from `sha256.sum` when dist wrote one, and otherwise from a
  `registry-sums.txt`-free path: `wheels.py`/`npm_package.py` append their own
  line to `sha256.sum` in the same `<sha256>  <name>` format (R14), so
  `read_checksums` stays the single source and `check-sums` verifies them with the
  platform tool like every other asset.

**R11. Registry state is read through one abstract interface.** `scripts/
distribution/registries.py` defines `class Registry(abc.ABC)` with
`npm_version(name, version) -> NpmVersion | None` and `pypi_files(name, version) ->
dict[str, str]` (filename → sha256, empty when the version has no files), plus
`GitHubRegistry`-style real implementation `HttpRegistry` over `urllib` against
`https://registry.npmjs.org/` and `https://pypi.org/pypi/`. Tests use `FakeRegistry`.
No write method exists on the interface: writes are the workflow's `npm publish`
and `uv publish` steps, fed only the files the plan lists.

**R12. Reconciliation decisions.** `registries.plan_npm(selection, tarball_bytes,
registry)` → `RegistryPlan(action, dist_tag, reason)`:

- version absent → `publish`;
- version present and the registry's `dist.integrity` (SRI sha512) equals the
  bundle tarball's → `reuse`;
- version present with a different integrity → raise `AssetConflict` (nothing
  published; a changed build needs a new version);
- `dist_tag`: `latest` only when the version is greater than every semver version
  already in the packument `versions` map (and `dist-tags.latest`), else
  `backfill`. Evidence: spec "an npm `latest` tag never moves to an older version".

`registries.plan_pypi(selection, wheels, registry)` → per wheel `publish`/`reuse`,
conflict when the registry lists the filename with a different `digests.sha256`.
One conflicting wheel refuses the whole channel for that run (matches
`reconcile_assets`: any conflict uploads nothing). Post-publication
`verify_npm`/`verify_pypi` re-read the registry and raise unless every file is
`reuse`-equal.

**R13. Shared recheck before every external write.** Extract the body of
`publish_release_assets` from `_recheck_policy` through the proposal check (lines
~2379-2399) into `recheck_release(selection, forge, current_policy)` returning the
verified `ReleaseState`. `publish_release_assets` calls it; the new
`plan-registry` command calls it too, so approval, Release, tag commit, and merged
proposal are rechecked immediately before each registry write. `_recheck_policy`
already compares every channel in `selection.channels`, so a revoked or renamed
`npm`/`uv` is caught with no further change.

**R14. Hardening is deterministic and owned by this repo.** dist's npm wrapper does
not verify checksums and falls back to a static musl build on glibc mismatches
(read from dist v0.34.0's `binary.js`/`binary-install.js` at planning time), both
contrary to the spec. `scripts/distribution/npm_package.py harden` unpacks dist's
tarball, applies anchored patches (each anchor must occur exactly once, a changed
template is an error naming the anchor, mirroring `installers.harden`), and
rewrites the tarball with sorted entries, mtime 0, uid/gid 0, gzip mtime 0. If
`sha256.sum` or a `.sha256` sidecar names the tarball it is updated to the new
digest; otherwise a `sha256.sum` line is appended. The patches:

1. `package.json`: add `"os": ["darwin","linux"]`, `"cpu": ["arm64","x64"]`,
   `"license": "AGPL-3.0-only"`, `"repository"`/`"homepage"` from the selection,
   `"publishConfig": {"access": "public"}` for scoped names, and
   `"biscuitChecksums"` mapping each `supportedPlatforms[*].artifactName` to its
   SHA-256 from `sha256.sum`. Remove nothing else.
2. `binary.js`: insert a preflight that refuses, with required and found values and
   exit status 1, an unsupported OS, an unsupported CPU, Linux glibc below
   `MIN_GLIBC`, and any musl system; delete dist's static-musl fallback branch
   so the wrapper never compiles or substitutes another build.
3. `binary-install.js`: after the archive is downloaded and before extraction,
   compute SHA-256 with `node:crypto` and refuse on mismatch with the expected
   and actual digests.

Arguments and exit status pass through because dist's `run.js` already does
`process.exit(status)` with `stdio: "inherit"` (the spike confirms it). The package
exposes only the selected command because the staged opt-in already limits
`[package.metadata.dist.binaries]` to it (`render_dist_config`).

**R15. Wheel contents and audit.** `scripts/distribution/wheels.py build` extracts
the command from each verified archive (`{package}-{target}.tar.xz`, path
`{package}-{target}/{command}`) and writes a wheel with: `{dist}-{ver}.data/
scripts/{command}` (mode 0755), `{dist}-{ver}.dist-info/{METADATA,WHEEL,RECORD,
licenses/LICENSE,licenses/SOURCE.txt,licenses/THIRD-PARTY-NOTICES.md}`. `WHEEL`:
`Wheel-Version: 1.0`, `Generator: biscuit distribution`, `Root-Is-Purelib: false`,
`Tag: py3-none-<platform>`. `METADATA`: `Metadata-Version: 2.4`, `Name`, `Version`,
`Summary` (the Cargo description), `Home-page` (Cargo homepage), `Project-URL:
Source, <CANONICAL_URL>/tree/<tag>/<package dir>`, `License-Expression:
AGPL-3.0-only`, `License-File` lines, `Requires-Python: >=3.8`. Entries are sorted,
timestamps fixed at `(2020, 1, 1, 0, 0, 0)`, compression `ZIP_DEFLATED`, so the
same inputs give the same bytes. No sdist is built. Size: a wheel above
`104857600` bytes (PyPI's 100 MiB per-file default) is an error naming the wheel,
recorded in the provenance size list otherwise; the author disables `uv` for that
package. Audit: `wheels.py audit-linux` runs `auditwheel show` on each Linux wheel
and fails unless the reported tag is at least `manylinux_2_35`; it runs in the
native `smoke` job for Linux targets (Task 3.3). macOS wheels need no audit (the
existing `inspect_archive.py` already enforces the 15.0 floor on the binary).

**R16. Credentials and GitHub environments.** Two new jobs, each the only holder of
its credential, each in its own GitHub environment:

- `npm-publish`: `environment: npm`, permissions `contents: read` + `id-token:
  write`. Uses npm trusted publishing (OIDC, no token). Only when
  `registries.py npm-state` reports the package does not yet exist, one step gets
  `NODE_AUTH_TOKEN: ${{ secrets.NPM_FIRST_PUBLISH_TOKEN }}` in its own `env:`
  (spec: scope any first-publication token to that one step).
- `pypi-publish`: `environment: pypi`, same permissions. `uv publish
  --trusted-publishing always` with the files `plan-registry` listed; a PyPI
  pending publisher (per new project, bound to workflow `distribute-binaries.yml`
  and environment `pypi`) is the credential. No secret.
- No other job gains a secret or `id-token`. The contract test
  `distribution_scopes_each_credential_to_the_one_job_that_needs_it` is updated to
  allow exactly these two jobs `id-token: write` and exactly the one npm token
  line.
- Node: `actions/setup-node@v5` with `node-version: "24"` plus a step failing when
  `npm --version` is below 11.5.1 (trusted publishing's minimum).

**R17. Publisher jobs run after upload, and install proofs after publisher.**
`needs` and conditions mirror `upload`/`binstall`: publisher jobs need
`[preflight, upload]`, run only for a production event (release or recover) with
`needs.upload.result == 'success'` and the channel selected; install jobs
(`npm-install`, `uv-install`, matrix over `build_matrix`) need their publisher and
run on each target's own runner. A registry publisher failing never cancels the
others (`fail-fast: false`, independent jobs). `rollout-candidate` adds both
channels' publish and install results (R20).

**R18. Python-retirement interaction.** `2026-11-06-python-retirement` plans to
port `distribution.py` and `scripts/distribution/*.py` to Rust (its R11 preserves
behavior). It depends on specs that have not landed, and this spec has no
dependency on it, so this work lands in Python now. The implementation log records
the new surface (new subcommands, modules, ledger field) so the port carries it.
No Rust port is attempted here.

**R19. Retry semantics.** Publishing never overwrites, deletes, or downgrades
(`npm publish` of an existing version and `uv publish` of an existing file are
never invoked: `plan-registry` lists only missing files, and an equal existing file
is `reuse`). A recover run with `bundle-run-id` reuses the original tarball and
wheels from the bundle; a fresh rebuild after a partial publication is already
refused by `publish_release_assets` for Release assets, and registry planning
refuses any difference the same way. A bad release is fixed with a new version.

**R20. Rollout candidate for the new channels.** `rollout_candidate` gains
`--npm-publish`, `--npm-install`, `--uv-publish`, `--uv-install` (job results from
`JOB_RESULTS`). For each registry channel: not selected → both jobs must be
`skipped` and the channel is absent from the entry; selected → both must be
`success`, and the entry gets `registry_channels[channel] = {"upload": <published|
reused>, "installs": {target: "pass"}}` where `upload` is read from the publisher
job's output `upload_state` (`published` when it uploaded, `reused` when the
registry already held identical bytes). Any other combination is a located error.
The candidate is validated through `_rollout_entry` as today.

**R21. Pending items.** Update `.github/distribution/rollout.json` `pending` with
(name must match `_CHANNEL_NAME`): for `biscuit-hash-cli`: `npm-publisher` (npm
scope/package, trusted publisher, and the first-publish token secret do not exist),
`pypi-publisher` (pending publisher not configured), `registry-environments` (the
GitHub environments `npm` and `pypi` do not exist); for `biscuit-file-cli` and each
other roster package except `claudine-cli`: `registry-chain` (waits for verified
`npm`/`uv` entries on `bh`, and `bf` for the rest); for `claudine-cli`:
`uv-manylinux` (libasound.so.2 is not manylinux-compatible; `uv` stays disabled) in
addition to `registry-chain`. `docs/deployment.yaml` is not edited.

**R22. Verify mode.** `verify-select` gains `--npm NAME` and `--uv NAME` (validated
by R4/R7 with the same validators), the workflow's verify dispatch gains inputs
`npm` and `uv` (strings, empty = off). A verify run builds the npm tarball and
wheels, runs the hardened-wrapper structural checks, audits Linux wheels, and
installs each wheel into an isolated `uv tool` directory on its own target. It
cannot reach `npm-publish`, `pypi-publish`, or the install jobs (their conditions
require a production event, as for `upload`).

**R23. Input robustness default.** Every invalid shape in policy names, ledger
fields, registry responses, and CLI inputs produces a located `DistributionError`
(exit 2), runs nothing, publishes nothing. Exceptions are listed in the Input
Robustness section below.

**R24. crates.io wording.** Docs state that crates.io publication is deferred and
`install` stays disabled; `cargo binstall --git` serves Rust users. No placeholder
names are reserved.

### Input Robustness Matrix

Loaders touched: (a) the strict YAML loader behind `parse_policy` (unchanged), (b) the
strict JSON loader behind `parse_rollout` (new optional field), (c) the same JSON loader
for registry API bodies (new readers), (d) `argparse` for the new flags. Document
shapes (duplicate keys, trailing content, YAML/JSON syntax) are already tested for (a)
and (b) by existing tests and need no new cell; one new document-shape cell is added
for (c): a registry body with duplicate keys is rejected by the shared `load_json`.

Default outcome (R23) applies everywhere. Exceptions:

| Field | Validator | Shape → outcome |
| --- | --- | --- |
| policy `npm` | `_channel` + `npm_name_problem` | absent/`false` → channel off; `true` → crate name (must pass validator); string → scoped or plain name; null, number, list, mapping → error (existing); `""`, uppercase, `@scope` alone, `a/b`, `@a/b/c`, 215 chars, `+` → error |
| policy `uv` | `_channel` + `python_name_problem` | same as above with the PyPI grammar; `my_cli` and `my-cli` on two packages → duplicate error |
| ledger `registry_channels` | new `_registry_channels` | absent → valid (no registry evidence); `null` → error; wrong type (list/string) → error; `{}` → error (omit it); unknown channel key (`apt`) → error; `upload` outside `published`/`reused` → error; `installs` missing a target or a value other than `pass` → error; extra key → error |
| `registry_channels.<c>.installs` elements | `_exact_keys` on `TARGETS` | wrong type for one element (`"pass"` → `1`) → error; missing target → error |
| npm packument | `registries.read_npm` | HTTP 404 → absent (valid); `versions` absent or not a mapping → error; version present without `dist.integrity` string → error; `dist-tags` absent → treated as no tags only when `versions` is `{}`, otherwise error |
| PyPI JSON | `registries.read_pypi` | HTTP 404 → absent (valid); `urls: []` → version has no files (valid); `urls` absent or wrong type → error; an element not a mapping, or missing `filename` or `digests.sha256` string → error |

Controls: each matrix row's test starts from a valid fixture (a real `deployment.yaml`
copy with one edit; a real ledger entry; a recorded real-shaped registry body) and
proves the unedited control gives the positive result. Field shapes are walked once
through the shared validator (`_channel` for the names, `_exact_keys` for ledger
mappings); each additional field needs only a control plus one invalid shape. Spawn
the CLI only for wiring: one control and one invalid case per new subcommand
(`plan-registry`, `verify-registry`, `rollout-candidate` flags) asserting the located
message and that nothing was written. Before declaring done, grep the new code for
`or ""`, `.get(`-with-default on load-bearing reads, `filter`/`isinstance`-skipping
comprehensions, and `Optional` handling that conflates absent and null; the repo's
`Fields` accessors already distinguish them, so every new read goes through `Fields`.

### Phase 1 spike

**Spike S1: what does the pinned dist's npm installer actually emit?** Reading
dist's source (`backend/installer/npm.rs`, the `binary.js`/`binary-install.js`
templates) at planning time answered the wrapper's behavior but not the generated
artifact name, whether `sha256.sum` lists it, the `run.js` exit-status passthrough,
or the exact text of the anchors R14 patches; those need a real run. One host, one
package (`biscuit-hash-cli`), `dist plan` + `dist build --artifacts=global`.

Action for each outcome, fixed in advance:

| Observation | Action |
| --- | --- |
| The npm artifact is `biscuit-hash-cli-npm-package.tar.gz`, kind `installer`, target triples = the four targets | `npm_asset_name` returns that; proceed |
| The artifact has another name | `npm_asset_name` returns the observed form; everything keyed on the function is unchanged |
| `sha256.sum` lists the tarball | `harden` rewrites that line and any sidecar (R14) and a test pins it |
| `sha256.sum` does not list it | `harden` appends the line (R14) and a test pins it |
| Every R14 anchor occurs exactly once in the generated JS | Anchored patches as designed |
| An anchor is missing or repeated | Rewrite that anchor to the observed text from the fixture; the anchor set is whatever the fixture shows. The design is unchanged because the patches are anchored text insertions |
| `dist plan` rejects `installers = ["shell", "npm"]` without extra config | Add exactly the keys the error names to `render_dist_config`, pin them in `DIST_BASE` only if workspace-level, and record them in the log |
| `run.js` does not pass status through | Patch `run.js` in `harden` to `process.exit(status)`; add the anchor |

The spike's raw outputs (the plan JSON, the unpacked package file list, the two JS
files) are committed as fixtures under `scripts/ci/fixtures/distribution/npm/` and
the observed values are written to `npm-spike.json` (`{"asset": ..., "listed_in_sums":
bool}`). The spike runs once (Task 1.1), uses the pinned dist from
`.github/distribution/build-images.json` (download into its own empty temp directory,
check the SHA-256 for the host, never run it from inside the download directory), and
is not repeated later.

### Wave 1 (sequential prerequisite)

- [ ] **1.1 Dist npm spike**
    - Download the pinned dist for this host into an empty temp directory (verify
      the SHA-256 from `build-images.json`), stage `biscuit-hash-cli` with a
      temporary overlay `installers = ["shell", "npm"]` (add `npm-scope`
      `@yankeeinlondon` and `npm-package` `biscuit-hash-cli`), run `dist plan
      --output-format=json`, then `dist build --artifacts=global` against fake target
      manifests copied from `scripts/ci/fixtures/distribution/`.
    - A global build needs real target archives, which this host cannot produce, so
      the spike is plan-only: the fixture is the `dist plan` JSON plus the template
      files fetched from `cargo-dist/templates/installer/npm` at tag `v0.34.0`
      (`binary.js`, `binary-install.js`, `install.js`, `run.js.j2`), and the status
      passthrough check reads `run.js.j2`. Whether `sha256.sum` lists the tarball
      is read from the plan's `artifacts` entry (`checksum` field).
    - Write the fixtures and `npm-spike.json`; apply the outcome table above.
    - Prerequisites: network. Risk: dist's npm output changes a plan artifact list
      that `validate_plan` rejects (expected; Phase 2 updates it).

### Wave 2 (parallel; tasks touch different regions of `distribution.py` and new modules)

- [ ] **1.2 Name validation**
    - Implement R4 and R5 in `parse_policy`/`_channel`; add `UV_BLOCKED` and the R6/R7
      refusals in `select_release` and `select_verification`; update the
      "publishes only" error text; expand `SUPPORTED_CHANNELS` (R1) and
      `Selection.from_json`.
    - Tests in `scripts/ci/test_distribution.py`: the Input Robustness rows for
      `npm`/`uv`; scoped name control; normalized duplicate (`my_cli`/`my-cli`);
      unapproved package ignored; version mismatch; revoked `npm` channel dropped
      (not fatal) when current policy no longer lists it and fatal when its name
      changed; prerelease with `npm` refused; `claudine-cli` + `uv` refused.
    - Risk: `check_policy_rollout` and existing tests that assert the old message
      text; update those assertions in the same change.

- [ ] **1.3 Asset model**
    - Implement R10: helpers, `dist_release_assets`, the widened
      `expected_release_assets`/`bundle_assets`/`upload_order`, provenance
      sizes, `validate_plan` using `dist_release_assets` and checking the npm
      artifact (`kind: installer`, four target triples) when selected.
    - Add the npm and wheel names to `render_dist_config`: for `npm`, `installers`
      gains `"npm"`, plus `npm-scope` and `npm-package` split from the name
      (scoped name) or `npm-package` only (plain). Never add `publish-jobs`.
    - Update the fixture plans and the existing tests that assert asset sets (grep
      `expected_release_assets`, `upload_order`, `bundle_assets` in
      `test_distribution.py`); add a case for each of `npm` only, `uv` only, both.
    - Depends on 1.1 (artifact name) and 1.2 (`Selection` channels).

- [ ] **1.4 Rollout ledger extension**
    - Implement R8, R9, R20: `ROLLOUT_ENTRY_OPTIONAL`, `_exact_keys(optional=...)`,
      `_registry_channels`, `RolloutEntry.registry`, `check_channel_rollout`, the
      widened `gate_rollout` (confirm each qualifying run with
      `check_rollout_run`), `check_policy_rollout`, and the `rollout-candidate`
      flags and wiring in `_parse_args`/`_command_rollout_candidate`.
    - Tests: every Input Robustness ledger row; gating order (`bh` free, `bf` needs
      `bh`, a third package needs both); an old entry without the field still
      loads and still unlocks the first chain; candidate combinations including
      refusal of `published` with a failed install.

- [ ] **1.5 Registry readers**
    - Create `scripts/distribution/registries.py` (R11, R12): `Registry`, `HttpRegistry`
      (urllib, 60 s timeout, `User-Agent: biscuit-distribution`), `FakeRegistry`
      (in test module), `read_npm`, `read_pypi`, `plan_npm`, `plan_pypi`,
      `verify_npm`, `verify_pypi`, SRI/sha256 helpers using `hashlib` (stdlib; the
      repo's hashing rule applies to Rust code, and these digests must equal the
      registries' own algorithms).
    - Add the CLI `registries.py plan --channel npm|uv --selection --bundle
      --current-root` and `verify` (the workflow calls these; they call
      `distribution.recheck_release` per R13 first).
    - Tests in `scripts/distribution/test_registries.py` (register in
      `run_suites.py` `SUITES`): absent, equal, differing bytes, partial wheels,
      dist-tag `latest` vs `backfill`, malformed bodies per the matrix, 404.

- [ ] **1.6 Shared recheck refactor**
    - Implement R13 (`recheck_release`), keep `publish_release_assets` behavior
      byte-identical; the existing publish tests are the regression proof.

### Phase 1 validation checkpoint

- [ ] `just distribution-test` is green; no existing test was weakened (diff of
      assertions reviewed in the implementation log).
- [ ] `grep` for the smells listed in the matrix section over the new code finds none
      that conflate absent and null.

## Phase 2: npm

### Wave 3 (parallel)

- [ ] **2.1 npm hardening module**
    - Create `scripts/distribution/npm_package.py` with `harden` and `inspect`
      (R14). `inspect` verifies a hardened tarball: only one `bin` entry named the
      selection's command, `biscuitChecksums` covers the four archives, no
      `postinstall` other than dist's, deterministic bytes (hardening twice yields
      identical bytes).
    - Tests (`test_npm_package.py`, registered in `SUITES`): patch anchors against
      the spike fixtures (control = unmodified fixture hardens; edits: missing anchor,
      duplicated anchor, wrong checksum count); a `node` harness test (the repo's
      CI hosts have Node; a missing `node` fails the suite, per `run_suites.py`'s
      no-skip rule) that loads the hardened `binary.js` with a shimmed
      `os`/`process` to assert refusal for Windows, an unsupported CPU, glibc 2.31,
      and musl, each with required and found text and exit status 1, and no
      network access; and a checksum test that feeds `binary-install.js` a local
      HTTP server whose body mismatches `biscuitChecksums` and expects refusal.
    - Risk: the JS patches are the only place this plan edits third-party code;
      anchors fail closed.

- [ ] **2.2 Workflow: build the npm package**
    - `package` job: after `dist build --artifacts=global`, copy the npm tarball
      into `${assets}`, run `npm_package.py harden`, then `installers.py
      check-sums`. `prepare` already runs `validate-plan`, which now checks the npm
      artifact.
    - `smoke` job (per target): add a step that, when `npm` is selected, extracts the
      hardened package and runs `npm_package.py inspect`. (No download: the wrapper
      fetches from the tag, which does not exist before upload.)
    - `preflight` outputs gain `npm` and `uv` (`jq -r '.channels.npm // ""'`), and the
      `verify` dispatch inputs `npm`/`uv` pass `--npm`/`--uv` (R22).

### Wave 4 (parallel; depends on Wave 3)

- [ ] **2.3 Workflow: npm publisher and install proof**
    - Add `npm-publish` (R16, R17): checkout workflow revision, checkout current
      branch (policy), download selection and bundle, set up node 24 and the npm
      version check, run `registries.py plan --channel npm` (which rechecks approval,
      Release, tag, proposal, reads the registry, refuses conflicts), then
      `npm publish ./<tarball> --access public --tag <dist_tag>` only when the plan says
      `publish`, then `registries.py verify --channel npm`. The npm-token step is
      the single step named in R16 and runs only when `npm-state` reports the package
      absent. Output `upload_state`.
    - Add `npm-install` (matrix over targets): `scripts/distribution/
      registry_install_check.sh npm <name> <version> <command> <target> <out-dir>`
      (new): scratch `HOME`, `npm install --global --prefix <scratch> <name>@<version>`
      polled for up to 10 minutes for registry propagation (decided; checks `npm view
      <name>@<version> version` every 20 s), then runs `<command> --version` and
      `--help`, fails on an installed command set other than exactly `<command>`.
      Linux targets run on their native runner (`ubuntu-22.04`, `ubuntu-22.04-arm`
      from `build-images.json`), the glibc floor.
    - Unsupported-platform proof: one extra step in `npm-install` for the
      `x86_64-unknown-linux-gnu` leg loads the installed wrapper with a shimmed
      `process.platform = "win32"` and asserts the refusal text.

- [ ] **2.4 Workflow contracts for npm**
    - Update `tools/test-toolkit/tests/ci_workflow_contracts.rs`: the credential-scope
      test (R16), the job list, the verification-mode test (`npm-publish` and
      `npm-install` listed with the production condition), the declared-entry-points
      test (add `registries.py`, `npm_package.py`, `registry_install_check.sh` to the
      scripts list and their subcommands), and the tool-pin test (node is pinned
      through `actions/setup-node` `node-version`).

### Phase 2 validation checkpoint

- [ ] `just distribution-check` passes.
- [ ] A fake-registry end-to-end test in `scripts/ci/test_distribution.py` walks
      `publish`, then a partial retry (`reuse`), then a conflict, for npm.

## Phase 3: PyPI

### Wave 5 (parallel)

- [ ] **3.1 Wheel builder**
    - Create `scripts/distribution/wheels.py` (`build`, `audit-linux`, `inspect`) per R15.
      `build` reads archives with `tarfile` (xz), and appends each wheel's digest to
      `sha256.sum` (R10).
    - Tests (`test_wheels.py`, registered in `SUITES`): reproducible bytes; wheel
      filename and tag per target from `WHEEL_PLATFORM`; executable mode 0755 in the
      zip; `RECORD` hashes match; no sdist; METADATA fields incl. the source link;
      archive missing the command → error; oversize wheel (monkeypatched limit) →
      located error; `audit-linux` against a stub `auditwheel` executable on `PATH`
      that prints `manylinux_2_28` (accept) and `linux_x86_64` (refuse).
    - An install test that builds a wheel around a tiny shell-script stand-in
      binary for the current host's tag and runs `uv tool install` into a scratch
      `UV_TOOL_DIR`, then runs the command; `uv` comes from the pinned requirement
      (R2), so this test runs wherever the suite runs.

- [ ] **3.2 Pins and setup**
    - Add `auditwheel==6.8.2` and `uv==0.13.8` to `scripts/ci/requirements-
      distribution.txt`; keep the `==` contract (the existing contract test checks
      exactness). Expose `UV` and the auditwheel entry point on `PATH` through the
      existing `PYTHON` venv (`${PYTHON%/*}`) in `registry_install_check.sh` and the
      workflow steps.

### Wave 6 (parallel; depends on Wave 5)

- [ ] **3.3 Workflow: wheels, audit, publisher, install proof**
    - `package` job: after the archives are in `${assets}`, run `wheels.py build`
      (when `uv` selected), then `installers.py check-sums`.
    - `smoke` job: Linux legs run `wheels.py audit-linux` on their target's wheel
      (native runner, after the archive smoke), so a non-manylinux wheel blocks
      `upload` (`upload` already needs `smoke`).
    - Add `pypi-publish` (R16, R17): `registries.py plan --channel uv` (rechecks, lists
      missing wheels, refuses conflicts), `uv publish --trusted-publishing always
      <missing wheels>` only when the list is nonempty, then `registries.py verify
      --channel uv`. Output `upload_state`.
    - Add `uv-install` (matrix): `registry_install_check.sh uv <name> <version>
      <command> <target> <out-dir>`: scratch `HOME`, `UV_TOOL_DIR`/`UV_TOOL_BIN_DIR`,
      `uv tool install --no-cache <name>==<version>` polled up to 10 minutes, run the
      command, require exactly one installed executable. One extra step on the
      `x86_64-unknown-linux-gnu` leg runs `uv pip install --dry-run --python-platform
      x86_64-pc-windows-msvc --no-deps <name>==<version>` and requires a clear
      "no matching distribution" failure (the unsupported-platform refusal).
    - `verify` mode installs each target's wheel from the local file on its own
      runner (R22).

- [ ] **3.4 Rollout candidate and contracts**
    - Pass the four new job results and the two `upload_state` outputs to
      `rollout-candidate`; update the contract tests as in 2.4 for `pypi-publish`,
      `uv-install`, the `smoke` audit step, and the `uv`/`auditwheel` pins.
    - Test: `rollout_candidate` with both channels selected and every job `success`
      yields a valid entry; each single deviating result is refused.

### Phase 3 validation checkpoint

- [ ] `just distribution-check` passes.
- [ ] A fake-registry end-to-end test walks `publish`, partial retry (one wheel
      present, three missing), and conflict for PyPI.

## Phase 4: Documentation, skill, and final validation

### Wave 7 (parallel)

- [ ] **4.1 docs/distribution.md**
    - Add: the channel table (npm, `uv`), exact-version install commands, the
      approval syntax for scoped npm names and PyPI names with a compact YAML
      example, the registry rollout order (`bh`, `bf`, then the rest), the new
      ledger field with a JSON example and a table like the existing channel table,
      the credentials table rows (environments `npm`, `pypi`, secret
      `NPM_FIRST_PUBLISH_TOKEN`, PyPI pending publisher, npm trusted publisher),
      a Mermaid flow of `upload -> npm-publish -> npm-install` and `upload ->
      pypi-publish -> uv-install`, retry behavior per registry, the `claudine`
      manylinux blocker, the size limit, and a "first live publication" runbook for
      the author (create scope/package/trusted publisher, create environments,
      dispatch). Update section 6 ("publishes only two channels") and section 7.
      State that crates.io is deferred and `cargo binstall --git` serves Rust users.
      Audience: a developer with no repository experience; explain trusted
      publishing in plain language. No mention of feature or fix directories.

- [ ] **4.2 docs/releases.md and the module docstring**
    - Update `docs/releases.md` (lines ~21 and ~406-420) to say npm and PyPI are
      distribution channels run by the distribution workflow, crates.io is still
      disabled. Update the `distribution.py` module docstring with the new
      subcommands and ledger field.

- [ ] **4.3 rust-devops skill**
    - Update the "Distribution contract" block in
      `.claude/skills/rust-devops/SKILL.md`: four publishable channels, the new
      authorities (ledger `registry_channels`, GitHub environments), the new
      invariants (no overwrite on registries, `latest` never moves back, wheels wrap
      verified binaries), and the checks (`just distribution-test` now includes
      `test_registries`, `test_npm_package`, `test_wheels`).

- [ ] **4.4 Ledger pending items**
    - Apply R21 to `.github/distribution/rollout.json`; confirm the ledger still
      parses (`distribution.py` tests load it).

### Wave 8 (sequential)

- [ ] **4.5 Final validation and log**
    - Run `just distribution-check`, `just lint` in `scripts/` and
      `tools/test-toolkit/`, and `just ci-local --plan` (record the executing cell
      count against the CI duration bands).
    - Write `implementation-log.md` in this feature directory: spike S1 outcome and
      fixtures, the dist keys added to `render_dist_config`, deviations from this
      plan, the `claudine-cli` refusal, the python-retirement note (R18), and the
      author's live-steps checklist (create the npm scope and package names, configure
      npm trusted publisher after the first token publish, configure the PyPI pending
      publisher, create environments `npm` and `pypi`, set `NPM_FIRST_PUBLISH_TOKEN`,
      approve `bh` with `npm`/`uv` through a release proposal, run the first release,
      copy the ledger candidate, then repeat for `bf`).
    - Terminal state: implementation complete, ready for review. Do not edit the
      spec's `status`, do not move anything into `_completed`, do not commit.
