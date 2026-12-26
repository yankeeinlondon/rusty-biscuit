---
kind: feature
name: publish-more-channels
date: 2026-11-06
status: finalized-spec
depends-on:
- 2026-10-28-publish
next_spec: 2026-11-06-rust-ci-planner
related:
- 2026-10-03-binary-releases
- 2026-10-27-release-process
reviewed: true
reviewed_by: codex/gpt-6.1-sol
reviewed_on: 2026-11-12
review_iterations: 2
completed: true
implemented: true
needs_rulings: false
rulings:
- id: pypi-wheel-source
  decided_by: Ken Snyder
  decided_on: 2026-11-12
  decision: Wrap the verified, checksummed release binaries in standard wheels; no separate maturin build. This supersedes the draft's maturin `bindings = "bin"` choice.
- id: crates-io-deferred
  decided_by: Ken Snyder
  decided_on: 2026-11-12
  decision: Deferred. crates.io publication is out of this implementation and `install` stays disabled; `cargo binstall --git` serves Rust users meanwhile.
$schema:
  status: |-
    enum(
        draft-spec,
        finalized-spec,
        planned,
        implemented,
        review-findings,
        human-in-the-loop,
        completed,
        on-hold,
        abandoned
    ) -> an indicator of progress for this specification
  reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
  reviewed_by: string -> the agent and model used in the spec review
  reviewed_on: date -> the date the spec was reviewed
  review_iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
  clarified: boolean -> indicates whether the specification was built -- in part -- with the 'clarify.md' prompt
  implemented: boolean -> indicates whether this spec's plan has been implemented
  implemented_by: string -> the agent who implemented the plan
implemented_by: claude/opus
---

# Publish CLIs through npm, PyPI, and optionally crates.io

## Why and current state

`2026-10-28-publish` delivers the easiest channels. These three cost more per
channel, but they reach users who will not otherwise find the tools. They carry
no dependency on the evidence work or the CI planner, so they can be picked up
any time after `2026-10-28-publish`.

That prerequisite delivered the automation, not a live channel:
[the distribution guide](../../docs/distribution.md) records no approved package
and the rollout ledger no verified release, and `release-plz.toml` still limits
release eligibility to `sniff-detection-cli` and `git-wt-cli`. The first `bh`
release through Homebrew and cargo-binstall must happen, through the existing
release process, before any channel here publishes. Reuse the existing
reviewed-release checks rather than adding another readiness rule.

## Outcome and boundaries

Approved CLI releases gain these routes (names are examples, not approvals):

| Channel | Exact-version example | Delivery |
|---|---|---|
| npm | `npm install -g @yankeeinlondon/biscuit-hash-cli@0.1.0` | `dist`-generated wrapper downloads the matching release archive |
| PyPI, for `uv` | `uv tool install biscuit-hash-cli==0.1.0` | Platform wheel containing the `bh` executable |
| crates.io, if selected | `cargo install biscuit-hash-cli --version 0.1.0 --locked` | Cargo compiles published source |
| Registry-backed binstall, if selected | `cargo binstall biscuit-hash-cli --version 0.1.0` | Existing binstall metadata locates the release archive |

Keep existing package and command names. Each new channel starts with `bh`,
then `bf`; the other six distributable commands follow only once approved and
proven on that channel. Targets are the existing four (macOS arm64/x86_64 15.0+,
Linux GNU arm64/x86_64 glibc 2.35+; WSL2 uses the Linux artifact); native
Windows, musl, and Windows ARM are out of scope. Publish stable
`major.minor.patch` versions only and reject other forms before uploading; an
npm `latest` tag never moves to an older version.

## Approval and release ownership

[`docs/deployment.yaml`](../../docs/deployment.yaml) remains the sole approval
source, read at the tag and on `main` as today, rechecked right before each
external write. An enabled channel the workflow cannot publish still fails, as
it does now. Existing keys:

- `npm`: `true` means the Cargo name; a string such as
  `@yankeeinlondon/biscuit-hash-cli` names a scoped package.
- `uv`: publication to PyPI (uv has no registry of its own); `true` or a Python
  project name.
- `install`: crates.io source publication, if selected; only `true`.
- `binstall`: unchanged; it does not authorize crates.io publication.

The current name check (`_CHANNEL_NAME` in `scripts/ci/distribution.py`) rejects
`@` and `/`, so scoped npm names need channel-specific validation, not a looser
shared pattern. Detect duplicate destinations per registry, using
[Python name normalization](https://packaging.python.org/en/latest/specifications/name-normalization/)
for PyPI.

release-plz keeps versions, changelogs, tags, and GitHub Releases. npm and PyPI
extend the handwritten `distribute-binaries.yml` and `scripts/ci/distribution.py`;
do not adopt `dist`'s generated release workflow or add release-event
subscribers that bypass preflight. Extend the rollout ledger with per-target
results for each new channel without invalidating existing entries.

## npm

Generate the wrapper with the pinned `dist`'s
[npm installer](https://axodotdev.github.io/cargo-dist/book/installers/npm.html)
and publish it after the archives are uploaded. It must expose only the intended
command, download from the package's own tag (never `releases/latest`), verify
the recorded checksum, and refuse unsupported OS/CPU/floor combinations clearly
rather than compiling. Arguments and exit status pass through. Prefer
[npm trusted publishing](https://docs.npmjs.com/trusted-publishers/); if the
first publication of a package needs a token, scope it to that one step.

## PyPI

One wheel per target carrying the executable, license, source link, and
third-party notices; no source distribution; no compiler or runtime download at
install time. The binary's production is ruling 1 below. `dist` lists PyPI only
as a future installer, which is why the draft chose maturin `bindings = "bin"`.

- **manylinux.** Mark a wheel `manylinux_2_35` only after auditing the actual
  executable. `claudine` links `libasound.so.2`, which manylinux does not
  permit as an external dependency; test this before promising `uv` for it, and
  if compliance needs bundling or a native-audio change, leave its `uv` entry
  disabled and report the blocker. That does not block other packages.
- **Size.** PyPI's default per-file limit is 100 MB (compressed wheel) and 10 GB
  per project. Record wheel sizes; a wheel over the limit stays pending until a
  limit increase is granted.
- **Credentials.** [PyPI trusted publishing](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/)
  with a pending publisher per new project, bound to the real workflow.

## crates.io, if selected

Starting with `bh` and `bf`, per `2026-10-03-binary-releases`: versioned path
dependencies, descriptions, moving test infrastructure out of normal
dependencies, and moving out-of-crate embeds inside. That inventory is a month
old; recompute it for the selected CLIs' dependency set. crates.io publishes
source, so each supporting library needs its own approval and must publish
before its consumers.

- Recheck name availability right before first publication (the earlier check
  is a month old); a collision blocks that crate and its consumers. No
  placeholder publishes, no automatic renames.
- `cargo package` must build the extracted crate without neighboring workspace
  files; dry-run before every live publish.
- The workspace sets `publish = false` and `git_only = true`, and release-plz
  cannot publish in git-only mode. Enable publication only through reviewed
  per-package overrides for the approved set, and enforce approval before
  release-plz writes to the registry.
- Each crate's first publish is a manual, confirmed step. Publishing is
  permanent.

## Partial publication and retries

GitHub, npm, PyPI, and crates.io have no shared transaction. Keep the generated
packages and checksums in the existing build bundle; on retry, recheck approval
and publish only what is missing. An existing upload counts only when its bytes
match the bundle; never overwrite, delete, or downgrade, and fix a bad release
with a new version. Publishing credentials reach only the publisher jobs.
Upload success and verified installation are recorded separately.

## Phases and acceptance

1. **Phase 1:** resolve the rulings, confirm the live `bh` chain, add
   channel-specific validation and dry-run packaging.
2. **Phase 2:** npm — prove `bh`, then `bf`, from the live registry.
3. **Phase 3:** PyPI — same order; `claudine` waits on its manylinux check.
4. **Phase 4:** crates.io, only if selected.

Acceptance: focused tests for scoped/normalized names, unapproved packages,
version mismatches, revocation, conflicting existing uploads, and partial
retries; and, for every advertised target, an isolated exact-version install
through npm or `uv tool install` that runs the command, plus a clear refusal on
an unsupported platform. Update `docs/distribution.md`, `docs/releases.md`, and
the rust-devops skill alongside the code.

## Open Questions

### 1. Should PyPI reuse release binaries or build separately with maturin?

**Ruled 2026-11-12 (`pypi-wheel-source`):** Wrap the verified, checksummed release binaries in standard wheels; no separate maturin build. This supersedes the draft's maturin `bindings = "bin"` choice.

maturin's [`bin` mode](https://www.maturin.rs/bindings#bin) recompiles, producing
bytes different from the binary already inspected and checksummed on GitHub.

| Option | Pros | Cons |
|---|---|---|
| Wrap the verified release binaries in standard wheels | One binary per target; existing provenance applies | A small wheel-packaging helper to maintain |
| maturin `bindings = "bin"` (the draft's choice) | Established tooling | Second build per target needing its own checksums, provenance, and native-library checks |

### 2. Is crates.io publication part of this implementation?

**Ruled 2026-11-12 (`crates-io-deferred`):** Deferred. crates.io publication is out of this implementation and `install` stays disabled; `cargo binstall --git` serves Rust users meanwhile.

The draft's own question: it is the costliest of the three, and `cargo binstall
--git` already serves Rust users.

| Option | Pros | Cons |
|---|---|---|
| Defer; leave `install` disabled | Keeps the change on binary channels; keeps `git_only` | No `cargo install` or registry binstall; names stay unreserved |
| Only `bh`, `bf`, and their libraries | Smallest proof of source install | Permanent library uploads and release-plz changes |
