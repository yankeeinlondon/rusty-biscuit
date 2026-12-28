# Distributing prebuilt binaries

This page explains how Rusty Biscuit turns a released command-line package into prebuilt binaries
that people can install without a Rust toolchain: what is built, which systems it supports, how
users will install it, and how a maintainer approves, watches, and recovers a distribution. It
also covers the rollout ledger that controls which packages may be distributed, the credentials the
automation needs, and the checks you can run before changing any of it.

Distribution starts where [releasing a version](releases.md) ends. Releasing creates a Git tag and
a GitHub **Release** page (the page on GitHub that shows a version's notes and downloadable
files). Distribution then builds that tagged source for four platforms (five for the evidence
client) and attaches the results to
the Release that already exists. It never creates, edits, or deletes a Release and never moves a
tag.

> **Current state.** The automation is in place, but **no channel is live**. Only
> `evidence-client-cli` and `ci-planner-cli` are approved in [`docs/deployment.yaml`](deployment.yaml),
> for GitHub Release assets alone. The evidence client's first release has not been bootstrapped yet
> (see [Bootstrapping the evidence client](#bootstrapping-the-evidence-client)), and the planner has
> not been released. Every other entry is
> disabled, and the first live
> release (a `bh` release proving the whole chain) has not happened yet; `biscuit-hash-cli` must
> also become eligible for release first (see
> [the four-package restriction](releases.md#the-temporary-four-package-restriction)). Every
> installation route below is therefore **planned**. The commands show the syntax that the automation tests; do not
> advertise them until the [rollout ledger](#7-the-rollout-ledger) records a verified release.
> Publishing to the two package registries, npm and PyPI (the `uv` channel), is implemented the
> same way: the workflow can publish an approved package to either, but no package enables `npm` or
> `uv`, and the ledger's `verified` list is empty, so nothing has been published to either registry.
> Every registry name on this page (such as `@yankeeinlondon/biscuit-hash-cli`) is an example of
> the name the rollout will use, not a package you can install today. A route becomes live only
> when a reviewed change adds a verified ledger entry recording it (see
> [The initial registry rollout](#the-initial-registry-rollout)).

## 1. What gets distributed

Ten packages can ship a binary. A **package** is a Rust project with its own `Cargo.toml`, name,
and version; the **command** is the program a user types. They are usually named differently:

| Package (Cargo name)  | Command    |
| --------------------- | ---------- |
| `biscuit-hash-cli`    | `bh`       |
| `biscuit-file-cli`    | `bf`       |
| `tree-hugger-cli`     | `hug`      |
| `git-wt-cli`          | `wt`       |
| `sniff-detection-cli` | `sniff`    |
| `darkmatter-cli`      | `md`       |
| `darkmatter-lsp`      | `dmls`     |
| `claudine-cli`        | `claudine` |
| `evidence-client-cli` | `evidence-client` |
| `ci-planner-cli`      | `ci-planner` |

`evidence-client-cli` and `ci-planner-cli` are different from the others: they ship **GitHub
Release assets only**. Neither can ever enable a package-manager channel (Homebrew,
cargo-binstall, npm, or PyPI), neither `Cargo.toml` carries a `[package.metadata.binstall]` table,
and neither waits for the `bh` rollout (see [The rollout ledger](#7-the-rollout-ledger)). CI
downloads each from its Release through a committed pin, so neither may depend on a channel that
is proven later. For the planner, the pin's generator and checker (`scripts/ci/ci_planner_pin.py`)
and the setup action that installs from it (`.github/actions/setup-ci-planner`) are built; the pin
itself, `.github/ci/ci-planner-pin.json`, is **planned**, because it is generated from a published
release and the planner has none yet. Until the first release is published and its pin committed,
the setup action fails on the missing pin, so hosted planning fails at install. Both are also in the release allowlist (`release-plz.toml` and
`APPROVED_RELEASE_SET` in `scripts/ci/release_path.py`), so a release can produce the assets a
pin names. The planner ships the four default targets only, with no Windows asset: native Windows
builds it from source, and WSL2 uses the x86_64 Linux archive. Its first release is an ordinary
release from `main`; see
[Installing the planner in CI](../ci-planner/docs/installation.md) for the pin and setup action.

This list says what *can* ship, not what is approved; approval is a separate decision (see
[Approving a package](#6-approving-a-package)). Libraries and the home-automation integrations are
never distributed by this path (the integrations have their own archives; see
[Integration archives](releases.md#7-integration-archives)).

Each package is versioned and tagged on its own. A tag is always `{package}-v{version}`, and each
archive ships exactly one command. For example, `biscuit-hash-cli` version `0.3.1` is tagged
`biscuit-hash-cli-v0.3.1`, and its archives contain only `bh`, never other binaries the package
might build for testing.

## 2. Supported platforms

Every distributed package is built for the four targets below. A **target** names a CPU and
operating system in Rust's spelling. `evidence-client-cli` alone adds a fifth,
`x86_64-pc-windows-msvc` (64-bit Windows), shipped as a `.zip` archive instead of `.tar.xz`, so that
Windows CI hosts can download it:

| Target                      | Runs on                                          | Minimum                |
| --------------------------- | ------------------------------------------------ | ---------------------- |
| `aarch64-apple-darwin`      | Apple silicon Macs                               | macOS 15.0             |
| `x86_64-apple-darwin`       | Intel Macs                                       | macOS 15.0             |
| `aarch64-unknown-linux-gnu` | 64-bit ARM Linux with the GNU C library (glibc)  | glibc 2.35             |
| `x86_64-unknown-linux-gnu`  | 64-bit Intel/AMD Linux with glibc                | glibc 2.35             |
| `x86_64-pc-windows-msvc`    | 64-bit Windows (`evidence-client-cli` only)      | built on Windows Server 2022; no floor is checked |

### Why these minimums

A Linux binary runs only on systems whose **glibc** (the standard C library most Linux distributions
ship) is at least as new as the one it was built against. The Linux builds therefore run inside an
Ubuntu 22.04 container image (glibc 2.35), pinned by its exact digest so the floor cannot drift when
GitHub retires a runner image. glibc is not bundled into the binary: it runs against the host's own,
patched glibc. The macOS floor is the deployment target recorded in
[`build-images.json`](../.github/distribution/build-images.json) (`15.0`).

| Supported (examples)                 | Not supported                                   |
| ------------------------------------ | ----------------------------------------------- |
| Ubuntu 22.04 and 24.04               | RHEL 9 (glibc 2.34)                             |
| Debian 12 and 13                     | Amazon Linux 2023 (glibc 2.34)                  |
| Current Fedora                       | Any musl-based distribution, such as Alpine     |
| WSL2's default Ubuntu                | macOS 14 and older                              |

On an unsupported system the shell installer refuses **before** it downloads or writes anything and
reports the required and found versions:

```text
ERROR: biscuit-hash-cli 0.3.1 cannot be installed: requires glibc 2.35 or newer; found glibc 2.34
Supported platforms: Linux aarch64/x86_64 with glibc 2.35+, macOS arm64/x86_64 15.0+
```

The Homebrew formula carries the same two floors and refuses at install time. The npm package's
command wrapper does the same: on any host outside the four targets, on macOS older than 15.0, or
on Linux without glibc 2.35 or newer (musl included), it names the host and the supported set and
stops before it downloads an archive.

The PyPI wheels carry the floors in their platform tags (a wheel's **platform tag** is the part of
its filename that says which systems it runs on): `macosx_15_0_arm64` and `macosx_15_0_x86_64`
mean macOS 15.0 or newer, and `manylinux_2_35_aarch64` and `manylinux_2_35_x86_64` mean Linux with
glibc 2.35 or newer. uv installs a wheel only on a host its tag matches, and the release ships no
source distribution to build instead, so on any other host the install stops with uv's "no
matching wheel" message and writes nothing.

### WSL2 and Windows

WSL2 (the Windows Subsystem for Linux) runs a real Linux distribution, so it uses the Linux
archive for its CPU; there is no separate WSL2 build.

The evidence client's x86_64 Windows ZIP is built natively on the `windows-2022` runner that
[`build-images.json`](../.github/distribution/build-images.json) names for
`x86_64-pc-windows-msvc`. The shell installer never covers Windows, so after upload the Windows
`install` job downloads the published `.zip` instead, requires it to be byte-identical to the one
built, unpacks it, and runs `evidence-client.exe --version` and `--help`.

**dist on the Windows runner.** The Windows build needs `dist` itself on that runner, so
`build-images.json` records `dist.sha256` for `x86_64-pc-windows-msvc` beside the four macOS and
Linux hosts: the SHA-256 of the upstream `cargo-dist-x86_64-pc-windows-msvc.zip` asset for the
pinned version. **Set up distribution tools** refuses any host with no recorded digest
(`distribution tools setup pending: ... pins no dist SHA-256 for <host>`) rather than downloading
an unpinned `dist`, so when the dist version changes, record every host's new digest with it:

```json
"x86_64-pc-windows-msvc": "<64 lowercase hex digits>"
```

Native Windows binaries for the other packages and a PowerShell installer are **planned** and not
shipped yet. musl-based Linux and Windows on ARM are out of scope.

### `claudine` needs ALSA on Linux

`claudine` plays audio, so on Linux it links ALSA's runtime library `libasound.so.2`. Most desktop
systems already have it; a minimal server or container may not. Install it with your distribution's
package manager:

```bash
# Debian 12, Ubuntu 22.04
sudo apt-get install libasound2

# Ubuntu 24.04, Debian 13 (the package was renamed)
sudo apt-get install libasound2t64

# Fedora
sudo dnf install alsa-lib
```

The Homebrew formula declares this Linux dependency itself, so `brew` users need no extra step. The
other seven commands need nothing beyond the C library.

The same dependency keeps `claudine` off PyPI: a `manylinux` wheel may link only a fixed set of
system libraries, and `libasound.so.2` is not one of them, so the wheel's linkage audit refuses the
Linux build. `claudine-cli` keeps `uv: false` in [`docs/deployment.yaml`](deployment.yaml), and a
package whose wheel audit fails is refused PyPI publication.

## 3. Installing a release (planned)

Users will have six routes. All six are **planned**: none is advertised until the
[rollout ledger](#7-the-rollout-ledger) holds a verified entry recording it, and today it holds
none. Every route is pinned to one package version, because packages are versioned
independently. Never use GitHub's `releases/latest` URL: the "latest" Release of this repository may
belong to a different package.

The URL patterns below use `<package>`, `<version>`, and `<target>` placeholders. They show the
shape of the address and are **not** runnable as written.

### Download an archive

Each Release holds one archive per target, plus a checksum file for it:

```text
https://github.com/yankeeinlondon/rusty-biscuit/releases/download/<package>-v<version>/<package>-<target>.tar.xz
https://github.com/yankeeinlondon/rusty-biscuit/releases/download/<package>-v<version>/<package>-<target>.tar.xz.sha256
```

After downloading both files into one directory, check the archive against its checksum, then
unpack it. On macOS and most Linux systems `shasum` is already installed:

```bash
shasum -a 256 -c biscuit-hash-cli-aarch64-apple-darwin.tar.xz.sha256
# biscuit-hash-cli-aarch64-apple-darwin.tar.xz: OK
tar -xJf biscuit-hash-cli-aarch64-apple-darwin.tar.xz
./biscuit-hash-cli-aarch64-apple-darwin/bh --version
```

Move the command to any directory on your `PATH`. `sha256.sum` on the same Release lists the
checksums of every archive in one file.

### Run the shell installer

The shell installer picks the right archive for the machine, checks it, and installs the command
into `$CARGO_HOME/bin` (`~/.cargo/bin` by default). It runs on macOS, Linux, and WSL2:

```text
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/yankeeinlondon/rusty-biscuit/releases/download/<package>-v<version>/<package>-installer.sh | sh
```

It refuses an unsupported system before downloading anything (see
[Supported platforms](#2-supported-platforms)).

### Homebrew

Formulas are published to the repository's own tap (a **tap** is a Git repository of Homebrew
formulas), `yankeeinlondon/homebrew-tap`. A formula is named after the command:

```bash
brew install yankeeinlondon/tap/bh
```

Homebrew always installs the newest stable version the tap holds; see
[The Homebrew tap](#9-the-homebrew-tap) for when the formula changes.

### cargo-binstall

[cargo-binstall](https://github.com/cargo-bins/cargo-binstall) downloads a prebuilt binary instead
of compiling. It installs by package name, not command name, and needs no crates.io entry because
each package's `Cargo.toml` tells it where the Release archives are. Compiling from source as a
fallback is disabled: if no archive matches, binstall fails rather than starting a long build.

There are two routes, and they resolve the version differently:

1. **Whatever version the default branch declares.** Binstall clones the repository's default
   branch and installs the version in that package's `Cargo.toml`. You cannot choose a tag this
   way, and passing `--version` does not change which manifest is read:

   ```bash
   cargo binstall --git https://github.com/yankeeinlondon/rusty-biscuit biscuit-hash-cli
   ```

2. **An exact released version.** Check out the release tag and point binstall at that package's
   manifest:

   ```text
   git clone --depth 1 --branch <package>-v<version> https://github.com/yankeeinlondon/rusty-biscuit
   cargo binstall --manifest-path rusty-biscuit/<package-dir>/Cargo.toml <package>
   ```

   For `bh`, `<package-dir>` is `biscuit-hash/cli`.

The distribution workflow tests the exact-tag route against every release that enables binstall.

### npm

For a package whose `npm` channel is on, the workflow publishes an npm package to the public
registry under the name [`docs/deployment.yaml`](deployment.yaml) gives it. Install an exact
version globally:

```text
npm install -g @yankeeinlondon/biscuit-hash-cli@<version>
```

The npm package holds no binary. It installs a small Node.js wrapper for the one command, which
downloads this version's archive for the host from the GitHub Release (during installation, or the
first time the command runs if install scripts were skipped), checks its SHA-256 before unpacking
it, and then runs the command. It supports the same four targets as the archives: macOS 15+ on
arm64 and x86_64, and Linux with glibc 2.35+ on arm64 and x86_64. Any other host is refused with a
clear message before anything is downloaded (see [Supported platforms](#2-supported-platforms)).

Always name the version: a package's `latest` npm tag is only moved forward, so an older release
published later never becomes the default (see [Publishing to npm](#publishing-to-npm)).

### uv (PyPI)

For a package whose `uv` channel is on, the workflow publishes the command to
[PyPI](https://pypi.org), the Python Package Index, under the project name
[`docs/deployment.yaml`](deployment.yaml) gives it. [uv](https://docs.astral.sh/uv/) is a Python
package manager whose `uv tool install` puts a package's commands on your `PATH`, each in its own
isolated environment. Install an exact version:

```text
uv tool install biscuit-hash-cli==<version>
```

What PyPI holds is four **wheels**, one per target. A wheel is Python's prebuilt package format: a
ZIP file that is installed by unpacking, with nothing compiled on your machine. These wheels contain
no Python code; each one carries the command from the same version's Release archive, byte for
byte, plus its license, third-party notices, and `SOURCE.txt`. For `biscuit-hash-cli` 0.3.1 they
are:

```text
biscuit_hash_cli-0.3.1-py3-none-macosx_15_0_arm64.whl
biscuit_hash_cli-0.3.1-py3-none-macosx_15_0_x86_64.whl
biscuit_hash_cli-0.3.1-py3-none-manylinux_2_35_aarch64.whl
biscuit_hash_cli-0.3.1-py3-none-manylinux_2_35_x86_64.whl
```

No source distribution is published, so uv can never fall back to compiling the package. A host
outside the four targets, macOS older than 15.0, or Linux without glibc 2.35 or newer gets uv's
"no matching wheel" refusal (see [Supported platforms](#2-supported-platforms)).

## 4. What a Release contains

After a complete distribution, a package's Release holds these files (GitHub calls them
**assets**):

| Asset                                   | What it is                                                                                    |
| --------------------------------------- | --------------------------------------------------------------------------------------------- |
| `<package>-<target>.tar.xz` (four)      | The archive for one target                                                                    |
| `<package>-<target>.tar.xz.sha256`      | That archive's SHA-256 checksum                                                               |
| `evidence-client-cli-x86_64-pc-windows-msvc.zip` and its `.zip.sha256` | The evidence client's Windows archive and checksum (that package only) |
| `sha256.sum`                            | The checksums of every archive                                                                |
| `<package>-installer.sh`                | The shell installer, including the platform check                                             |
| `<formula>.rb`                          | The Homebrew formula, only when the package's `brew` channel is on                            |
| `distribution-provenance.json`          | What was built and from what: package, command, version, tag, commit, targets, Rust toolchain, `dist` version, build images, and every asset's size and checksum |

`distribution-provenance.json` is always uploaded **last**, so its presence means the set is
complete.

Each archive unpacks into one directory named `<package>-<target>/` holding:

- the one command (for example `bh`);
- `LICENSE`, the project license (AGPL-3.0-only);
- `README.md`, the package's README;
- `SOURCE.txt`, which links the exact tagged source and commit;
- `THIRD-PARTY-NOTICES.md`, the licenses of the bundled dependencies;
- `CHANGELOG.md`, only when the package directory has a release changelog (today only
  `sniff-detection-cli` does). Nothing else is accepted: any other file fails the archive checks.

The Windows `.zip` holds the same files with no enclosing directory, and the command is
`evidence-client.exe`. Its checks are stricter, because a ZIP can carry paths a `.tar.xz` cannot:
a member with an absolute path, a backslash, or a `..` or `.` component, a directory, symbolic
link, nested or duplicate member, an encrypted or unusually compressed member, or a second
executable fails the archive, as does an executable that is not a 64-bit x86_64 Windows console
program.

```text
biscuit-hash-cli 0.3.1 (bh)
License: AGPL-3.0-only, see LICENSE; third-party notices are in THIRD-PARTY-NOTICES.md.
Source: https://github.com/yankeeinlondon/rusty-biscuit/tree/biscuit-hash-cli-v0.3.1/biscuit-hash/cli
Commit: https://github.com/yankeeinlondon/rusty-biscuit/commit/<commit>
```

The third-party notices are generated by `cargo-about` from [`about.toml`](../about.toml).

## 5. How a distribution run works

GitHub Actions runs repository automation as **workflows**. One execution of a workflow is a
**run**, made of **jobs** that each run on a fresh machine (a **runner**). A run keeps files for
later jobs and for people to download as **artifacts**.

Distribution is the **Distribute binaries** workflow
([`distribute-binaries.yml`](../.github/workflows/distribute-binaries.yml)). It starts by itself when
a Release is published, and every decision it makes comes from
[`scripts/ci/distribution.py`](../scripts/ci/distribution.py).

```mermaid
flowchart TD
    R["release-plz publishes the Release<br/>(tag + notes, no binaries yet)"] --> BC
    BC["Bootstrap certificate<br/>evidence-client-cli-v0.1.0 only; skipped for every other tag"] --> P
    P["Preflight<br/>approval, tag, publication proof, rollout ledger"] -->|not approved| N["Ignored: notice only,<br/>nothing built"]
    P -->|setup missing or check fails| F["Run fails with the reason"]
    P -->|selected| B["Prepare + Build (each target)<br/>each target on its own platform"]
    B --> K["Package<br/>installer, formula, checksums, provenance;<br/>keeps the build bundle"]
    K --> S["Smoke (each target)<br/>run each archive on its platform"]
    S --> U["Upload<br/>recheck, then attach missing assets"]
    U --> I["Install (each target)<br/>published installer, or the Windows archive"]
    U --> BI["Binstall x4<br/>only when the channel is on"]
    I --> T["Homebrew tap<br/>only when the formula changes"]
    T -->|tap now holds this version| BR["Homebrew install x4<br/>brew install from the tap on every target"]
    I --> NP["npm publish<br/>only when the npm channel is on"]
    NP -->|receipt complete| NI["npm install x4<br/>exact version from the public registry"]
    I --> PP["PyPI publish<br/>only when the uv channel is on"]
    PP -->|receipt complete| PI["PyPI install x4<br/>exact version with uv, wheels only"]
    I --> C["Rollout candidate<br/>proposed ledger entry"]
    BI --> C
    T --> C
    BR --> C
    NP --> C
    NI --> C
    PP --> C
    PI --> C
    C -->|reviewed pull request| L["verified entry in rollout.json"]
```

The npm and PyPI branches are independent: a failure in one never stops the other, the Release
assets, or Homebrew, and each keeps its own receipts. A `verify` run (see
[A verification build](#a-verification-build)) stops after `smoke`; with an `npm` or `uv`
destination it also runs `npm-fixture-install` or `pypi-fixture-install` on every target, and it
never reaches `upload` or anything after it.

| Job                 | What it does                                                                                                   |
| ------------------- | -------------------------------------------------------------------------------------------------------------- |
| `bootstrap-certificate` | For `evidence-client-cli-v0.1.0` alone: finds the bootstrap run and fetches its certificate (see [Bootstrapping the evidence client](#bootstrapping-the-evidence-client)); every other tag skips it |
| `preflight`         | Decides whether this Release is distributed at all, and with which channels (see below)                       |
| `prepare`           | Writes the third-party notices and asks `dist` for its build plan, once for all targets                      |
| `build` (×4 or ×5)  | Builds, inspects, and smoke-tests one target: macOS and Windows on their own runners, Linux inside the pinned Ubuntu 22.04 image |
| `package`           | Generates the installer, formula, and checksum files, records provenance, and keeps the **build bundle**      |
| `smoke` (×4 or ×5)  | Runs each archive's command on its own platform (Linux in the runtime image, with no build tools)             |
| `upload`            | Rechecks everything against GitHub, then attaches the missing assets to the Release                           |
| `install` (×4 or ×5) | Downloads the published installer and installs into an isolated directory on each target; on Windows, checks the published `.zip` instead |
| `binstall` (×4)     | Installs with cargo-binstall from the exact tag, only when the `binstall` channel is on                       |
| `homebrew-tap`      | Publishes the formula, only after every `install` job passed                                                  |
| `brew-install` (×4) | Runs `brew install` from the public tap on each target and runs the installed command, only when the tap now holds this version |
| `npm-publish`       | Publishes the bundle's npm package to the public registry, only after `upload` and every `install` passed and only when the `npm` channel is on (see [Publishing to npm](#publishing-to-npm)) |
| `npm-install` (×4)  | Installs the exact version from the public npm registry on each target and checks the installed command, only after a complete publication |
| `npm-fixture-install` (×4) | `verify` runs only: installs the bundle's npm package with real npm on each target, without publishing (see [A verification build](#a-verification-build)) |
| `pypi-publish`      | Uploads the bundle's missing wheels to PyPI, only after `upload` and every `install` passed and only when the `uv` channel is on (see [Publishing to PyPI](#publishing-to-pypi)) |
| `pypi-install` (×4) | Installs the exact version from PyPI with uv on each target and checks the installed command, only after a complete publication |
| `pypi-fixture-install` (×4) | `verify` runs only: installs the bundle's wheel with uv on each target from a local index, without publishing (see [A verification build](#a-verification-build)) |
| `rollout-candidate` | Writes the ledger entry this run proves, reading the npm and PyPI receipts when those channels are on          |

Building uses [`dist`](https://github.com/axodotdev/cargo-dist) (cargo-dist), pinned in
`build-images.json`. Its base settings live in [`dist-workspace.toml`](../dist-workspace.toml),
which opts no package in: the run adds the one selected package's settings to a temporary copy of the
tagged source, so the repository never carries a second approval.

### What preflight checks

Preflight selects a Release only when all of these hold; an unapproved package is **ignored** (the
run succeeds with a notice and builds nothing), and any other failure stops the run with a located
message:

- the tag names one of the [nine packages](#1-what-gets-distributed) and is in this repository;
- the package is approved in both the tagged and the current `docs/deployment.yaml`;
- the package's `Cargo.toml` version equals the tag's version, and the checkout is the tag's commit;
- the Release exists and is published, not a draft;
- a **publication proof** (below) shows the Release was published through a reviewed path, at the
  tag's commit;
- for any package other than `biscuit-hash-cli`, `evidence-client-cli`, and `ci-planner-cli`, the
  [rollout ledger](#7-the-rollout-ledger) holds a verified `biscuit-hash-cli` entry that records
  every channel as `pass`.

Preflight does **not** apply the ledger's registry rules (see
[Registry rollout](#registry-rollout)). The npm and PyPI publishers apply them at write time, so a
missing registry prerequisite stops only that registry's publication, never the Release assets,
Homebrew, binstall, or the other registry.

### The publication proof

Preflight records which proof it accepted as `publication_proof` in its selection, with a `kind`
naming one of three variants. `upload` gathers the proof again, exactly as preflight did,
immediately before it writes, and uploads nothing if it is not the same proof. Nothing is ever read
from the Release's notes (its body): text there claiming an authorization is ignored, and a Release
with no other proof is refused.

| `kind` | When it applies | What is checked |
| --- | --- | --- |
| `r2-authorization` | every newly published Release | the read-only `evidence-client release distribution-proof --tag TAG` reports `proven`: the tag's immutable release manifest exists and validates, its authorized head is the tag's commit, and this Release (same Release id) is published; see [the evidence client's release guide](../evidence-client/docs/release.md) |
| `legacy-proposal` | `recover` runs only, for a Release published before the evidence client existed | the tag's commit is the final commit of a merged release proposal opened by the release App, checked as the old release path did |
| `client-bootstrap` | `evidence-client-cli-v0.1.0` only, the client's own first release, which cannot be authorized by a client that does not exist yet | a bootstrap certificate (below), checked against GitHub's own record of the run that produced it |

For example, a `release: published` run for `git-wt-cli-v0.2.0` whose client lookup finds no
record fails with `no evidence-client authorization records a published Release at <commit>`; a
valid merged release proposal does not help, because that variant applies only to `recover` runs.
When the client is not available to the run, preflight reports setup pending (exit status 3)
naming `--evidence-client`.

**The bootstrap certificate.** The bootstrap workflow (next section) stores a
`client_bootstrap_certificate` JSON document as its `client-bootstrap-certificate` artifact before
it writes the tag. The distribution run's `bootstrap-certificate` job, which runs for
`evidence-client-cli-v0.1.0` and no other tag, finds that run in GitHub's list of bootstrap
workflow runs at the tag's commit and downloads the certificate from it; preflight and upload pass
it as `--bootstrap-certificate`. Preflight accepts it only when all of these hold:

- the certificate is version 1, has exactly the expected fields, names this repository and the tag
  `evidence-client-cli-v0.1.0`, a source commit, a run id and attempt, the release App, the old
  verifier's plan digest, selected cell ids, and the `refs/notes/` refs it read, each spelled
  `<ref>@<commit>`, and the SHA-256 of each archive it built;
- GitHub reports that run attempt as a `workflow_dispatch` of the bootstrap workflow on `main`, in
  this repository, at the source commit, with the jobs `Verify bootstrap evidence` and
  `Publish bootstrap release` both successful, and the certificate artifact still stored;
- the tag points at the source commit, and both the certificate and GitHub name the release App
  (`RELEASE_APP_BOT_LOGIN`) as the Release's author.

At upload, every archive the certificate names must have exactly the digest it records.

### Fresh authorization before every write

A run can take an hour, and `main` can change while it runs: someone may revoke a package's
approval or turn a channel off. So no job writes anything outside GitHub Actions on the strength of
the preflight snapshot alone. Immediately before a write, the writing job fetches canonical `main`
(`refs/heads/main` of `https://github.com/yankeeinlondon/rusty-biscuit`) into its `current`
checkout and reloads `docs/deployment.yaml` (checked against `main`'s own Cargo workspace) and,
where it needs it, the rollout ledger from that revision. What it then rechecks depends on the
write:

| Write | When the fresh read happens | What is rechecked |
| ----- | --------------------------- | ----------------- |
| Release assets (`upload`) | once before anything, then again before **each** missing asset | the package is still approved and every selected channel still has the name preflight selected; the Release, tag commit, and publication proof are rechecked once, before the first asset |
| Homebrew tap commit (`homebrew-tap`) | immediately before the commit | approval and the `brew` formula name |
| npm publication (`npm-publish`) | before planning, and again immediately before the write | approval and the `npm` name; a stable version and Release; the Release, tag commit, and publication proof; and the [registry rollout](#registry-rollout) against `main`'s ledger, with every supporting run confirmed through GitHub |
| PyPI upload (`pypi-publish`) | before reading PyPI, and again as the last step before the upload action | the same checks for the `uv` name; one call of the upload action is one write, covering every wheel it uploads |

A revocation therefore stops the **next** write. Anything already written is left as it is:
uploaded assets stay on the Release, and nothing is deleted to "undo" a partial run.

### Bootstrapping the evidence client

`evidence-client-cli-v0.1.0` is the one release the evidence client cannot authorize, because the
client is what it releases. It is published once, by hand, through
[`evidence-client-bootstrap.yml`](../.github/workflows/evidence-client-bootstrap.yml), which proves
it from the Git-note evidence that is authoritative until the cutover to R2. This path is retired
at cutover; every later release goes through the evidence client.

```mermaid
sequenceDiagram
    participant M as Maintainer
    participant D as Distribute binaries
    participant B as Evidence client bootstrap
    participant G as GitHub
    M->>D: dispatch mode=bootstrap on main
    D->>D: build and smoke the five archives (no upload)
    M->>B: dispatch on main with bundle-run-id
    B->>B: Verify bootstrap evidence: notes, CI run, bundle
    B->>G: store client-bootstrap-certificate
    B->>G: Publish bootstrap release: tag and Release (release App)
    G->>D: release published
    D->>G: find the bootstrap run, wait for it, read the certificate
    D->>G: attach the certified archives
```

To run it, on `main` at the commit to release:

1. Make sure that commit has a successful post-merge **ci** run, that Git notes still hold its
   L1 evidence on all four environments, and that no `evidence-client-cli` tag exists.
2. Build the client before it is tagged:

   ```bash
   gh workflow run distribute-binaries.yml --ref main -f mode=bootstrap
   ```

   This builds and smoke-tests all five archives into a build bundle at `main`'s tip and publishes
   nothing. Note the run's id when it succeeds.
3. Start the bootstrap with that run's id, while `main` is still at the same commit:

   ```bash
   gh workflow run evidence-client-bootstrap.yml --ref main -f bundle-run-id=1234567890
   ```

**Verify bootstrap evidence** refuses unless the evidence authority is `notes`, no
`evidence-client-cli` tag exists, and the build run is at the same commit. It resolves the
canonical planner's release plan for the client (the **frozen plan**), checks it with the Git-note
verifier (`local_evidence.py verify --cells`), proves the lint and check cells that notes do not
record from `main`'s successful post-merge **ci** run at the commit, and checks the bundle against
a fresh selection. It then writes and stores the certificate. A cell that nothing proved fails the
job and is named in the error. **Publish bootstrap release** then tags and releases the client
alone with the release App, the same per-package release-plz step every release uses, in the
protected `client-bootstrap` environment (create it under **Settings → Environments** with `main`
as its only deployment branch before the first run). Neither job runs the evidence client.

The Release event starts **Distribute binaries**, which waits for the bootstrap run to finish and
then attaches the certified archives. If any `evidence-client-cli` tag already exists, the
bootstrap refuses before writing anything; finish a stopped distribution with a `recover` run for
`evidence-client-cli-v0.1.0` instead, which uses the same certificate. Certificates and bundles
are kept for 90 days.

### Publishing to npm

This section covers what happens when a release's `npm` channel is on. The npm package's wrapper
downloads the archive from the GitHub Release, so npm is published only once the Release is
complete and installs from it: `npm-publish` starts after `upload` and every target's `install`
succeeded, and only in a production `release` or `recover` run whose selection has an `npm`
destination. It runs on a GitHub-hosted Linux runner in the `npm` environment with `id-token:
write` (see [Credentials and setup](#10-credentials-and-setup)), and publications to one npm name
queue in the group `npm-publish-<name>`; a running publication is never canceled.

The job works in four steps:

1. **Install the tools.** Node.js 24.14.0 and npm 11.21.0 are installed and checked against pinned
   SHA-256 digests before the first authorization, so nothing is installed between the final check
   and the write. The publisher refuses any npm other than 11.21.0.
2. **Plan, read-only.** `registry_publish.py npm-plan` checks the bundle against the fresh
   selection, reads the package's public registry record (the **packument**: every published
   version of the package and its dist-tags), and decides what to do:

   ```mermaid
   flowchart TD
       Q{"Does the registry list<br/>this exact version?"} -->|yes| S{"Are its bytes the bundle's?"}
       S -->|yes| RU["reuse: write nothing,<br/>move no tag"]
       S -->|no| CF["conflict: write nothing;<br/>a fix needs a new version"]
       Q -->|no| P{"Does the project exist?"}
       P -->|"no (404)"| FP["publish, route first-publish"]
       P -->|yes| TR["publish, route trusted"]
   ```

   A published version is never overwritten. A conflict still runs the publisher, which records
   it in the receipt without writing.
3. **Publish.** The publisher re-authorizes (see
   [Fresh authorization](#fresh-authorization-before-every-write)) and re-reads the packument
   immediately before the write, then runs exactly one command:

   ```text
   npm publish <verified .tgz> --ignore-scripts --access public --tag <tag> --registry https://registry.npmjs.org/
   ```

   The tag is `latest` only when the version is greater than every stable version already
   published and greater than the current `latest`. An older version that is missing (for example
   `0.3.1` published after `0.4.0`) gets `release-0.3.1` instead, so `latest` never moves
   backwards.
4. **Reconcile, read-only.** After the write, or after an error or an "already published" answer,
   the publisher reads the registry up to five times, waiting 1, 2, 4, and 8 seconds between
   reads. It reports success only when the registry serves bytes identical to the bundle's. A
   concurrent publication of the same bytes counts as reused.

Every attempt, including a failed one, keeps its receipt as the `distribution-npm-publication`
artifact (`npm-publication.json`) and prints it in the run summary. `status` is `complete`,
`partial`, `pending` (setup is missing), `conflict`, or `failed`, and each file records its size,
SHA-256, `outcome` (`uploaded`, `reused`, `missing`, or `conflict`), and the digest the registry
reported (`remote_sha256`). `route` is set once this attempt tried to write and `dist_tag` only
when it wrote, so a reused version has neither. Abbreviated:

```json
{
  "kind": "registry_publication",
  "channel": "npm",
  "status": "complete",
  "tag": "biscuit-hash-cli-v0.3.1",
  "name": "@yankeeinlondon/biscuit-hash-cli",
  "run_id": 1234567890,
  "route": "trusted",
  "dist_tag": "latest",
  "files": {
    "biscuit-hash-cli-npm-package.tgz": {
      "size": 6144,
      "sha256": "<64 hex digits>",
      "outcome": "uploaded",
      "remote_sha256": "<the same 64 hex digits>"
    }
  },
  "reason": null
}
```

The publisher exits 0 (complete), 1 (a conflict or a failed write), 2 (invalid input or a refused
check, such as a revoked approval), or 3 (pending setup); anything but 0 fails the job.

**Installing from the registry.** `npm-install` then runs on every build target, but only after a
successful `npm-publish` whose receipt is `complete`. It holds no credential and installs the way
a user would, with `scripts/distribution/verify_registry_install.py`:

- a fresh HOME, npm cache, and install prefix, an empty npm configuration, and no token or npm
  setting in the environment;
- exactly `npm install --global --prefix DIR --registry https://registry.npmjs.org/ NAME@VERSION`;
- the installed package must name the version, the prefix must expose exactly the one command, and
  its `--version` must print the version;
- the executable the wrapper unpacked must have the SHA-256 of the command in the target's release
  archive;
- the command and the wrapper must exit with the same status for an unknown option
  (`--no-such-distribution-option`).

On an unsupported host the wrapper's refusal comes before any download, so the check fails with
that message. Each target keeps a `distribution-npm-install-<target>` artifact holding a
`registry_install` receipt, written for a pass and for a failure. Abbreviated:

```json
{
  "kind": "registry_install",
  "channel": "npm",
  "mode": "public",
  "environment": "native",
  "name": "@yankeeinlondon/biscuit-hash-cli",
  "target": "aarch64-apple-darwin",
  "run_id": 1234567890,
  "result": "pass",
  "command_sha256": "<64 hex digits>",
  "reason": null,
  "transcript": [
    { "argv": ["npm", "install", "--global", "..."], "exit": 0, "stdout": "...", "stderr": "" }
  ]
}
```

`mode` is `public` for a registry install and `fixture` for a [verification build](#a-verification-build);
`command_sha256` is the installed executable's digest, and `transcript` records every command the
check ran.

**WSL2.** WSL2 uses the Linux x86_64 package, so its proof is the same verifier run on a WSL2 host
against the `x86_64-unknown-linux-gnu` artifacts, with `--environment wsl2`. With the run's
`distribution-bundle` artifact unpacked into `DIR`:

```bash
python3 scripts/distribution/verify_registry_install.py npm --bundle DIR --selection DIR/selection.json \
  --target x86_64-unknown-linux-gnu --mode public --environment wsl2 --out npm-install-wsl2.json
```

That receipt is recorded separately and never counts as one of the four native targets.

### Publishing to PyPI

This section covers what happens when a release's `uv` channel is on. The four wheels were built
and audited by `package` and are kept in the build bundle (see [The build bundle](#the-build-bundle)),
so publishing never rebuilds anything. `pypi-publish` starts after `upload` and every target's
`install` succeeded, and only in a production `release` or `recover` run whose selection has a `uv`
destination. It runs on a GitHub-hosted Linux runner in the `pypi` environment with read-only
repository access, `actions: read`, and `id-token: write`, and publications to one PyPI project
queue in the group `pypi-publish-<name>`; a running publication is never canceled.

No PyPI API token exists anywhere. The job uses PyPI's **trusted publishing**: GitHub gives the job
a short-lived **OIDC** token (OpenID Connect, a signed statement from GitHub naming the repository,
workflow, and environment the job runs in), and PyPI exchanges it for a credential that can upload
to the one project that trusts that combination, valid for minutes. See
[Credentials and setup](#10-credentials-and-setup) for the one-time PyPI configuration.

The job works in four steps:

1. **Install the tools.** The pinned distribution Python environment and the read-only evidence
   reader are set up before the first authorization, so nothing is installed between the final
   check and the upload.
2. **Plan and stage, read-only.** `registry_publish.py pypi-plan` checks the bundle's four wheels
   against the fresh selection and [authorizes](#fresh-authorization-before-every-write), including
   the [registry rollout](#registry-rollout). It then reads PyPI's JSON API for the project and for
   this exact version and downloads every wheel of this version that PyPI already holds from
   `files.pythonhosted.org`, comparing its full bytes with the bundle's:

   - a wheel with identical bytes is **reused** and never uploaded again;
   - a wheel with **different** bytes is a conflict: nothing is uploaded, and a fix needs a new
     version;
   - any file this release never builds (a source distribution, or a wheel for another platform),
     or a **yanked** expected wheel (one its owner withdrew on PyPI), refuses the release; nothing is
     uploaded beside it, and a yanked file is never replaced.

   It applies PyPI's [storage limits](#pypi-storage-limits) to the wheels still missing, copies
   only those, each checked again, into a fresh, empty directory, and authorizes once more as its
   last step. When every wheel already matches, nothing is staged and nothing is uploaded: the
   receipt is `complete`, with every file `reused`.
3. **Upload.** The pinned official action
   [`pypa/gh-action-pypi-publish`](https://github.com/pypa/gh-action-pypi-publish) v1.14.3
   (commit `7245906fb61fa33a13554f9d5fb856fe61758086`) uploads that directory and nothing else,
   with attestations on (PyPI then shows a signed statement that this workflow produced each file)
   and `skip-existing` off. The action's own success or failure does not decide the job.
4. **Reconcile, read-only.** `registry_publish.py pypi-reconcile` always runs after an attempted
   upload. It reads PyPI up to five times, waiting 1, 2, 4, and 8 seconds between reads while a
   staged wheel is missing, and compares every expected wheel's bytes again. Only byte equality
   counts: a failed action whose wheels all appeared (for example, a concurrent identical upload)
   is complete, and a "successful" action whose wheels never appeared is not.

Every attempt keeps its receipt as the `distribution-pypi-publication` artifact
(`pypi-publication.json`) and prints it in the run summary. It has the same shape and statuses as
the [npm receipt](#publishing-to-npm), with one record per wheel; `route` is `trusted` once an
upload was attempted, and `dist_tag` is always `null`. Abbreviated:

```json
{
  "kind": "registry_publication",
  "channel": "uv",
  "status": "complete",
  "tag": "biscuit-hash-cli-v0.3.1",
  "name": "biscuit-hash-cli",
  "run_id": 1234567890,
  "route": "trusted",
  "dist_tag": null,
  "files": {
    "biscuit_hash_cli-0.3.1-py3-none-macosx_15_0_arm64.whl": {
      "size": 1048576,
      "sha256": "<64 hex digits>",
      "outcome": "uploaded",
      "remote_sha256": "<the same 64 hex digits>"
    }
  },
  "reason": null
}
```

The publisher exits 0 (complete, or a planned upload), 1 (a conflict, a partial or failed upload,
or a refused registry state such as an unexpected or yanked file), 2 (invalid input or a refused
check, such as a revoked approval), or 3 (pending: a storage limit, or setup the authorization
needs); anything but 0 fails the job. PyPI's reason for refusing an upload reaches only the action's
log, so reconciliation reads the result from the registry: when the action fails and PyPI holds
none of the staged wheels, the receipt is `pending` (exit 3), because the usual causes, no matching
trusted publisher or a storage limit, are setup to complete before recovering with the same bundle.
When some staged wheels arrived it is `partial` (exit 1), and a "successful" action whose wheels
never appear is `failed`.

#### PyPI storage limits

PyPI limits how much a project may store. The publisher applies PyPI's default limits for a
personal project before it uploads anything: **100 MiB per file** and **10 GiB per project**,
counting the sizes of the files the project already holds plus only the wheels still missing. A
release over either limit uploads nothing and ends `pending`, with the measured size of each missing
wheel in the receipt's `reason`.

To publish it, request a limit increase from PyPI. Once PyPI grants it, record the granted limits
for that exact normalized project name in `PYPI_STORAGE_LIMITS` in
[`registry_publish.py`](../scripts/distribution/registry_publish.py) (empty today) through a
reviewed change, then [recover](#when-a-registry-publication-fails) with the original bundle:

```python
PYPI_STORAGE_LIMITS = {"biscuit-hash-cli": (200 * _MIB, 20 * 1024 * _MIB)}  # (per file, per project)
```

If PyPI itself rejects the upload for its quota, the receipt is `pending` when PyPI accepted none of
the staged wheels and `partial` when it accepted some; the accepted wheels stay, and the action's
log holds PyPI's response.

#### Installing from PyPI

`pypi-install` then runs on every build target, but only after a successful `pypi-publish` whose
receipt is `complete`. It holds no credential and installs the way a user would, with
`verify_registry_install.py uv --mode public`:

- the pinned uv 0.9.5, installed beside the job's Python interpreter by setup-dist's `uv` input from
  hash-checked wheels listed in
  [`requirements-uv.txt`](../scripts/distribution/requirements-uv.txt);
- a fresh HOME, uv cache (`UV_CACHE_DIR`), tool directory (`UV_TOOL_DIR`), and command directory
  (`UV_TOOL_BIN_DIR`), with every inherited uv, pip, or PyPI setting and every credential removed,
  and uv's download of managed Python versions turned off;
- exactly this command, where `--no-build` is uv 0.9.5's switch for "wheels only, never build from
  source" (its `tool install` has no pip-style binary-only option):

  ```text
  uv --no-config tool install --no-build --python <interpreter> --no-python-downloads \
    --index-url https://pypi.org/simple NAME==VERSION
  ```

- the command directory must expose exactly the one command, its `--version` must print the
  version, and the installed executable must have the SHA-256 of the command in the target's
  release archive.

Each target keeps a `distribution-pypi-install-<target>` artifact holding a `registry_install`
receipt with `channel: "uv"`, in the same shape as npm's, written for a pass and for a failure.

**WSL2.** As for npm, WSL2's proof is the same verifier run on a WSL2 host against the
`x86_64-unknown-linux-gnu` artifacts, with the pinned uv beside the interpreter
(`scripts/distribution/pinned-python.sh` installs it):

```bash
bash scripts/distribution/pinned-python.sh bash -c '"${PYTHON}" scripts/distribution/verify_registry_install.py uv \
  --bundle DIR --selection DIR/selection.json --target x86_64-unknown-linux-gnu --mode public \
  --environment wsl2 --out pypi-install-wsl2.json'
```

That receipt is recorded separately and never counts as one of the four native targets.

### Following a run

Open the repository's **Actions** tab and select **Distribute binaries** in the workflow list; each
published Release starts one run, triggered by the `release` event. When `upload` finishes, the
run's summary page shows a **Distributed `<tag>`** section with links to the Release and the run,
followed by the publication record. A successful run also prints the proposed ledger entry under
**Rollout ledger candidate**.

### The Release while a run is in progress

release-plz publishes the Release before distribution starts, so for a few minutes a Release page
legitimately has notes but no binaries. That is "published, assets pending", not a failure. The
asset set moves through these states:

```mermaid
stateDiagram-v2
    [*] --> Pending: release-plz publishes the Release
    Pending --> Partial: upload interrupted
    Pending --> Complete: upload finishes (provenance last)
    Partial --> Complete: re-run or recover with the original bundle
    Partial --> Conflict: a same-name asset differs
    Complete --> Complete: repeated upload reuses identical assets
    Conflict --> [*]: release a new version
```

## 6. Approving a package

Approval is the decision to distribute a package, and it has one home:
[`docs/deployment.yaml`](deployment.yaml). Each package has an entry with `approved` and one setting
per channel. A channel's `false` means off; `true` means on under the package's own name; a string
means on under that name. This workflow publishes four channels: `brew`, `binstall`, `npm` (see
[Publishing to npm](#publishing-to-npm)), and `uv` (PyPI; see
[Publishing to PyPI](#publishing-to-pypi)); no package enables `npm` or `uv` yet. Any other channel
enabled for a selected package is refused.

Registry names are checked when the policy is read:

- **npm** names are lowercase, with an optional single `@scope/` prefix, at most 214 characters, and
  each part starts with a letter or digit. `node_modules`, `favicon.ico`, and Node built-in module
  names (such as `fs` or `http`) are refused. For example, `@yankeeinlondon/biscuit-hash-cli`.
- **uv** names follow PyPI's rules and are stored in normalized form: lowercase, with each run of
  `-`, `_`, or `.` replaced by one hyphen. `Biscuit_Hash.CLI` is stored as `biscuit-hash-cli`, so
  two packages cannot claim the same PyPI project under different spellings.
- `true` is checked the same way after it expands to the crate name.

A release that enables `npm` or `uv` must be a stable version, exactly `MAJOR.MINOR.PATCH` with no
prerelease or build suffix, and its GitHub Release must not be flagged as a prerelease. The flag
is read again just before every npm or PyPI write, so marking the Release a prerelease while the
build runs stops the registry upload; archive uploads are unaffected. Enabling
`uv` also needs a `license` in the package's `Cargo.toml`, because each wheel declares it.

Archives and the shell installer come with approval itself. For example, to distribute `bh` with a
Homebrew formula named `bh` and the binstall channel:

```yaml
biscuit-hash-cli:
    {
        crate: biscuit-hash-cli,
        approved: true,
        brew: bh,
        binstall: true,
        # every other channel stays false
    }
```

`binstall` accepts only `true`, because binstall installs by package name. Turning it on also needs
the package's `[package.metadata.binstall]` in its enabled form,
`disabled-strategies = ["quick-install", "compile"]` (the disabled form adds `"crate-meta-data"`);
preflight refuses a mismatch.

Rules that follow from where the policy is read:

- **Both copies must approve.** Preflight reads the policy at the tag and on the default branch.
  Approval at the tag is what makes a release eligible, so the approval change must be merged before
  the release is tagged. In practice it lands through the normal reviewed release pull request.
- **Approving later does not reach back.** A release that was unapproved when tagged is ignored even
  if `main` approves the package now.
- **Revoking on `main` stops later runs.** If `main` no longer approves the package, a run for an
  older tag fails instead of publishing, and every writing job rechecks the current policy right
  before it writes (see [Fresh authorization](#fresh-authorization-before-every-write)).
- **A revoked channel is dropped, not fatal.** If a channel was on at the tag but is off on `main`,
  that channel is skipped and the archives are still built.

## 7. The rollout ledger

The first distributed package is `bh`, and it proves the whole chain (build, upload, installers,
binstall, Homebrew) before any other package may follow. The rollout ledger,
[`.github/distribution/rollout.json`](../.github/distribution/rollout.json), records that proof.

Preflight refuses every package other than `biscuit-hash-cli` until the ledger's `verified` list
holds a `biscuit-hash-cli` entry that proves the **complete chain**, meaning all four channels are
`pass`, and whose `run_id` GitHub reports as a successful run of `distribute-binaries.yml`. That
holds even when `docs/deployment.yaml` approves the other package. Ledger entries are evidence,
never approvals: a verified entry does not approve anything by itself.

The exceptions are `evidence-client-cli` and `ci-planner-cli`. Each ships Release assets only, so
it can never record a `brew` or `binstall` result, and CI needs both before the `bh` chain is
proven; preflight does not consult the ledger for either. Their own verified entries, like every
other package's, record all of their targets, so the evidence client's list five and the planner's
list four.

So the `bh` release that opens the rollout must have both `brew` and `binstall` turned on. A `bh`
entry with a `disabled` or `unchanged` channel is still a valid record of that release, but it does
not unlock any other package; preflight then says that no `biscuit-hash-cli` entry proves the
complete chain and lists the channels that fall short. When several entries qualify, the newest
version's entry is the one preflight checks against GitHub.

### Recording a verified release

A successful publishing run writes the entry it proves as the `distribution-rollout-candidate`
artifact and prints the same JSON in its summary. To record it, copy that entry into `verified`
through a reviewed pull request. An entry has this shape:

```json
{
  "package": "biscuit-hash-cli",
  "version": "0.3.1",
  "tag": "biscuit-hash-cli-v0.3.1",
  "commit": "<40-character commit>",
  "run_id": 1234567890,
  "run_url": "https://github.com/yankeeinlondon/rusty-biscuit/actions/runs/1234567890",
  "release_url": "https://github.com/yankeeinlondon/rusty-biscuit/releases/tag/biscuit-hash-cli-v0.3.1",
  "targets": {
    "aarch64-apple-darwin": "pass",
    "x86_64-apple-darwin": "pass",
    "aarch64-unknown-linux-gnu": "pass",
    "x86_64-unknown-linux-gnu": "pass"
  },
  "channels": {
    "archive": "pass",
    "shell-installer": "pass",
    "brew": "pass",
    "binstall": "pass"
  }
}
```

Each channel result says how the run proved that channel. `pass` always means the run itself
installed through the channel on every target; publishing something is never enough:

| Channel           | `pass` means                                                                                       | Other allowed values |
| ----------------- | -------------------------------------------------------------------------------------------------- | -------------------- |
| `archive`         | every target's `smoke` job ran the archived command (required before anything is uploaded)         | none                 |
| `shell-installer` | every target's `install` job installed from the published installer and ran the command           | none                 |
| `brew`            | the tap now holds this version, and every target's `brew-install` job installed it from the tap and ran the command | `unchanged`, `disabled` |
| `binstall`        | every target's `binstall` job installed with cargo-binstall (no compile fallback) and ran the command | `disabled`         |

- `unchanged` (brew only): this run installed nothing with Homebrew because the formula did not
  change to this version, either because the release is a prerelease or because the tap already
  held a newer version (a retried older run). A tap that already held exactly this version still
  counts as current, so it is installed and can be `pass`.
- `disabled`: the package does not ship that channel.

The candidate command refuses any combination of job results that does not fit this table, for
example a successful tap publication without a successful `brew-install`. Every target must be
`pass`. The ledger is validated strictly: an unknown field, a URL that does not match the run or
tag, or a duplicate tag is an error.

**Registry results.** An entry for a run that published to a registry also carries a `registries`
map, one record per registry, beside `channels`:

```json
"registries": {
  "npm": {
    "name": "@yankeeinlondon/biscuit-hash-cli",
    "publication": "complete",
    "targets": {
      "aarch64-apple-darwin": "pass",
      "x86_64-apple-darwin": "pass",
      "aarch64-unknown-linux-gnu": "pass",
      "x86_64-unknown-linux-gnu": "pass"
    }
  }
}
```

`name` must be the canonical registry name, `publication` is always `complete`, and every target is
`pass`. A run that published to PyPI adds a `uv` record of the same shape, named by the PyPI
project (for example `"name": "biscuit-hash-cli"`). The field is absent from entries written before
registries existed and from runs that published to no registry; `null` or an empty map is invalid.

The candidate job records a registry (`registries.npm` or `registries.uv`) only when all of these
hold, and otherwise refuses to write a candidate; a failed or canceled registry job never produces
`pass`:

- both of that registry's jobs succeeded (`npm-publish` and `npm-install`, or `pypi-publish` and
  `pypi-install`);
- this run has exactly one `complete` publication receipt for it, and it covers the bundle's
  payload exactly, by name, size, and SHA-256: the one npm package, or all four wheels;
- each of the four targets has exactly one install receipt from this run that is `public`,
  `native`, and `pass` (fixture and WSL2 receipts are not counted).

So any npm or PyPI failure, partial upload, or pending publication means this run mints no
candidate at all; the registry jobs' own artifacts and step summaries still show what happened.
The job passes the job results with `--npm-publish`, `--npm-install`, `--uv-publish`, and
`--uv-install`, every `distribution-npm-*` and `distribution-pypi-*` receipt downloaded from the
run with `--receipts DIR`, and `--bundle DIR` (the run's bundle, required when the selection names
a registry).

### Registry rollout

Publishing to a registry is widened one package at a time, separately for each registry, so a
broken registry path is found on `bh` before any other package depends on it. The rules apply per
requested registry channel, at write time, inside the publisher (see
[Fresh authorization](#fresh-authorization-before-every-write)); preflight never applies them, so a
registry blocker never stops the GitHub assets, Homebrew, binstall, or another registry.

| Package publishing to a registry | Needs these verified entries in `main`'s ledger |
| -------------------------------- | ----------------------------------------------- |
| `biscuit-hash-cli`               | a complete `biscuit-hash-cli` chain (every channel `pass`) |
| `biscuit-file-cli`               | that chain, and a `biscuit-hash-cli` entry with `registries.<channel>` |
| any other package                | that chain, and a `biscuit-hash-cli` **and** a `biscuit-file-cli` entry with `registries.<channel>` |

For example, `tree-hugger-cli` cannot publish to npm until both `bh` and `bf` have a verified entry
recording an npm pass. Each supporting entry's run must be one GitHub reports as a successful
`distribute-binaries.yml` run. The local policy check (`check_policy_rollout`), which
`just distribution-test` runs against the committed policy and ledger, applies the same table to
every registry channel `docs/deployment.yaml` enables, so enabling one too early fails in review
rather than in a release.

### The initial registry rollout

This is the operator procedure that takes the registries from implemented to live. It is done by
the repository owner through ordinary reviewed releases, not by a code change, and it has not
started: the ledger's `verified` list is empty. Only `bh` (`biscuit-hash-cli`) and `bf`
(`biscuit-file-cli`) take part; every other package stays out of the ledger's registry records
until this sequence is complete.

Every release below uses the version release-plz proposes in the normal reviewed release path.
Never retag the existing empty `v0.1.0` Releases. Each ledger addition is a reviewed pull request
that copies the candidate of a successful run (see
[Recording a verified release](#recording-a-verified-release)).

1. **Prove the merged workflow without publishing.** Run a hosted
   [`verify`](#a-verification-build) on `main` for each package with both registry inputs, and keep
   all four native install receipts for each channel:

   ```bash
   gh workflow run distribute-binaries.yml --ref main -f mode=verify -f package=biscuit-hash-cli \
     -f npm=@yankeeinlondon/biscuit-hash-cli -f uv=biscuit-hash-cli
   gh workflow run distribute-binaries.yml --ref main -f mode=verify -f package=biscuit-file-cli \
     -f npm=@yankeeinlondon/biscuit-file-cli -f uv=biscuit-file-cli
   ```

2. **The base chain.** Ship a new stable `bh` with `brew` and `binstall`, and record its candidate.
3. **npm for `bh`.** Before the release, configure the scoped first-publish token (see
   [Setting up npm](#10-credentials-and-setup)). Ship a new stable `bh` with
   `npm: "@yankeeinlondon/biscuit-hash-cli"`, confirm its four exact-version npm installs, and
   record its candidate. Then switch the new npm project to its trusted publisher.
4. **npm for `bf`.** Repeat step 3 for `bf` with `npm: "@yankeeinlondon/biscuit-file-cli"`.
5. **PyPI for `bh`.** Before the release, create the project's PyPI pending publisher (see
   [Setting up PyPI](#10-credentials-and-setup)). Ship a new stable `bh` with `uv: true`, confirm
   its four exact-version PyPI installs, and record its candidate.
6. **PyPI for `bf`.** Repeat step 5 for `bf` with `uv: true`.

During each live release in steps 3 to 6, also run the verifier's `public` mode on a WSL2 host
against that run's Linux x86_64 artifacts (the **WSL2** commands under
[Publishing to npm](#publishing-to-npm) and [Installing from PyPI](#installing-from-pypi)), and
keep that receipt beside the hosted results. It never replaces one of the four native receipts.

### Outstanding items

`pending` lists, per package, what still stands between it and distribution. Each item has a
`name`, a `package`, and a `reason`:

| Name                  | Meaning                                                                 |
| --------------------- | ----------------------------------------------------------------------- |
| `approval`            | `docs/deployment.yaml` does not approve the package                     |
| `release-app`         | `RELEASE_APP_BOT_LOGIN` is not set (see [Credentials](#10-credentials-and-setup)) |
| `homebrew-tap`        | The tap repository, its token, or its author variable does not exist    |
| `clean-runtime-macos` | No clean macOS 15 machine has produced runtime evidence                 |
| `x86_64-runtime`      | No native x86_64 macOS or Linux host has run the archives and installer |
| `wsl2-runtime`        | No WSL2 host has run the Linux archive and installer                    |
| `live-release`        | No release of the package has been distributed yet                      |
| `first-chain`         | The package waits for a verified `biscuit-hash-cli` entry with every channel `pass` |
| `bootstrap`           | `evidence-client-cli-v0.1.0` has not been published through the [bootstrap](#bootstrapping-the-evidence-client) |
| `brew-description`    | The Cargo `description` fails `brew audit`; shorten it when enabling `brew` |

Remove an item in the same reviewed change that resolves it.

## 8. When a run fails: retry and recovery

Most failures are fixed by running the same work again. The rules exist so that a retry can never
change bytes a user may already have downloaded.

### Re-run the failed jobs

On the run's page, choose **Re-run failed jobs**. Artifacts survive a re-run, so a run that failed
during or after `upload` reuses its own build bundle and uploads only what is missing.

### Start a recover run

When the original run cannot be re-run (for example GitHub canceled it), start a new run by hand.
In **Actions → Distribute binaries → Run workflow**, choose mode `recover` and name the existing
tag. The same run with the GitHub CLI:

```bash
gh workflow run distribute-binaries.yml -f mode=recover \
  -f tag=biscuit-hash-cli-v0.3.1 -f bundle-run-id=1234567890
```

- **With `bundle-run-id`**, the run reuses that run's verified build bundle instead of rebuilding.
  The bundle must come from a successful `Package` job of this workflow and match a fresh preflight.
  Bundles are kept for 90 days.
- **Without `bundle-run-id`**, the run rebuilds from the tag. A rebuild's bytes may differ, so it is
  refused as soon as the Release holds any of the expected assets; use it only for a Release that
  has none.

A recover run repeats every preflight check, including approval in the current policy.

### The build bundle

The `Package` job saves everything a later run needs to publish without rebuilding: the release
assets, the dist plan, the selection, and the provenance record. They are saved as one
`distribution-bundle` artifact, and every reader checks it again file by file before using it.

| Bundle schema | When | Extra content |
| ------------- | ---- | ------------- |
| 1 | neither `npm` nor `uv` is selected | none |
| 2 | `npm` or `uv` is selected | a `registries/` directory and a `registries` record in `bundle.json` |

In schema 2, `registries/npm/` holds the one `{package}-npm-package.tgz` and `registries/uv/` holds
the four wheels. `registries/audits/` holds each wheel's linkage audit, one `{target}.json` per
target. The `registries` record lists every payload's size and SHA-256, plus each wheel's
`audit_sha256`. A bundle with a missing, extra, or changed file is refused.

A reused bundle must match a fresh preflight exactly, with one exception: an `npm` or `uv`
destination that `main` has since turned off is dropped. A destination that changed, or a channel
that was turned on after the build, refuses the bundle, because its payload would carry the wrong
name. Rebuild in that case.

### How uploads treat existing assets

`upload` compares the complete set with what the Release already holds, byte for byte:

- an identical asset is reused;
- a missing asset is uploaded, with `distribution-provenance.json` last;
- a same-name asset with **different** bytes refuses the whole upload (exit status 1) before
  anything is written. Nothing is ever replaced or deleted.

A conflict, or a partly uploaded Release whose bundle has expired, is fixed by **releasing a new
version**. Never move a tag or replace a published archive: people and checksums may already depend
on it.

### When a registry publication fails

An npm or PyPI failure after the Release is complete leaves the Release as it is; retry only the
registry part. Start a [recover run](#start-a-recover-run) for the same tag with the original
`bundle-run-id`, so the npm package's and wheels' bytes are the ones already checked; once the
Release holds its assets, a rebuild is refused anyway. On the retry, `upload` finds every asset
identical and writes nothing, and each publisher reuses what the registry already holds with
identical bytes, publishes only what is missing, and never overwrites. Read the
`distribution-npm-publication` or `distribution-pypi-publication` receipt first:

| Receipt `status` | What to do |
| ---------------- | ---------- |
| `pending`        | npm: setup is missing (no trusted publisher is configured for the project, the first-publish token is absent, or the job lacks `id-token: write`). PyPI: the release is over a [storage limit](#pypi-storage-limits), PyPI refused the whole upload (no pending or trusted publisher matches the workflow, or its quota; its answer is in the upload action's log), or the authorization's own setup is missing (`RELEASE_APP_BOT_LOGIN` or the evidence client). Fix it (see [Credentials and setup](#10-credentials-and-setup)) and retry |
| `partial`        | Some files are on the registry and some are not. Retry with the same bundle; the files already there are reused |
| `conflict`       | The registry already holds this version with different bytes. It is never overwritten; release a new version |
| `failed`         | Read `reason` (for example a revoked approval, a missing [registry rollout](#registry-rollout) entry, an unexpected or yanked file on PyPI, or a registry that never served identical bytes), fix the cause, and retry. An unexpected or yanked PyPI file never clears, so release a new version |

For example, a PyPI release left `pending` by the storage limit is retried, after its increase is
recorded, with:

```bash
gh workflow run distribute-binaries.yml -f mode=recover \
  -f tag=biscuit-hash-cli-v0.3.1 -f bundle-run-id=1234567890
```

### Concurrent runs

Only one upload per package runs at a time, only one Homebrew tap update runs at a time across all
packages, and only one npm publication per npm name and one PyPI publication per PyPI project run at
a time; a running job is never canceled. GitHub keeps only one *waiting* run per group, so if
several runs for the same package queue at once, a waiting one may be canceled. Finish its tag with
a recover run.

## 9. The Homebrew tap

When a package's `brew` channel is on, the formula is published to `yankeeinlondon/homebrew-tap`:

- **only after every `install` job passed**, so a formula never points at assets that fail to
  install;
- **never as a downgrade**: versions are compared by semantic-versioning order, so a retried older
  run leaves a newer formula alone and counts as success;
- **never for a prerelease** (a `-rc.1`-style version, or a Release marked prerelease); the stable
  formula is unchanged;
- **only after `brew audit --strict` and `brew style` pass** on the prepared formula.

The formula is `dist`'s output with three additions: the macOS 15 floor, the glibc 2.35 floor on
Linux, and, for `claudine`, the Linux ALSA dependency. Each tap commit is signed by GitHub, and the
job checks the signature both through GitHub and with `git verify-commit` against GitHub's pinned
signing key. Publishing the same version again with different formula contents is refused; publish
a new version instead.

### Installing from the tap

Publishing a formula does not show that it installs, so the `brew-install` job checks it the way a
user would, on each of the four targets. It runs only when the tap job reports that the tap's
formula now names this version (it was created or updated, or the tap already held exactly this
version). An older retry that left a newer formula alone installs nothing, and its ledger entry
records `brew: unchanged`.

On each target the job:

1. uses the runner's Homebrew; a runner without one gets Homebrew/brew at the release tag pinned in
   the workflow (`HOMEBREW_BREW_TAG`), cloned to Homebrew's default prefix and checked against the
   pinned commit (`HOMEBREW_BREW_COMMIT`);
2. taps `yankeeinlondon/tap` anonymously (no token reaches the job, and auto-update, analytics, and
   cleanup are off) and confirms that the tapped formula names this version;
3. runs `brew install yankeeinlondon/tap/<formula>`, confirms that `brew list --versions` reports
   this version, and runs the installed command's `--version`, which must print it;
4. uninstalls the formula.

The job keeps `brew-install.json` as the `distribution-brew-install-<target>` artifact. To repeat
the check on a host with Homebrew, download the run's `distribution-preflight` artifact and pass
its `selection.json` and the host's own target:

```bash
bash scripts/distribution/pinned-python.sh bash -c '"${PYTHON}" scripts/distribution/tap.py \
  install-check --selection selection.json --target aarch64-apple-darwin --report brew-install.json'
```

Only a successful `brew-install` on every target lets the rollout candidate record `brew: pass`.

## 10. Credentials and setup

Credentials are scoped to the one job that needs them:

- Build, package, smoke, install, binstall, Homebrew install, npm install, npm fixture install,
  PyPI install, and PyPI fixture install jobs can only read the repository and see no secrets.
- Only `upload` may write to the repository (`contents: write`), and only to add Release assets.
- Only `reuse-bundle`, `bootstrap-certificate`, `preflight`, `upload`, `npm-publish`, and
  `pypi-publish` may read the Actions API (`actions: read`), to read another run's record and
  artifacts; the two publishers use it to confirm the runs behind the
  [registry rollout](#registry-rollout).
- Only `homebrew-tap` sees the tap credentials.
- Only `npm-publish` and `pypi-publish` may request a GitHub OIDC token (`id-token: write`), which
  each registry's trusted publishing exchanges for a short-lived publish credential. Only
  `npm-publish` sees `NPM_FIRST_PUBLISH_TOKEN`; no PyPI token exists.
- Only `preflight`, `upload`, `npm-publish`, and `pypi-publish` see the evidence bucket's read-only
  credential.

The repository owner configures these under **Settings → Secrets and variables → Actions** (a
**secret** is hidden from logs; a **variable** is not):

| Name                    | Kind     | Used by        | Purpose                                                                                       |
| ----------------------- | -------- | -------------- | --------------------------------------------------------------------------------------------- |
| `RELEASE_APP_BOT_LOGIN` | variable | `preflight`, `upload`, `npm-publish`, `pypi-publish` | The release App's bot login; checks a historical proposal's author in `recover` runs and the bootstrap Release's author ([set up in releases](releases.md#2-set-up-the-release-app)) |
| `EVIDENCE_R2_READ_ENDPOINT`, `EVIDENCE_R2_READ_BUCKET`, `EVIDENCE_R2_READ_ACCESS_KEY_ID`, `EVIDENCE_R2_READ_SECRET_ACCESS_KEY` | secrets | `preflight`, `upload`, `npm-publish`, `pypi-publish` | The evidence bucket's read-only credential, for reading the evidence authority and the client's `release distribution-proof`; the writer credential never reaches this workflow |
| `HOMEBREW_TAP_TOKEN`    | secret   | `homebrew-tap` | A token with Contents write access to the tap repository only                                 |
| `HOMEBREW_TAP_AUTHOR`   | variable | `homebrew-tap` | The token owner's login; tap commits must be authored by it                                   |
| `NPM_FIRST_PUBLISH_TOKEN` | secret | `npm-publish` (its **First publish to npm** step only) | An npm token scoped to the intended npm scope, used once per project for its first version (below) |

**Setting up npm.** Publishing to npm needs three things:

1. **The `npm` environment.** Create a GitHub environment named `npm` under **Settings →
   Environments**, with no required reviewers. `npm-publish` runs in it, and npm's trusted
   publisher binding names it.
2. **A trusted publisher per project.** npm's *trusted publishing* lets a GitHub Actions job
   publish with a short-lived OIDC credential instead of a stored token. In each npm project's
   settings, add a GitHub Actions trusted publisher with owner `yankeeinlondon`, repository
   `rusty-biscuit`, workflow `distribute-binaries.yml`, and environment `npm`, then restrict
   publishing to it. Every publication to an existing project uses this route only; it never falls
   back to a token.
3. **A first-publish token for a new project.** A trusted publisher can only be configured on a
   project that exists, so a project's first version is published with the repository secret
   `NPM_FIRST_PUBLISH_TOKEN`. Only the **First publish to npm** step sees it, and that step runs
   only when the registry answers 404 for the project at planning and again immediately before the
   write; it removes the OIDC variables, so npm cannot mix the two credentials. After the first
   publication, configure the new project's trusted publisher (step 2) and restrict publishing to
   it.

A missing trusted publisher or a missing first-publish token is reported as pending setup (exit
status 3, receipt status `pending`) and fails `npm-publish`; it is never treated as a pass.

**Setting up PyPI.** Publishing to PyPI needs two things, and no token:

1. **The `pypi` environment.** Create a GitHub environment named `pypi` under **Settings →
   Environments**, with no required reviewers. `pypi-publish` runs in it, and PyPI's trusted
   publisher binding names it.
2. **A pending publisher per new project, before its first release.** Unlike npm, PyPI can trust a
   workflow for a project that does not exist yet: a **pending publisher** is a trusted publisher
   registered in your PyPI account settings (**Publishing → Add a new pending publisher**) for a
   project name, and the first upload through it creates the project and turns it into an ordinary
   trusted publisher. Register it with project name the `uv` name in `docs/deployment.yaml` (for
   example `biscuit-hash-cli`), owner `yankeeinlondon`, repository `rusty-biscuit`, workflow
   `distribute-binaries.yml`, and environment `pypi`. See PyPI's
   [guide to creating a project through OIDC](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/).

A pending publisher reserves nothing: until the first upload, someone else may register the same
project name, so create it shortly before the release that uses it. Without a matching publisher,
PyPI refuses the upload and the receipt is `failed` (see
[When a registry publication fails](#when-a-registry-publication-fails)).

A missing credential is never skipped. Without `RELEASE_APP_BOT_LOGIN` where a proof needs it, or
without the pinned evidence client (`distribution.py preflight --evidence-client PATH`, also given
to `publish`), preflight reports "setup pending" (exit status 3) and the run fails with the
instruction; it is never treated as a pass. `distribute-binaries.yml` reads the evidence
authority in `preflight` and `upload` and passes `--evidence-client` only when it is `r2`, so on
the Git-note path every `release` run reports setup pending. Without the tap token or author, an enabled `brew` channel fails `homebrew-tap` with an
instruction.

## 11. Refreshing the build image

The Linux builds depend on a digest-pinned Ubuntu 22.04 image. A digest identifies exact image
bytes, so the image never changes by itself, which also means it stops receiving security updates
until someone moves the pin. Refresh it **monthly** through a reviewed pull request:

1. Read the current digests. The **index digest** names the multi-platform image; each **platform
   digest** names the image for one CPU:

   ```bash
   docker buildx imagetools inspect ubuntu:22.04
   ```

   Use the top-level `Digest:` as `linux.index_digest`, and the digests in the `Name:` lines of the
   `linux/amd64` and `linux/arm64` manifests as `linux.platform_digests.amd64` and `.arm64`.
2. Update those three values in
   [`.github/distribution/build-images.json`](../.github/distribution/build-images.json), and the same
   values in `test_pinned_linux_image` in `scripts/distribution/test_inspect.py`, which pins them a
   second time.
3. Check that the `dist` pins still match upstream. For each target in `dist.sha256`, compare it with
   the published checksum:

   ```bash
   curl -fsSL https://github.com/axodotdev/cargo-dist/releases/download/v0.34.0/cargo-dist-aarch64-apple-darwin.tar.xz.sha256
   ```

4. Run `just distribution-test` (see below), then open the pull request. CI runs the `distribution`
   suite because `build-images.json` changed. A `verify` run (see below) proves the new image
   actually builds.

## 12. Checking changes

These checks cover the distribution scripts and configuration. None of them publishes anything.

| Command                                         | What it runs                                                                                       |
| ----------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `just distribution-test`                        | Every distribution Python suite, in a temporary environment holding exactly the pinned requirements |
| `just distribution-check`                       | `distribution-test`, then the `distribution_*` workflow contract tests in Rust                    |
| `just distribution-verify OUT --artifacts DIR`  | Runtime acceptance of already-built outputs on this host                                           |

`just distribution-test` fails if any test is skipped, so it needs the real tools the suites call:
`ruby`, `gpg`, `shellcheck`, `shasum`, and `cargo`.

`just distribution-verify` never builds. `DIR` must hold what the `package` job produces (the
archives, their `.sha256` files, `sha256.sum`, and the installer), for example the `assets/`
directory of a `verify` run's `distribution-bundle` artifact. It runs a cargo-binstall fixture
check and then, per target, installs the real archive and installer in isolation and runs only
`--version` and `--help`. It writes `OUT/report.json` and `OUT/README.md`, classifying each result:

| Evidence class           | Meaning                                                                                  |
| ------------------------ | ---------------------------------------------------------------------------------------- |
| `native-build-host`      | Ran natively, but the host has developer tools or Homebrew that could mask a missing library |
| `native-clean-runtime`   | Ran natively on a host with neither                                                      |
| `pending-infrastructure` | This host cannot produce the evidence (for example another CPU would only be emulated)   |
| `disabled`               | The channel is off in `docs/deployment.yaml`                                             |

Pending and disabled results are reported but never count as a pass.

### In CI

CI runs `just distribution-test` as the `distribution` companion suite of the `repo-deps` package,
on `ubuntu-latest`, when the distribution scripts or configuration files (`docs/deployment.yaml`,
`dist-workspace.toml`, `about.toml`, the files under `.github/distribution/`, or
`just/distribution.just`) change. An edit to `just/distribution.just` counts only when it alters
what `distribution-test` runs. See [the CI README](../.github/ci/README.md) for how changed files
select work.

### A verification build

To build a branch exactly as a release would, without publishing, start **Distribute binaries** by
hand in mode `verify`:

```bash
gh workflow run distribute-binaries.yml --ref my-branch \
  -f mode=verify -f package=biscuit-hash-cli -f brew=bh
```

It builds the dispatched revision for one package, approved by the run's own inputs instead of
`docs/deployment.yaml`, and keeps everything as artifacts. (Mode `bootstrap` is the evidence
client's pre-tag build; see [Bootstrapping the evidence client](#bootstrapping-the-evidence-client).) `brew` exercises the formula output, and
`binstall=true` checks that the manifest's binstall metadata is in its enabled form. `npm` and `uv`
take a destination name (empty means off) and build the npm package and wheels without publishing
them:

```bash
gh workflow run distribute-binaries.yml --ref my-branch \
  -f mode=verify -f package=biscuit-hash-cli \
  -f npm=@yankeeinlondon/biscuit-hash-cli -f uv=biscuit-hash-cli
```

Those payloads go into the bundle's `registries/` directory, and the bundle becomes schema 2 (see
[The build bundle](#the-build-bundle)). A verify run
cannot reach `upload`, `install`, `binstall`, `homebrew-tap`, `brew-install`, `npm-publish`,
`npm-install`, `pypi-publish`, `pypi-install`, or `rollout-candidate`.

Add `-f linux-only=true` to build only the two Linux archives, with no macOS runner. The run then
ends after the builds: download each archive from the run's `distribution-target-<target>` artifact.
There is no installer, checksum list, bundle, or smoke test, because those cover every target:

```bash
gh workflow run distribute-binaries.yml --ref main \
  -f mode=verify -f package=sniff-detection-cli -f linux-only=true
gh run download RUN_ID -n distribution-target-x86_64-unknown-linux-gnu
```

With an `npm` input, the `npm-fixture-install` job installs the bundle's npm package with real npm
on every target, running the same checks as [`npm-install`](#publishing-to-npm). The npm package
does not exist on the registry yet, so a test-only Node.js preload,
`scripts/distribution/npm/fixture-route.js`, answers the wrapper's one download of the canonical
Release archive with the bundle's own archive bytes; every other request, including npm's read of
the wrapper's dependencies from the public registry, goes out unchanged. The job holds no
credential and runs no publisher, and its `distribution-npm-fixture-install-<target>` receipts say
`mode: fixture`, so they never count toward a rollout. To repeat the check on your own machine
with a downloaded `distribution-bundle` artifact in `DIR`:

```bash
python3 scripts/distribution/verify_registry_install.py npm --bundle DIR --selection DIR/selection.json \
  --target aarch64-apple-darwin --mode fixture --out receipt.json
```

Use your host's own target. It needs the pinned distribution Python requirements
(`scripts/ci/requirements-distribution.txt`; `scripts/distribution/pinned-python.sh` provides them,
as in the [tap install check](#installing-from-the-tap)) and Node.js and npm on `PATH`. The verifier
runs on macOS and Linux only.

With a `uv` input, the `pypi-fixture-install` job installs the bundle's wheel for each target with
the pinned uv, running the same checks as [`pypi-install`](#installing-from-pypi). Instead of PyPI,
uv reads a local `file://` index (a directory laid out the way PyPI serves its package list) that
holds only that target's wheel, and runs with `--offline`, so nothing is fetched from the network.
Like the npm fixture job, it holds no credential and runs no publisher, and its
`distribution-pypi-fixture-install-<target>` receipts say `mode: fixture`, so they never count. To
repeat it locally, `pinned-python.sh` supplies the pinned uv:

```bash
bash scripts/distribution/pinned-python.sh bash -c '"${PYTHON}" scripts/distribution/verify_registry_install.py uv \
  --bundle DIR --selection DIR/selection.json --target aarch64-apple-darwin --mode fixture --out receipt.json'
```

## Where to look next

- [Releasing a version](releases.md) explains how tags and Releases are created, which is what
  starts a distribution.
- [`docs/deployment.yaml`](deployment.yaml) is the approval policy;
  [`.github/distribution/rollout.json`](../.github/distribution/rollout.json) is the rollout ledger.
- [`distribute-binaries.yml`](../.github/workflows/distribute-binaries.yml) defines the jobs;
  [`scripts/ci/distribution.py`](../scripts/ci/distribution.py) makes every decision and lists its
  commands at the top. Exit statuses are 0 (selected, ignored, or done), 1 (refused: an asset
  conflict), 2 (invalid input), and 3 (pending setup).
- [`scripts/distribution/`](../scripts/distribution/) holds the build, installer, tap, registry
  publication (`registry_publish.py`), and verification scripts; [`just/distribution.just`](../just/distribution.just) holds the recipes.
- [`build-images.json`](../.github/distribution/build-images.json),
  [`dist-workspace.toml`](../dist-workspace.toml), and [`about.toml`](../about.toml) pin the build
  images, `dist`, and license notices.

## After the evidence cutover

The pinned client is installed before a protected job reads evidence.
[Installing the client in CI](../evidence-client/docs/installation.md) covers
release asset selection and verification. The bootstrap workflow supplies the
first pin while Git notes are authoritative. The normal release workflow
uses authorization tied to the accepted Release PR.
