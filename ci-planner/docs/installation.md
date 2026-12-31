# Installing the planner in CI

GitHub Actions jobs install one published `ci-planner` release, chosen by a
committed pin and verified byte for byte, and checked for compatibility,
before it plans anything. The `ci.yml` scope and promotion jobs and release
publication run the action.

> **Not yet live.** The action, the installer, and the pin generator are
> built and tested, but no pin is committed yet. Until one is, the scope job
> builds the planner from its own checkout and the other jobs fail at the
> install step. The pin can only be generated from a published
> `ci-planner-cli` release, which needs the package's first release from
> `main` ([Pin the first release](operations.md#pin-the-first-release)).
> Updating the pin later, and recovering from a bad release or pin, are in
> [Operating the CI planner](operations.md#the-pinned-planner).

Some background terms:

- A **composite action** is a reusable list of workflow steps kept in the
  repository; a job runs it with `uses: ./.github/actions/<name>`.
- A **release asset** is a file attached to a GitHub Release, downloadable
  from `https://github.com/<owner>/<repo>/releases/download/<tag>/<name>`.
- A **target** is the platform a binary is built for, such as
  `x86_64-unknown-linux-gnu`.
- The **tool cache** is a runner directory (`RUNNER_TOOL_CACHE`) for
  installed tools.
- The **compatibility report** is the one-line JSON document
  `ci-planner compatibility --json` prints: which plan generations the
  planner reads and writes, the versions of the transport documents it
  exchanges with `evidence-client`, and digests of its gate-input policy and
  selection code.

## What you can do

| Task | How |
|---|---|
| Use the planner in a job | add the `setup-ci-planner` step (below) |
| Check a pin | `python3 scripts/ci/ci_planner_pin.py check [PIN]` |
| Pin a newly published release | `python3 scripts/ci/ci_planner_pin.py generate ...` |
| Install by hand, outside a workflow | `python3 .github/actions/setup-ci-planner/install.py --dest <dir> --pin <pin>` |

## Use the planner in a job

Check out the repository, then add the step. Afterwards `ci-planner` is on
`PATH`, and `BISCUIT_CI_PLANNER` holds its absolute path.

```yaml
- uses: actions/checkout@v5
  with:
    persist-credentials: false
- name: Set up the CI planner
  uses: ./.github/actions/setup-ci-planner
- run: '"$BISCUIT_CI_PLANNER" compatibility --json'
```

The action has two optional inputs:

| Input | Default | Meaning |
|---|---|---|
| `pin` | `.github/ci/ci-planner-pin.json` of the checkout holding the action | the pin file to install from |
| `token` | `github.token` | sent as the download's `Authorization` header and never printed |

The default pin is found relative to the action itself, so a job that checks
the repository out into a subdirectory installs that checkout's pin:

```yaml
- uses: ./current/.github/actions/setup-ci-planner   # reads current/.github/ci/ci-planner-pin.json
```

The step needs Python 3.10 or later and nothing else: no Rust toolchain, no
other action. It runs on Linux and macOS runners only. On a Windows runner it
fails at once with `no Windows asset`, because the planner ships no Windows
build: native Windows jobs build it from source, and a WSL2 job runs
`install.py` with the guest's Linux Python, which installs the x86_64 Linux
asset.

## What the step does

```mermaid
flowchart LR
    pin[Read and validate the pin] --> target[Pick this runner's target]
    target --> download[Download that one asset]
    download --> verify[Check size and SHA-256]
    verify --> extract[Extract allowed members only]
    extract --> run[Run --version and compatibility --json]
    run --> path[Add to PATH and set BISCUIT_CI_PLANNER]
    pin -. invalid or missing .-> fail[Step fails]
    target -. Windows .-> fail
    download -. 404 or network error .-> fail
    verify -. mismatch .-> fail
    extract -. refused member .-> fail
    run -. mismatch .-> fail
```

Every arrow to "Step fails" exits 1 with one message whose first words name
the failure. Nothing is skipped and nothing is built instead: the job stops
before it can emit a plan.

### The runner's target

The target comes from the Python interpreter's own platform, not from
`RUNNER_OS`, so a step running inside a WSL2 guest gets the Linux asset.

| Platform | CPU | Target |
|---|---|---|
| Linux, including WSL2 | x86_64 | `x86_64-unknown-linux-gnu` |
| Linux, including WSL2 | arm64 | `aarch64-unknown-linux-gnu` |
| macOS | arm64 | `aarch64-apple-darwin` |
| macOS | x86_64 | `x86_64-apple-darwin` |
| Windows | any | none: fails with `no Windows asset` |

Anything else, such as Linux on riscv64, fails with `unsupported runner`. The
Linux assets need glibc 2.35 or later (Ubuntu 22.04), and the macOS assets
need macOS 15; these are the floors of every distributed package (see
[Distributing prebuilt binaries](../../docs/distribution.md#2-supported-platforms)).

### What an archive may contain

Each archive is a `.tar.xz` holding one directory, `ci-planner-cli-<target>/`.
The only files allowed in it are the `ci-planner` binary and `LICENSE`,
`README.md`, `SOURCE.txt`, `THIRD-PARTY-NOTICES.md`, and `CHANGELOG.md`. Any
other member, a `..` or absolute path, a symbolic or hard link, a device, a
nested directory, or a duplicate refuses the whole archive before anything is
written. A root directory naming a different target fails as `wrong target`.

### Where it installs, and reruns

The binary lands in `<tool cache>/ci-planner/<version>/<target>/`. A
`<target>.complete` file beside that directory records the archive's and the
binary's SHA-256; it is written last, so a directory without it is
unfinished.

- A later run that finds a complete install whose binary still matches
  reuses it without downloading, after the same `--version` and
  compatibility checks.
- A directory without the record, or whose binary has changed, and any
  `.<target>.partial-*` or `.<target>.download-*` left by a crashed run, is
  removed and installed again.

### Failure messages

| Message starts with | Meaning |
|---|---|
| `invalid pin` | the pin is missing, is not one JSON value, or a field is wrong; the message names the field, for example `compatibility.plan_read` |
| `no Windows asset` | the step ran on Windows, for which no planner asset is released |
| `unsupported runner` | no asset is released for this platform |
| `asset unavailable` | the download answered an HTTP error (such as 404) or could not connect |
| `size mismatch`, `digest mismatch` | the downloaded bytes are not the pinned ones |
| `wrong target`, `archive refused` | the archive holds another target's files or a member outside the allowlist |
| `version mismatch` | `ci-planner --version` did not print `ci-planner <pinned version>` |
| `compatibility mismatch` | `ci-planner compatibility --json` did not print exactly the pinned report |
| `binary unusable` | the binary could not run or exited non-zero |

The compatibility check compares the two reports as canonical JSON (sorted
keys, no whitespace), so a report that differs only in key order matches, but
`true` never matches `1`.

## The pin

`.github/ci/ci-planner-pin.json` names one published release. It is generated
from that release and never edited by hand.

```json
{
  "kind": "ci_planner_pin",
  "schema_version": 1,
  "package": "ci-planner-cli",
  "command": "ci-planner",
  "version": "0.1.0",
  "tag": "ci-planner-cli-v0.1.0",
  "repository": "yankeeinlondon/rusty-biscuit",
  "commit": "<40-hex source commit>",
  "release_id": 123456789,
  "provenance": {"name": "distribution-provenance.json", "sha256": "<64 hex>"},
  "compatibility": {
    "kind": "ci_planner_compatibility", "schema_version": 1, "planner_version": "0.1.0",
    "plan_read": [10, 11, 12, 13, 14, 15], "plan_write": [10, 11, 12, 13, 14, 15], "plan_default_write": 14,
    "context_version": 1, "envelope_version": 1, "conflict_version": 1, "inbox_protocol": 2,
    "gate_input_policy_version": 2, "gate_input_policy_sha256": "<64 hex>",
    "build_key_version": 1, "implementation_sha256": "<64 hex>"
  },
  "assets": {
    "x86_64-unknown-linux-gnu": {"name": "ci-planner-cli-x86_64-unknown-linux-gnu.tar.xz",
                                 "size": 4194304, "sha256": "<64 hex>"},
    "...": "one entry for each of the four targets"
  }
}
```

Every field is required and no other field is allowed. Duplicate keys and
trailing content are refused. `compatibility` is exactly what the binary's
`ci-planner compatibility --json` prints, and must also hold its own rules:
`planner_version` is the pinned version, `plan_read` and `plan_write` are
non-empty ascending lists, every written generation is also read, and
`plan_default_write` is one of the written generations.

## Pin a newly published release

From the repository root, once `ci-planner-cli-v<version>` is published.
`$distribution_run_id` is the distribution run that built that release; its
smoke artifact holds the `compatibility --json` output the build captured.

```sh
tag=ci-planner-cli-v0.1.0
repo=yankeeinlondon/rusty-biscuit
downloads=$(mktemp -d)
gh api "repos/$repo/releases/tags/$tag" > "$downloads/release.json"
gh release download "$tag" --repo "$repo" --dir "$downloads" \
  --pattern distribution-provenance.json --pattern 'ci-planner-cli-*.tar.xz'
gh run download "$distribution_run_id" --repo "$repo" --dir "$downloads" \
  --name distribution-smoke-aarch64-apple-darwin
git fetch origin "refs/tags/$tag:refs/tags/$tag"
commit=$(git rev-parse "$tag^{commit}")

python3 scripts/ci/ci_planner_pin.py generate \
  --provenance "$downloads/distribution-provenance.json" --compatibility "$downloads/compatibility.json" \
  --release "$downloads/release.json" --commit "$commit" --archives "$downloads" \
  --out .github/ci/ci-planner-pin.json
python3 scripts/ci/ci_planner_pin.py check
```

`generate` refuses (exit 2, naming the document and field) unless:

- the provenance is for `ci-planner-cli` from the canonical repository, and
  its version, tag, and commit match `--commit` and each other;
- the Release is published (not a draft) in the canonical repository, under
  the same tag;
- the Release's `distribution-provenance.json` asset has the size and SHA-256
  of the provenance file given;
- exactly the four macOS and GNU Linux archives are in both the provenance
  and the Release, with the same size and SHA-256 in each, and the local
  downloads match both;
- neither document lists a Windows archive or a package-manager asset (a
  Homebrew formula, an npm package, or a Python wheel), or any other file an
  assets-only release does not carry;
- the compatibility report parses, holds the rules above, and its
  `plan_read`, `plan_write`, `plan_default_write`, `context_version`,
  `envelope_version`, and `conflict_version` are the ones this checkout's
  planner advertises.

The checkout's advertised generations are read from source, so generating a
pin needs no Rust toolchain: the plan generations from
`scripts/ci/schema.py`, and the three transport versions from the generation
table in `evidence-client/lib/src/contracts.rs`. For example, a release whose
report says `"context_version": 1` cannot be pinned into a checkout whose
table says `ci_planning_context` is version 2:

```text
ci_planner_pin: invalid input: compatibility.json: context_version: is 1, but this checkout's planner advertises 2
```

The output is canonical JSON (sorted keys, two-space indent, trailing
newline), so generating it twice from the same files gives the same bytes.
Run the installed binary on Linux, macOS, and inside WSL2 before committing
the pin, so a broken asset is found before CI installs it.

## Install by hand

Outside a workflow, give an install root and a pin:

```sh
python3 .github/actions/setup-ci-planner/install.py --dest ~/.cache/tools --pin pin.json
```

It prints the installed path. `GITHUB_PATH` and `GITHUB_ENV` are written only
when those variables are set, as they are inside a workflow.
