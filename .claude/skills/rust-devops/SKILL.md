---
name: rust-devops
description: |
  Use for Rust CI/CD and release engineering: GitHub Actions, affected-package
  scope, pre-push evidence, release-plz, package distribution, compiler caches,
  build storage, or programmatic Git through git2/libgit2 and gitoxide/gix.
  In rusty-biscuit, load this before changing CI scope, local-validation reuse,
  release automation, or repository-wide Rust build caching.
---
# Rust DevOps

This skill covers CI orchestration, releases, distribution, build performance,
and Git integration for Rust projects. In rusty-biscuit, repository policy and
measured results override generic ecosystem guidance.

## Choose the owning surface

| Work | Read first |
|---|---|
| CI scope, pre-push behavior, local evidence, GitHub Actions, release-plz | [CI/CD and releases](./ci-cd.md) |
| Whether a CI run or cell is worth adding, and how long a run will take | [CI cost](./ci-duration.md) |
| The CI planner (`ci-planner`): how hosted jobs install it, its pin, published-selection reuse, recovery | [CI/CD and releases](./ci-cd.md#affected-scope), then `ci-planner/docs/operations.md` |
| Windows/WSL2 failure reports: the reporter workflow, its App and state branch, rollout, replay, resume | `docs/cicd/os-failure-reports.md` (runbook), then `evidence-client/docs/failure-reports.md` (rules and delivery protocol) |
| Bumping or reading the version of a CI document (plan, receipts, manifests, results, baseline, environment table) | `docs/cicd/schema-versions.md` — the one changelog, its bump rules, and every mirror that must move together |
| How release-plz itself works, and how to configure its workflow | `docs/cicd/release-plz-ci.md` (tool-level, repository-neutral) |
| rusty-biscuit's binary distribution (approval, ledger, recovery, tap, npm and PyPI) | `docs/distribution.md`, then [Distribution contract](#distribution-contract-rusty-biscuit) below |
| Distribution channels and installers in general | [Deployment platforms](./deployment-platforms.md) (research snapshot) |
| Compiler caching and build storage | [kache](./kache.md), then `docs/kache-strategy.md` for rusty-biscuit |
| Embedded Git implementation | [git2](./git2.md) or [gitoxide](./gitoxide.md), according to the decision below |

The supporting deployment and Git-library pages are dated research snapshots,
not dependency pins or authorization to publish. Verify current versions and
external service requirements against primary sources before adopting them.

## Deployment

Rust can ship native binaries without a language runtime, but native libraries,
target triples, signing, and installer conventions still determine portability.
Choose one canonical artifact source, then make package-manager manifests thin
projections of those immutable artifacts.

For rusty-biscuit, release-plz owns versioning, changelogs, tags, and GitHub
releases. Crates.io publication remains disabled; do not add a registry or
installer merely because the deployment survey lists it.

### Distribution contract (rusty-biscuit)

`docs/distribution.md` is the current record; read it before changing anything
below. Only `evidence-client-cli` and `ci-planner-cli` are approved (Release
assets alone), and no channel is live yet: the ledger's `verified` list is empty.

- **Workflow.** `.github/workflows/distribute-binaries.yml` attaches assets to
  a Release release-plz already published; it never creates or edits a
  Release or moves a tag. Modes: `release: published`, `workflow_dispatch`
  `recover` (`tag`, optional `bundle-run-id`), and `verify` (publishes
  nothing). Every decision lives in `scripts/ci/distribution.py` (exit 0/1/2/3:
  done, refused, invalid, pending setup); the build, installer, tap, and
  verification helpers are in `scripts/distribution/`.
- **Authorities.** `docs/deployment.yaml` approves (tagged *and* current
  copies); the publishable channels are `brew`, `binstall`, `npm`, and `uv`
  (PyPI).
  `.github/distribution/rollout.json` is the rollout ledger: nothing but
  `biscuit-hash-cli` is distributed until it holds a verified `bh` entry with
  every channel `pass` (so `bh` ships both `brew` and `binstall`), tied to a
  successful run; `disabled`/`unchanged` entries are records, not the first
  chain. Entries are evidence, never approvals. `evidence-client-cli` and
  `ci-planner-cli` are the exemptions (`ASSETS_ONLY`): each ships GitHub
  Release assets only, so it may enable no channel, carries no binstall
  metadata, and needs no `bh` entry. CI installs each through a committed pin;
  the planner's (`.github/ci/ci-planner-pin.json`) waits on its first release.
- **Publication proof.** Preflight records a tagged `publication_proof`,
  gathered afresh and compared again before any upload:
  `r2-authorization` (the client's read-only `release distribution-proof`;
  every new release), `legacy-proposal` (a merged App proposal; `recover` mode only),
  or `client-bootstrap` (only `evidence-client-cli-v0.1.0`, from the
  bootstrap certificate plus GitHub's run, job, artifact, and Release-author
  facts). A Release body is never read as proof.
- **Registries.** `npm-publish` (environment `npm`) and `pypi-publish`
  (environment `pypi`) are the only jobs with `id-token: write`; both run
  after `upload` and every `install`, in `release`/`recover` runs only, and
  are independent of each other. `scripts/distribution/registry_publish.py`
  plans, writes, and reconciles by full-byte comparison (never overwrites;
  PyPI storage overrides live in its reviewed `PYPI_STORAGE_LIMITS`);
  `verify_registry_install.py npm|uv` is the credential-free install check
  (`npm-install`/`pypi-install` public, `*-fixture-install` in `verify`).
  npm bootstraps a new project with `NPM_FIRST_PUBLISH_TOKEN`, then trusted
  publishing; PyPI uses a pending publisher and has no token. Receipts
  (`distribution-{npm,pypi}-publication`, `-install-<target>`), statuses,
  bundle-reuse recovery, and the `bh` then `bf` rollout order are in
  `docs/distribution.md` ("Publishing to npm", "Publishing to PyPI",
  "Registry rollout", "When a registry publication fails").
  `claudine-cli` stays off `uv` (its ALSA link fails the manylinux audit).
- **Pins.** `dist-workspace.toml` (dist 0.34.0, glibc 2.35 floor, opts no
  package in), `.github/distribution/build-images.json` (digest-pinned Ubuntu
  22.04, macOS 15.0, runners), `about.toml` (third-party notices).
- **Invariants.** Four targets (macOS and Linux GNU, arm64 and x86_64),
  plus an x86_64 MSVC ZIP for `evidence-client-cli` alone
  (`PACKAGE_TARGETS`); one
  command per archive; uploads never replace bytes (fix with a new version);
  the Homebrew formula never downgrades or takes a prerelease; only `upload`
  writes, only `homebrew-tap` sees `HOMEBREW_TAP_TOKEN`. A channel result is
  `pass` only when the job that installs through it succeeded on every target
  (`smoke`, `install`, `brew-install`, `binstall`, and for `registries.*`
  `npm-install`/`pypi-install` with public, native receipts); publishing is
  never installation proof.
- **Checks.** `just distribution-test` (CI's `distribution` companion suite
  of `repo-deps`), `just distribution-check` (adds the `distribution_*` Rust
  workflow contracts), `just distribution-verify OUT --artifacts DIR`
  (runtime acceptance, never builds; pending evidence is never a pass).

## Build Caching

Treat caching as a measured storage-and-filesystem decision, not a default Rust
optimization. Compare total wall time and storage amplification against a
no-cache control, including restore/save overhead and immutable CI cache
behavior.

Rusty-biscuit tracks no `RUSTC_WRAPPER` and CI explicitly clears it. Kache is a
host opt-in only where `just kache-status` proves clone-capable storage between
the store and that checkout's `target/`. The filesystem decides, never the OS:
APFS, reflink-capable Linux filesystems, and Windows ReFS qualify; ext4
(including WSL's) and NTFS do not. Never mix wrapped and unwrapped builds in
one `target/`.

Use `just sweep [host|all]` to prune Cargo build artifacts and
`just sweep-status [host|all]` to see projected free space, cleanup savings, and the schedule.
Omit the host to run locally, pass an SSH destination, or use `all` for this
machine and configured `BUILD_*` destinations. `just sweep` waits for running
builds and says which; a scheduled sweep defers instead. `cargo-sweep` 0.8
cleans nothing in Cargo 1.100's target layout, so run `scripts/test-sweep.py`
before advancing the toolchain pin. A sweep covers every live
worktree of the repository (primary first) unless roots are named
(`bash scripts/sweep.sh [--dry-run] ROOT...`); a remote host runs the caller's
sweep scripts against its own checkout. Use `just install-sweep` from any
worktree to register the local scheduler; it anchors in the primary checkout
and refuses when the primary's scripts are older. See `docs/kache-strategy.md`
for the cleanup policies, preview output, and schedule repair.

## Git Interaction

Programmatic Git goes through a library, in-process. Shelling out to `git`
from Rust is the exception, not the default: every process costs ~5 ms on
macOS and ~47 ms on Windows (measured 2026-10-05), its output is text to
parse, and its behavior moves with the installed Git version.

- **Default to `gix`** for anything a program reads or writes: refs, config,
  remotes, objects, status, diffs. It is pure Rust, honors Git's trust model
  and `GIT_CONFIG_*` environment, and is already in the build through
  `sniff` and `worktree`.
- **Use `git2`** only where `gix` has no API yet (`sniff` keeps it for fixture
  writes such as checkout and worktree creation).
- **Use the CLI only for non-programmatic interactions**: an operation done on
  the user's behalf exactly as they would do it, where their Git setup is the
  contract (a signed commit with their hooks, credential helpers and
  prompts, a fetch or push over their SSH or HTTPS configuration). Keep each
  such call behind one boundary and say why it is there.
- Shell scripts and Git hooks have no library; the CLI is simply their
  interface, and this rule does not apply to them.
- A library read that replaces a CLI read gets a parity test against that
  command (`worktree`'s `git_metadata` tests are the model).
