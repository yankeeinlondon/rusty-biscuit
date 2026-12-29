# Installing the client in CI

GitHub Actions jobs install one published `evidence-client` release, chosen
by a committed pin and verified byte for byte before it runs. Until a release
is pinned, they use a client [built from the checkout](#before-a-release-is-pinned).

Some background terms:

- A **composite action** is a reusable list of workflow steps kept in the
  repository; a job runs it with `uses: ./.github/actions/<name>`.
- A **release asset** is a file attached to a GitHub Release, downloadable
  from `https://github.com/<owner>/<repo>/releases/download/<tag>/<name>`.
- A **target** is the platform a binary is built for, such as
  `x86_64-unknown-linux-gnu`.
- The **tool cache** is a runner directory (`RUNNER_TOOL_CACHE`) for
  installed tools.

## What you can do

| Task | How |
|---|---|
| Use the client in a job | add the `setup-evidence-client` step (below) |
| Check the committed pin | `python3 scripts/ci/evidence_client_pin.py check` |
| Pin a newly published release | `python3 scripts/ci/evidence_client_pin.py generate ...` |
| Install by hand, outside a workflow | `python3 .github/actions/setup-evidence-client/install.py --dest <dir>` |

## Use the client in a job

Check out the repository, then add the step. Afterwards `evidence-client` is
on `PATH`, and `BISCUIT_EVIDENCE_CLIENT` holds its absolute path, which is
how `scripts/ci/evidence_client.py` finds it instead of building one with
Cargo.

```yaml
- uses: actions/checkout@v5
  with:
    persist-credentials: false
- name: Set up the evidence client
  uses: ./.github/actions/setup-evidence-client
- run: python3 scripts/ci/evidence_client.py authority
```

The action has three optional inputs:

| Input | Default | Meaning |
|---|---|---|
| `pin` | `.github/ci/evidence-client-pin.json` of the checkout holding the action | the pin file to install from |
| `token` | `github.token` | sent as the download's `Authorization` header and never printed |
| `share` | `false` | `true` keeps a client this job built for the run's other jobs |

The default pin is found relative to the action itself, so a job that checks
the repository out into a subdirectory installs that checkout's pin:

```yaml
- uses: ./current/.github/actions/setup-evidence-client   # reads current/.github/ci/evidence-client-pin.json
```

With a pin, the step needs Python 3.10 or later and no Rust toolchain. It runs
in `bash` on Linux, macOS, and Windows runners.

## Before a release is pinned

No client release exists yet, so no pin is committed. The action then:

1. downloads the artifact `ci-evidence-client-<os>-<arch>` if an earlier job of
   the same run kept one, or
2. builds the client from the checkout with Cargo (a few minutes), and with
   `share: "true"` keeps it as that artifact for one day.

In `ci.yml` the `promote`, `scope`, and `preflight` jobs share theirs, so each
operating system builds the client at most once or twice in a run. The build
happens outside the checkout, so it does not make the tree dirty.

A pin that exists always decides alone. An invalid pin, a dangling link, or a
`pin` input naming a missing file fails the step and builds nothing.

## What the step does

```mermaid
flowchart LR
    pin[Read and validate the pin] --> target[Pick this runner's target]
    target --> download[Download that one asset]
    download --> verify[Check size and SHA-256]
    verify --> extract[Extract allowed members only]
    extract --> run[Run --version and compatibility]
    run --> path[Add to PATH and set BISCUIT_EVIDENCE_CLIENT]
    pin -. invalid or missing .-> fail[Step fails]
    download -. 404 or network error .-> fail
    verify -. mismatch .-> fail
    extract -. refused member .-> fail
    run -. mismatch .-> fail
```

Every arrow to "Step fails" exits 1 with one message whose first word names
the failure. Nothing is skipped: a missing asset never lets a job continue
without verification.

### The runner's target

The target comes from the Python interpreter's own platform, not from
`RUNNER_OS`, so a step running inside a WSL2 guest on a Windows runner gets
the Linux asset.

| Platform | CPU | Target | Archive |
|---|---|---|---|
| Linux, including WSL2 | x86_64 | `x86_64-unknown-linux-gnu` | `.tar.xz` |
| Linux, including WSL2 | arm64 | `aarch64-unknown-linux-gnu` | `.tar.xz` |
| macOS | arm64 | `aarch64-apple-darwin` | `.tar.xz` |
| macOS | x86_64 | `x86_64-apple-darwin` | `.tar.xz` |
| Windows | x86_64 | `x86_64-pc-windows-msvc` | `.zip` |

Anything else, such as Windows on arm64, fails with `unsupported runner`.
The Linux assets need glibc 2.35 or later (Ubuntu 22.04), and the macOS
assets need macOS 15.

### What an archive may contain

A `.tar.xz` holds one directory, `evidence-client-cli-<target>/`. A `.zip`
holds the same files either inside that directory or at its top level, but
not both. The only files allowed are the binary (`evidence-client`, or
`evidence-client.exe` on Windows) and `LICENSE`, `README.md`, `SOURCE.txt`,
`THIRD-PARTY-NOTICES.md`, and `CHANGELOG.md`. Any other member, a `..` or
absolute path, a symbolic or hard link, a device, a nested directory, or a
duplicate refuses the whole archive before anything is written. A root
directory naming a different target fails as `wrong target`.

### Where it installs, and reruns

The binary lands in `<tool cache>/evidence-client/<version>/<target>/`. A
`<target>.complete` file beside that directory records the archive's and the
binary's SHA-256; it is written last, so a directory without it is
unfinished.

- A later run that finds a complete install whose binary still matches
  reuses it without downloading, after the same `--version` and
  `compatibility` checks.
- A directory without the record, or whose binary has changed, and any
  `.<target>.partial-*` or `.<target>.download-*` left by a crashed run, is
  removed and installed again.

### Failure messages

| Message starts with | Meaning |
|---|---|
| `invalid pin` | the pin is missing, is not one JSON value, or a field is wrong; the message names the field, for example `assets.x86_64-unknown-linux-gnu.sha256` |
| `unsupported runner` | no asset is released for this platform |
| `asset unavailable` | the download answered an HTTP error (such as 404) or could not connect |
| `size mismatch`, `digest mismatch` | the downloaded bytes are not the pinned ones |
| `wrong target`, `archive refused` | the archive holds another target's files or a member outside the allowlist |
| `version mismatch` | `evidence-client --version` did not print `evidence-client <pinned version>` |
| `compatibility mismatch` | `evidence-client compatibility` did not print exactly the pinned document |
| `binary unusable` | the binary could not run or exited non-zero |

## The pin

`.github/ci/evidence-client-pin.json` names one published release. It is
generated from that release and never edited by hand.

```json
{
  "kind": "evidence_client_pin",
  "schema_version": 1,
  "package": "evidence-client-cli",
  "command": "evidence-client",
  "version": "0.1.0",
  "tag": "evidence-client-cli-v0.1.0",
  "repository": "yankeeinlondon/rusty-biscuit",
  "commit": "<40-hex source commit>",
  "release_id": 123456789,
  "provenance": {"name": "distribution-provenance.json", "sha256": "<64 hex>"},
  "compatibility": {"kind": "compatibility", "schema_version": 1, "client_version": "0.1.0",
                    "existing": {"...": 1}, "introduced": {"...": 1}},
  "assets": {
    "x86_64-unknown-linux-gnu": {"name": "evidence-client-cli-x86_64-unknown-linux-gnu.tar.xz",
                                 "size": 4194304, "sha256": "<64 hex>"},
    "...": "one entry for each of the five targets"
  }
}
```

The real file holds the full `compatibility` document and all five asset
entries. Every field is required and no other field is allowed. Duplicate
keys and trailing content are refused. `compatibility` is exactly what the
binary's `evidence-client compatibility` prints (see [the CLI](cli.md)), so
the installed binary must report the same document generations the pin
records.

## Bootstrap the first release

1. Record the exact merged main SHA while the authority is `r2`. Require a
   successful main push run of `ci.yml` at that SHA and verify that the bucket holds
   its evidence for all four environments. The bootstrap certificate
   also binds the hosted lint and check evidence.
2. Dispatch `distribute-binaries.yml` on main with `mode=bootstrap`. Record
   the successful run ID and verify its head equals the merged SHA. Its
   bundle and smoke reports prove the five builds, including command
   compatibility. This run publishes no assets.
3. Dispatch `evidence-client-bootstrap.yml` on main with that
   `bundle-run-id`. Verify its head and retain its certificate. Its protected
   job publishes `evidence-client-cli-v0.1.0`. Check asset publication
   separately. To recover an existing tag, use `distribute-binaries.yml`
   with `mode=recover` and the same certificate and bundle provenance.
4. Generate a candidate pin from the published assets as shown below. Install
   through the pinned action on macOS, Linux, and native Windows. Run the
   installer with Linux Python inside WSL2 and verify the installed Linux
   binary there with no Rust toolchain. Record version and compatibility
   for each environment.
5. Merge the generated pin separately. Record the bootstrap SHA, build and
   publication run IDs, certificate, five asset digests, and installation
   receipts. These are live receipts and remain outstanding until observed.

## Pin a newly published release

From the repository root, use the verified bootstrap SHA and distribution
bundle run ID from steps 1 and 2.

```sh
tag=evidence-client-cli-v0.1.0
repo=yankeeinlondon/rusty-biscuit
downloads=$(mktemp -d)
gh api "repos/$repo/releases/tags/$tag" > "$downloads/release.json"
gh release download "$tag" --repo "$repo" --dir "$downloads" \
  --pattern distribution-provenance.json --pattern 'evidence-client-cli-*.tar.xz' --pattern 'evidence-client-cli-*.zip'
gh run download "$bundle_run_id" --repo "$repo" --dir "$downloads" \
  --name distribution-smoke-aarch64-apple-darwin
git fetch origin "refs/tags/$tag:refs/tags/$tag"
commit=$(git rev-parse "$tag^{commit}")
test "$commit" = "$bootstrap_sha"

python3 scripts/ci/evidence_client_pin.py generate \
  --provenance "$downloads/distribution-provenance.json" --compatibility "$downloads/compatibility.json" \
  --release "$downloads/release.json" --commit "$commit" --archives "$downloads" \
  --out "$downloads/evidence-client-pin.json"
python3 scripts/ci/evidence_client_pin.py check "$downloads/evidence-client-pin.json"
```

`generate` refuses (exit 2, naming the document and field) unless:

- the provenance is for `evidence-client-cli` from the canonical repository,
  and its version, tag, and commit match `--commit` and each other;
- the Release is published (not a draft) in the canonical repository, under
  the same tag;
- the Release's `distribution-provenance.json` asset has the size and
  SHA-256 of the provenance file given;
- all five archives are in both the provenance and the Release, with the
  same size and SHA-256 in each, and the local downloads match both;
- the compatibility document's `client_version` is the release version.

The output is canonical JSON (sorted keys, two-space indent, trailing
newline), so generating it twice from the same files gives the same bytes.
Run the binary on every environment before committing the pin, so a broken
asset is found before CI installs it.

## Install by hand

Outside a workflow, give an install root, and optionally a pin:

```sh
python3 .github/actions/setup-evidence-client/install.py --dest ~/.cache/tools
```

It prints the installed path. `GITHUB_PATH` and `GITHUB_ENV` are written
only when those variables are set, as they are inside a workflow.
