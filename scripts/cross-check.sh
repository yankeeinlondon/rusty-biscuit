#!/usr/bin/env bash
# Cross-OS pre-push smoke: run one package's L1 suite on the standing
# build-host clones (real Linux, native Windows, WSL2, macOS) against the
# LOCAL tree — committed-but-unpushed and uncommitted changes included.
#
# Hosts come from the environment, never from the script: BUILD_LINUX,
# BUILD_WIN, BUILD_WSL, and BUILD_MACOS name the SSH destinations (an alias
# from ~/.ssh/config or user@host). Setting a variable is how a machine
# declares that host is available; an unset variable means "no such host
# here".
#
# `--os all` (the default) means every declared OS EXCEPT the one this
# script is running on: the local suite already covers the local OS. An
# explicit `--os <name>` runs that one OS even when it matches the local one.
#
# Sync model: the local tree — tracked changes and untracked, non-ignored files
# alike — is committed locally as one throwaway commit over the nearest base the
# remote can fetch (origin/<current-branch> if pushed, else origin/main, or
# HEAD itself when that remote ref already contains it), and that commit
# object is shipped as a `git bundle`. A clean checkout of a fetchable HEAD
# therefore ships nothing and tests HEAD itself, the commit its capture binds. Every host checks out that
# exact revision, clean. The developer's branch, index, and stash stack are
# untouched, and no push is required. See "THE TESTED REVISION" below for why a
# patch applied over the base cannot serve here.
#
# Layout: nothing about a host's disk is assumed here. Each host keeps one
# standing clone per originating checkout, at
# `<coding dir>/<local host>--<worktree>/rusty-biscuit`, where the coding dir is
# the HOST's `CODING_DIR` (read from its login environment), else `~/coding`
# (`%USERPROFILE%\coding` on Windows), and `<worktree>` is the local linked
# worktree's directory name, or `main` for the main checkout. The path is
# resolved over SSH before anything is shipped. Separate checkouts therefore
# never share a clone or its target dir.
#
# Clone pruning: before any leg starts, each selected host retires the clones
# that are no longer needed: this host's clones whose worktree no longer exists
# here, and any clone with no run in CROSS_CHECK_MAX_AGE_DAYS (default 3) days.
# The rules live in `cross-check-hosts.sh`; `just cross-check-refresh` applies
# them to every declared host on demand, with a before/after space report.
#
# Concurrency: two runs from the same checkout still share a clone. Each remote
# run holds that clone's lock (`<clone dir>/.cross-check.lock`, a directory
# created atomically) for the whole reset/checkout/test sequence, so
# overlapping runs queue instead of clobbering it. A waiter prints the lock
# owner and gives up after 30 minutes with exit 75. A lock left behind by a
# dead run is reported, never removed by this script.
#
# Execution model: every host runs the suite the way CI runs it, as a
# producer/consumer pair rather than one `cargo nextest run`.
#
#   1. a resolved plan is computed HERE, once, for the tested revision and
#      shipped with the bundle; the planned build key in it is the key CI
#      computes for that same head;
#   2. on the host, `ci-build produce` writes the archive, its sidecars, and a
#      manifest for exactly that key, and the `ci-build` verifier is staged
#      beside them as CI stages it;
#   3. the archive, manifest, sidecars, and verifier are moved into a directory
#      the consumer owns — the transfer, on one host — and a SECOND checkout is
#      materialized as a `git worktree` at another path;
#   4. `just _ci_build_verify` refuses a mismatched, corrupt, or incompatible
#      input before anything is extracted;
#   5. the producer's target directory is hidden and the canonical tier recipe
#      runs in archive mode, so anything that bakes a build-host path at compile
#      time (`env!("CARGO_BIN_EXE_*")`) fails here exactly as it fails in CI.
#
# The `--os wsl` leg produces the `ubuntu-latest` record and consumes it as
# `wsl2-ubuntu`, which is the same record and the same key CI's Linux producer
# writes. It does not prove the machine-to-machine transfer — that edge is
# CI's, and `_wsl-ci.yml` is where it is proven; what this proves is the
# archive contract and relocation on a real WSL2 guest.
#
# Execution mode. `--mode native|archive` applies to every selected leg, and is
# checked against what each leg's transport supports before any host is
# contacted (exit 2 for an unknown or unsupported mode):
#
#   (no --mode)     archive on every host, as above. A Cargo build flag
#                   (--features, --all-features, --no-default-features)
#                   instead selects the older native path (`cargo nextest
#                   run`) for every host: the plan's declared feature
#                   arguments ARE the archive's, so an override would change
#                   the build key. That path is announced, captures nothing,
#                   and publishes nothing.
#   --mode archive  the archive sequence above, wherever it is supported. A
#                   Cargo build flag is a usage error (exit 2).
#   --mode native   the repository's native recipes (`just _expected_manifest`
#                   and `just _test`, with the plan's feature arguments) in the
#                   standing clone itself, natively on every host: PowerShell
#                   and the Windows toolchain on native Windows, never a WSL
#                   process. WSL2 is an archive-only environment, so its
#                   native leg is always smoke. Feature flags are passed
#                   through, and the leg is smoke unless they are exactly the
#                   plan's.
#
# A test filter never makes a run qualify unless it is the planner's own
# narrowing: `BISCUIT_TEST_NARROW` (a planned cell's `test_filter`) is
# forwarded to every leg like the L1 recipe reads it, and the capture records
# it as the run's filter. `BISCUIT_TEST_SELECTORS` (the same cell's
# `selectors`, a JSON array) goes with it into the expected-test listing. The
# plan resolved here covers the whole workspace and narrows nothing, so a
# narrowed leg is feedback: its result matches no cell of that plan. Forwarded nextest arguments are recorded as a filter
# no plan names, so a run that uses them is smoke.
#
# The remote run never reads the developer's `~/.config`. On the WSL guest
# that directory is a CIFS mount of the Synology NAS, and when the NAS is down
# `git` dies on its global config and cargo's package-file listing (gitoxide,
# honoring the global excludes at `$XDG_CONFIG_HOME/git/ignore`) dies with
# "Host is down" — before a single test runs (2026-09-10). The Unix preamble
# therefore sets GIT_CONFIG_GLOBAL=/dev/null (fetch/reset/clean/checkout need
# no identity) and points XDG_CONFIG_HOME at an empty local directory. It also
# sets the UTF-8 locale hosted CI runs with (`LANG=C.UTF-8`, `LC_ALL` unset),
# since a `LANG=C` host selects ASCII glyph fallbacks in terminal output.
# Both preludes (Unix and the Windows PowerShell script) set
# PYTHONDONTWRITEBYTECODE=1 for the whole run, as the hook does for its gates
# and the hosted producers do: tests and companion suites run repository
# Python, and the `__pycache__` it would write is an ignored path outside the
# declared outputs, which makes the after capture nonreusable.
#
# Capture. Every archive or `--mode native` leg records the facts of its run
# AT THE REMOTE, before teardown: the host builds the tested revision's own
# `evidence-client` and runs `capture begin` twice in the checkout the tests
# read, once before the tests and once after them. Each call writes a session
# (`session.json` and the plan copy) that binds the plan, the cell, the mode,
# the filter and feature override, the retry predecessor, and the checkout's
# HEAD/tree/index/tracked/untracked/ignored checks, and records the host's own
# Sniff classification (OS, WSL2, architecture); its ID is printed as a
# `cross-check-capture-before:` / `-after:` marker. The remote also prints its
# Rust version and flags, the archive verdict and SHA-256 once `ci-build`
# verified it, and copies the verified build manifest. All of it travels with
# the staged reports. A client that cannot be built, or a capture that fails,
# never stops the tests; the leg is then reported as capturing nothing.
#
# Companion suites. When the plan's cell for a captured Unix leg names
# companion suites (the registry attaches them to `ubuntu-latest` only, so
# today only the Linux leg has any), the remote runs them after the Rust
# tier and before the after capture, through the runner CI uses
# (`scripts/ci/companion_suites.py --install-node`, which first installs the
# pnpm workspace with `pnpm install --frozen-lockfile` when a suite needs
# Node). Their results travel with the staged reports as
# `companions/<package>-L1.json`, and the publisher records them with the
# cell's proof. A suite that fails, or a missing tool, leaves the cell
# recorded but not reusable; it does not fail the leg. The native Windows
# leg runs none, so a cell there that owed one would stay unproved. Every
# capture declares the workspace's `node_modules` directories as outputs.
#
# A finished leg is offered for publication the moment it ends, before the
# next leg starts, so proof from an earlier leg survives a later failure or
# interruption. Each host builds the expected-test manifest (`just
# _expected_manifest`) before the tests, exactly as CI's producers do, and
# keeps its staging directory until this script has fetched it. The judging
# runs HERE, over the fetched files, because the native Windows rig has no
# usable `python3`: `completion.py` must find every expected test reported,
# and the publisher the evidence authority names (from `evidence_client.py
# activation`, read once per run) decides:
#
#   `r2`/`paused`  `evidence-client publish-receipt --kind rig --repo .` (the
#                  checkout whose `completion.py` certifies the leg) judges the
#                  leg by its captured facts alone, for whichever environment
#                  it ran: the before session must be reusable, the after
#                  session unchanged and clean, the archive verified. `r2`
#                  submits public Git proof; `paused` keeps the leg as a local
#                  pending bundle (exit 4) and uploads nothing. The activation
#                  picks the plan generation and `--proof-writes`; when it
#                  refuses writes, no leg is offered to the client at all.
#                  The leg's scope follows its head, not this script: `main`
#                  when `origin/main` reaches it, else the current branch
#                  (`--branch`), and none for a detached checkout.
#   `notes`        the frozen legacy path: `observation_notes.py
#                  publish-receipt --kind rig`, for archive-mode `wsl` and
#                  `windows` legs only, from the tree/dirty/filter markers.
#
# The proof directory (`$BISCUIT_CI_EVIDENCE_DIR`, default
# `~/.rusty-biscuit/ci-evidence/<head>/<environment>/<package>-L1-<run id>/`) is
# the observation's `report_dir`. A completed failure is published as a failing
# observation; an incomplete or interrupted leg publishes nothing. Every run
# that does not qualify — a tree that is not the outgoing head's, a dirty or
# changed remote checkout, an unplanned filter or feature set, a native WSL2
# run, a missing capture, a failed manifest — prints the reason and publishes
# nothing: this script ships the developer's LOCAL tree, uncommitted work
# included, so most of its runs test something no head names.
#
# Exit status: 0 only when every selected leg passed; 75 from a host means its
# rig lock is held (reported as BUSY, nothing ran); an interrupt (Ctrl-C, TERM)
# ends the script nonzero, records nothing for the interrupted leg, and leaves
# every observation already published in place.
#
# BISCUIT_TEST_REQUIRED_BACKENDS is forwarded from the caller's environment to
# every remote run when set. Without it a Level 2 test whose backend is absent
# on the host skips, and nextest prints PASS in ~0.02 s — indistinguishable
# from evidence unless you read the duration. Name the backend you expect
# (e.g. `BISCUIT_TEST_REQUIRED_BACKENDS=tmux just cross-check --os wsl …
# --features terminal-tests level2_`) and the skip becomes a failure.
#
# The standing clones and their target dirs persist between runs so compile
# caches are warm, until the pruning rules above retire them.
#
# Usage:
#   scripts/cross-check.sh [--os linux|windows|wsl|macos|all] [--mode native|archive] <package> [nextest args...]
set -euo pipefail

LOCK_WAIT_SECS=1800
SCP=(scp -q -o BatchMode=yes -o ConnectTimeout=15)
SCP_TREE=(scp -q -r -o BatchMode=yes -o ConnectTimeout=15)

# The host table (HOST, VAR, ORDER, SSH), the calling host's identity, host
# selection, and the clone-pruning rules `cross-check-refresh.sh` shares.
# shellcheck source=cross-check-hosts.sh
source "$(dirname "${BASH_SOURCE[0]}")/cross-check-hosts.sh"

# Which plan environment each host IS, and which native producer owns its
# archive. Mirrors `.github/ci/environments.json`: only the WSL2 guest consumes
# another environment's record.
declare -a ENVIRONMENT=([linux]=ubuntu-latest [windows]=windows-latest [wsl]=wsl2-ubuntu [macos]=macos-latest)
declare -a PRODUCER=([linux]=ubuntu-latest [windows]=windows-latest [wsl]=ubuntu-latest [macos]=macos-latest)
# Each host's clone directory, resolved on that host (`prepare_host`).
declare -a CLONE_DIR=("" "" "" "")

shell_args() {
    local arg
    for arg in "$@"; do printf '%q ' "$arg"; done
}

powershell_args() {
    # Held in a variable: Bash 3.2 (macOS) keeps the backslashes of an escaped
    # quote in a replacement.
    local arg quote="'"
    for arg in "$@"; do
        arg="${arg//${quote}/${quote}${quote}}"
        printf "'%s' " "$arg"
    done
}

# The modes each leg's transport can execute, and the environments that run
# only a verified archive (a native leg there is smoke). Mirrors
# `.github/ci/environments.json`'s `archive_only`.
declare -a MODES=([linux]="archive native" [windows]="archive native" [wsl]="archive native" [macos]="archive native")
declare -a ARCHIVE_ONLY=([linux]=0 [windows]=0 [wsl]=1 [macos]=0)

# The legacy `notes` publisher's own contract: it records archive-mode WSL2
# and native-Windows legs only, from the tree/dirty/filter markers. Every other
# authority judges a leg by its captured facts instead.
notes_records() {
    [[ "${mode}" == "archive" ]] && [[ "$1" == "wsl" || "$1" == "windows" ]]
}

os_sel="all"
mode_sel=""
package=""
extra_args=()
while (($# > 0)); do
    case "$1" in
        --os) shift; os_sel="${1:?--os needs linux|windows|wsl|macos|all}" ;;
        --os=*) os_sel="${1#--os=}" ;;
        --mode) shift; mode_sel="${1:?--mode needs native|archive}" ;;
        --mode=*) mode_sel="${1#--mode=}" ;;
        --host | --host=*)
            echo "cross-check: --host was renamed to --os (linux|windows|wsl|macos|all)" >&2
            exit 2
            ;;
        -h | --help)
            awk 'NR > 1 && !/^#/ { exit } NR > 1 { sub(/^# ?/, ""); print }' "$0"
            exit 0
            ;;
        -*)
            if [[ -z "${package}" ]]; then
                echo "cross-check: unknown flag $1" >&2
                exit 2
            fi
            extra_args+=("$1")
            ;;
        *)
            if [[ -z "${package}" ]]; then package="$1"; else extra_args+=("$1"); fi
            ;;
    esac
    shift
done
if [[ -z "${package}" ]]; then
    echo "cross-check: a package name is required (e.g. 'just cross-check biscuit-file')" >&2
    exit 2
fi
case "${mode_sel}" in
    "" | native | archive) ;;
    *)
        echo "cross-check: unknown --mode '${mode_sel}' (native|archive)" >&2
        exit 2
        ;;
esac
select_hosts cross-check "${os_sel}"
if [[ -n "${mode_sel}" ]]; then
    for os in "${ORDER[@]}"; do
        [[ -n "${want[${os}]:-}" ]] || continue
        if [[ " ${MODES[${os}]} " != *" ${mode_sel} "* ]]; then
            echo "cross-check: --mode ${mode_sel} is not supported by the ${os} transport (it runs: ${MODES[${os}]})" >&2
            exit 2
        fi
    done
fi

# Without an explicit mode, Cargo build flags decide it. In archive mode the
# plan's declared feature arguments are already baked into the archive and
# honoring an override here would change the build key the run reports, so a
# caller who passes one gets the older native path for every host instead —
# announced, uncaptured, and never publishable as evidence.
build_flags=()
run_args=()
take_next=0
for arg in ${extra_args[@]+"${extra_args[@]}"}; do
    if ((take_next)); then build_flags+=("${arg}"); take_next=0; continue; fi
    case "${arg}" in
        --features) build_flags+=("${arg}"); take_next=1 ;;
        --features=* | --all-features | --no-default-features) build_flags+=("${arg}") ;;
        *) run_args+=("${arg}") ;;
    esac
done
# `captured` legs run under `capture begin` and can be published; only the
# implicit build-flag fallback is neither.
mode="archive"
captured=1
if [[ "${mode_sel}" == "archive" ]] && ((${#build_flags[@]} > 0)); then
    echo "cross-check: --mode archive runs the archive's own features; ${build_flags[*]} needs --mode native" >&2
    exit 2
elif [[ -n "${mode_sel}" ]]; then
    mode="${mode_sel}"
elif ((${#build_flags[@]} > 0)); then
    mode="native"
    captured=0
fi

# Forwarded verbatim into each remote script, so it is validated here rather
# than quoted for two shells: comma-separated backend identifiers only.
required_backends="${BISCUIT_TEST_REQUIRED_BACKENDS:-}"
if [[ -n "${required_backends}" && ! "${required_backends}" =~ ^[A-Za-z0-9_,-]+$ ]]; then
    echo "cross-check: BISCUIT_TEST_REQUIRED_BACKENDS must be comma-separated backend names, got: ${required_backends}" >&2
    exit 2
fi

# A planner-narrowed filter, forwarded the way the L1 recipe reads it. It is a
# nextest filterset, quoted per shell when the remote script is generated; a
# line break could not survive either quoting, so it is refused.
narrow="${BISCUIT_TEST_NARROW:-}"
if [[ "${narrow}" == *$'\n'* || "${narrow}" == *$'\r'* ]]; then
    echo "cross-check: BISCUIT_TEST_NARROW must be one line" >&2
    exit 2
fi
# The narrowed cell's selectors, which the remote listing records.
selectors="${BISCUIT_TEST_SELECTORS:-}"
if [[ -n "${selectors}" ]]; then
    if [[ -z "${narrow}" ]]; then
        echo "cross-check: BISCUIT_TEST_SELECTORS needs the BISCUIT_TEST_NARROW filter it describes" >&2
        exit 2
    fi
    if ! selectors="$(jq -ce 'select(type == "array" and length > 0)' <<< "${selectors}" 2> /dev/null)" \
        || [[ "${selectors}" == *$'\n'* ]]; then
        echo "cross-check: BISCUIT_TEST_SELECTORS must be one non-empty JSON array" >&2
        exit 2
    fi
fi
# What the capture records as the run's filter: the narrowing, or the
# forwarded nextest arguments, which no plan names.
capture_filter=""
if ((${#run_args[@]} > 0)); then
    capture_filter="nextest arguments: ${run_args[*]}"
elif [[ -n "${narrow}" ]]; then
    capture_filter="${narrow}"
fi

# `_storage_preflight` refuses a Windows host below its Cargo-target floor. An
# archive consumer compiles nothing, so a bounded override is sometimes the
# honest answer on a rig whose free space is held by something unrelated — but
# it is the CALLER's decision, forwarded verbatim, never this script's default.
min_free_gib="${BISCUIT_BUILD_MIN_FREE_GIB:-}"
if [[ -n "${min_free_gib}" && ! "${min_free_gib}" =~ ^[0-9]+$ ]]; then
    echo "cross-check: BISCUIT_BUILD_MIN_FREE_GIB must be a non-negative integer, got: ${min_free_gib}" >&2
    exit 2
fi

cd "$(git rev-parse --show-toplevel)"
origin_url="$(git remote get-url origin)"
branch="$(git rev-parse --abbrev-ref HEAD)"
if git rev-parse --quiet --verify "origin/${branch}" > /dev/null; then
    base_ref="origin/${branch}"
else
    base_ref="origin/main"
fi
base_sha="$(git rev-parse "${base_ref}")"
# HEAD itself is the nearest fetchable base when the remote ref already holds
# it, so a clean checkout tests HEAD, not a synthetic commit with HEAD's tree.
if [[ "$(git rev-parse HEAD)" != "${base_sha}" ]] && git merge-base --is-ancestor HEAD "${base_sha}" 2> /dev/null; then
    base_ref="HEAD"
    base_sha="$(git rev-parse HEAD)"
fi

# Per-run identity: names the shipped files on the host (unique, so two runs
# can stage concurrently before one of them wins the lock) and labels the lock.
calling_host_identity
run_id="${short_host}-$$-$(date +%s)"
clone_offset="${origin_host}--${worktree}"
owner="${USER:-unknown}@${short_host} ${branch} ${base_sha:0:9} started $(date -u +%Y-%m-%dT%H:%M:%SZ)"
# The branch a leg of a head `origin/main` does not reach records under
# (`publish-receipt --branch`); the client decides the scope from where the
# head is, and a detached checkout names none.
branch_scope=()
if [[ "${branch}" != "HEAD" ]]; then
    branch_scope=(--branch "refs/heads/${branch}")
fi

# THE TESTED REVISION
#
# `ci-build produce` binds an archive to `plan.head` and refuses any checkout
# whose `HEAD` differs or whose tracked tree is dirty (`build-source-mismatch`).
# Shipping a patch and applying it over the base therefore cannot work: the
# host's HEAD would be the base and its tree would be dirty, while the plan
# named something else. So this run's tested content is committed HERE, once,
# as a real commit object, and that object — not a patch — is what every host
# receives.
#
# The commit is built from a throwaway index: the base tree overlaid with the
# working tree's tracked changes and its untracked, non-ignored files, exactly
# the content the patch used to carry. The developer's branch, index, and stash
# stack are untouched, nothing is signed (signing would prompt), and the only
# ref created is deleted on exit.
#
# It is SHIPPED rather than recreated per host — a `git bundle` whose one
# prerequisite is the base every host already fetches — so all four hosts run
# the same commit id by construction, with no dependence on `git apply`, CRLF
# translation, or clean filters agreeing across Linux, macOS, and Windows.
#
# When the working tree matches the base exactly there is nothing to commit and
# the base IS the tested revision; no bundle is shipped.
work_dir="$(mktemp -d "${TMPDIR:-/tmp}/cross-check.XXXXXX")"
synthetic_ref="refs/cross-check/${run_id}"
trap 'rm -rf "${work_dir}"; git update-ref -d "${synthetic_ref}" 2> /dev/null || true' EXIT

index_file="${work_dir}/index"
GIT_INDEX_FILE="${index_file}" git read-tree "${base_sha}"
GIT_INDEX_FILE="${index_file}" git add --all
tested_tree="$(GIT_INDEX_FILE="${index_file}" git write-tree)"

bundle_file="${work_dir}/cross-check-${run_id}.bundle"
if [[ "${tested_tree}" == "$(git rev-parse "${base_sha}^{tree}")" ]]; then
    tested_revision="${base_sha}"
    bundle_file=""
    echo "cross-check: ${package} @ ${base_ref} (${base_sha:0:9}), no local changes"
else
    tested_revision="$(
        GIT_AUTHOR_NAME="cross-check" GIT_AUTHOR_EMAIL="cross-check@invalid" \
            GIT_COMMITTER_NAME="cross-check" GIT_COMMITTER_EMAIL="cross-check@invalid" \
            git -c commit.gpgsign=false commit-tree "${tested_tree}" \
            -p "${base_sha}" -m "cross-check ${run_id}"
    )"
    git update-ref "${synthetic_ref}" "${tested_revision}"
    git bundle create --quiet "${bundle_file}" "${base_sha}..${synthetic_ref}"
    changed="$(git diff --name-only "${base_sha}" "${tested_revision}" | wc -l | tr -d ' ')"
    echo "cross-check: ${package} @ ${base_ref} (${base_sha:0:9}) + ${changed} changed file(s)" \
        "as ${tested_revision:0:9}"
fi
resolved=""
for os in "${ORDER[@]}"; do
    [[ -n "${want[${os}]:-}" ]] && resolved+="${os}(${HOST[${os}]}) "
done
[[ -n "${skipped_local}" ]] && resolved+=" (${skipped_local} skipped: local OS)"
echo "os: ${resolved}  extra nextest args: ${extra_args[*]:-<none>}"

# The plan is resolved HERE and shipped, not recomputed on each host: one
# calculation is what makes every host report the same planned key, and the key
# is the planner's — computed through `ci-build` over the environment table's
# build contracts — not something this script invents. `--all` selects every
# package so a smoke run is never limited to what happens to be in scope.
plan_file="${work_dir}/cross-check-${run_id}-plan.json"
declare -a BUILD_KEY=("" "" "" "")
declare -a BUILD_ARTIFACT=("" "" "" "")
declare -a RETRY_OF=("" "" "" "")
# Each captured leg's evidence authority: the run's one activation reading.
declare -a AUTHORITY=("" "" "" "")
# What a `--mode native` leg passes to the native recipes: the override, or
# the plan's declared feature arguments for the package.
feature_args=()
# The activation (`evidence_client.py activation`) is read once per run,
# before the plan, so the authority, the plan generation, and the proof writes
# every leg uses come from one canonical main commit. An unreadable decision
# is `paused`, as an unreadable authority always was, and writes nothing.
EVIDENCE_AUTHORITY="paused"
PROOF_WRITES="legacy"
EVIDENCE_WRITES="false"
PLAN_GENERATION="14"
ACTIVATION_SUMMARY="refused (client-unavailable): the activation decision could not be read"
generation_args=()
if ((captured)); then
    activation_json="$(python3 scripts/ci/evidence_client.py activation 2> /dev/null)" || activation_json=""
    activation_fields="$(ACTIVATION_JSON="${activation_json}" python3 -c '
import json, os
try:
    d = json.loads(os.environ["ACTIVATION_JSON"])
    summary = "%s (%s): %s" % (d["state"], d["reason"], " ".join(d["detail"].split()))
    print("\t".join((d["authority"], d["proof_writes"], "true" if d["writes"] else "false",
                     str(d["plan_generation"]), summary)))
except Exception:
    pass
' 2> /dev/null)" || activation_fields=""
    if [[ -n "${activation_fields}" ]]; then
        IFS=$'\t' read -r EVIDENCE_AUTHORITY PROOF_WRITES EVIDENCE_WRITES PLAN_GENERATION ACTIVATION_SUMMARY \
            <<< "${activation_fields}"
    fi
    echo "evidence generations: ${ACTIVATION_SUMMARY}"
    # The planner's default generation is passed as no flag at all.
    [[ "${PLAN_GENERATION}" != "14" ]] && generation_args=(--plan-generation "${PLAN_GENERATION}")
    # Through the local launcher, which builds this checkout's `ci-planner`
    # first: the plan is calculated on this host only, and no rig needs one.
    if ! bash scripts/ci/ci-planner.sh calc select --all --resolved-plan \
        "${generation_args[@]+"${generation_args[@]}"}" \
        --base "${base_sha}" --head "${tested_revision}" > "${plan_file}"; then
        echo "cross-check: the resolved plan could not be calculated; nothing can name a build key" >&2
        exit 2
    fi
fi
if [[ "${mode}" == "native" ]] && ((captured)); then
    if ((${#build_flags[@]} > 0)); then
        feature_args=("${build_flags[@]}")
    else
        if [[ "$(jq --arg p "${package}" '[.packages[] | select(.package == $p)] | length' "${plan_file}")" != 1 ]]; then
            echo "cross-check: the plan names no single package ${package}, so it plans no feature arguments for it" >&2
            exit 2
        fi
        planned_features="$(jq -r --arg p "${package}" '.packages[] | select(.package == $p) | .test_args // ""' "${plan_file}")"
        read -r -a feature_args <<< "${planned_features}"
    fi
    echo "mode: native — the native recipes with ${feature_args[*]:-the default features}:"
    for os in "${ORDER[@]}"; do
        [[ -n "${want[${os}]:-}" ]] || continue
        if ((ARCHIVE_ONLY[${os}])); then
            printf '  %-8s smoke: %s runs only a verified archive\n' "${os}" "${ENVIRONMENT[${os}]}"
        else
            printf '  %-8s native %s\n' "${os}" "${ENVIRONMENT[${os}]}"
        fi
    done
elif [[ "${mode}" == "archive" ]]; then
    for os in "${ORDER[@]}"; do
        [[ -n "${want[${os}]:-}" ]] || continue
        producer="${PRODUCER[${os}]}"
        key="$(jq -r --arg p "${package}" --arg pr "${producer}" \
            '[.builds[] | select(.package == $p and .producer == $pr) | .key]
             | if length == 1 then .[0] else "" end' "${plan_file}")"
        if [[ -z "${key}" ]]; then
            echo "cross-check: the plan resolves no single ${producer} build for ${package}," >&2
            echo "  so ${os} cannot run an archive it can name. Re-run with --mode native" >&2
            echo "  to take the native path deliberately." >&2
            exit 2
        fi
        BUILD_KEY[${os}]="${key}"
        BUILD_ARTIFACT[${os}]="build-${package}-${producer}-${key}"
    done
    echo "mode: archive — planned keys:"
    for os in "${ORDER[@]}"; do
        [[ -n "${want[${os}]:-}" ]] || continue
        printf '  %-8s %s produced on %s, consumed as %s\n' \
            "${os}" "${BUILD_KEY[${os}]}" "${PRODUCER[${os}]}" "${ENVIRONMENT[${os}]}"
    done
else
    echo "mode: native — ${build_flags[*]} overrides the plan's declared features, so no"
    echo "  archive can carry the key this run would report; nothing here is publishable."
fi

# Prepare one host before any leg does work: apply the clone-pruning rules
# (`cross-check-hosts.sh`), then resolve and create this checkout's
# clone directory and record it in CLONE_DIR.
prepare_host() {
    local os="$1" host="${HOST[$1]}" dir
    prune_host cross-check "${os}" prepare "${clone_offset}" 0 || return 1
    dir="${PRUNED_CLONE_DIR}"
    if [[ "${os}" == "windows" && ! "${dir}" =~ ^[A-Za-z]:\\ ]] || [[ "${os}" != "windows" && "${dir}" != /* ]]; then
        echo "cross-check: could not resolve the clone directory on ${host} (got: '${dir}')" >&2
        return 1
    fi
    CLONE_DIR[${os}]="${dir}"
    echo "clone: ${host}:${dir}"
}

# Remote scripts are generated locally, shipped next to the bundle, and run in
# one SSH session each so the lock covers the whole sequence. Remote-side
# variables are escaped (\$); everything else is substituted here.

# The lock and clone sync shared by linux, wsl, and macos. `cleanup` is the
# single EXIT trap for the whole remote run; mode-specific steps append to
# `extra_cleanup` rather than installing their own trap.
unix_prelude() {
    cat <<EOF
set -euo pipefail
base=$(printf '%q' "$1")
repo="\$base/rusty-biscuit"
# Never touch the developer's ~/.config (a network mount on the WSL guest).
export GIT_CONFIG_GLOBAL=/dev/null
export XDG_CONFIG_HOME="\$base/.xdg-empty"
# An empty value overrides host Cargo config and cold-build cache shims.
export RUSTC_WRAPPER=""
export RUSTC_WORKSPACE_WRAPPER=""
mkdir -p "\$XDG_CONFIG_HOME"
# Hosted CI runners use a UTF-8 locale. A host whose shells run \`LANG=C\` (the
# Linux build host) makes terminal detection choose ASCII glyph fallbacks, so
# glyph assertions would go red there and nowhere else.
unset LC_ALL
export LANG=C.UTF-8
# No Python bytecode for the whole run: tests and companions run repository
# Python, and an ignored \`__pycache__\` in the checkout would fail the after
# capture, as the hook's gates avoid it too.
export PYTHONDONTWRITEBYTECODE=1
${required_backends:+export BISCUIT_TEST_REQUIRED_BACKENDS='${required_backends}'}
${min_free_gib:+export BISCUIT_BUILD_MIN_FREE_GIB='${min_free_gib}'}
${narrow:+export BISCUIT_TEST_NARROW=$(printf '%q' "${narrow}")}
${selectors:+export BISCUIT_TEST_SELECTORS=$(printf '%q' "${selectors}")}
lock="\$base/.cross-check.lock"
bundle="\$base/cross-check-${run_id}.bundle"
plan="\$base/cross-check-${run_id}-plan.json"
self="\$base/cross-check-${run_id}.sh"
# Until the lock is won only the shipped files are ours to remove; an
# interrupted waiter must not touch the holder's lock.
trap 'rm -f "\$bundle" "\$plan" "\$self"' EXIT
waited=0
until mkdir "\$lock" 2> /dev/null; do
    if [ "\$waited" -eq 0 ]; then
        echo "cross-check: waiting for lock on \$(hostname -s):\$base; held by: \$(cat "\$lock/owner" 2> /dev/null || echo unknown)"
    fi
    if [ "\$waited" -ge ${LOCK_WAIT_SECS} ]; then
        echo "cross-check: gave up after ${LOCK_WAIT_SECS}s; \$lock still held by: \$(cat "\$lock/owner" 2> /dev/null || echo unknown)" >&2
        echo "cross-check: if that run is dead its owner removes the lock by hand; never remove someone else's" >&2
        exit 75
    fi
    sleep 5
    waited=\$((waited + 5))
done
echo "${owner}" > "\$lock/owner"
extra_cleanup() { :; }
cleanup() {
    extra_cleanup
    rm -rf "\$lock" "\$bundle" "\$plan" "\$self"
}
trap cleanup EXIT
if [ ! -d "\$repo/.git" ]; then
    git clone --quiet '${origin_url}' "\$repo"
fi
cd "\$repo"
git fetch --quiet origin
git reset --quiet --hard
git clean -fdq
# The bundle's only prerequisite is the base the fetch above just supplied.
if [ -s "\$bundle" ]; then
    git fetch --quiet "\$bundle" '${synthetic_ref}'
fi
# Nothing is applied on top: a checkout that is not this revision, or is dirty,
# is what \`ci-build\` refuses, so it must fail here instead.
git checkout --quiet --detach '${tested_revision}'
EOF
}

unix_run_native() {
    cat <<EOF
cargo nextest run -p '${package}' --no-fail-fast $(shell_args ${extra_args[@]+"${extra_args[@]}"})
EOF
}

# What `pnpm install` writes in a checkout: the workspace root and every
# `pnpm-workspace.yaml` member, as the hook and the hosted captures declare
# them (`repo-deps`'s capture tests and `test_cross_check.py` pin the list
# to the workspace file).
NODE_OUTPUTS=(node_modules homelab/server/frontend/node_modules tools/evidence-store/node_modules
    tools/test-audit/node_modules)

# The companion suites the plan attaches to this leg's L1 cell, as a JSON
# array, selected as the hook selects them; `[]` for a leg that captures
# nothing or forwards a filter no plan names, since neither can be reused.
leg_companions() {
    local os="$1"
    if ! ((captured)) || ((${#run_args[@]} > 0)); then
        echo '[]'
        return 0
    fi
    jq -c --arg p "${package}" --arg e "${ENVIRONMENT[${os}]}" --arg f "${narrow}" '[.cells[]
        | select(.package == $p and .environment == $e and .gate == "L1" and (.test_filter // "") == $f)
        | (.companions // [])[] | .name | select(. != "archive-path-guard")] | unique' "${plan_file}"
}

# The same suites as `_expected_manifest` reads them. The listing must name
# what the plan attaches, or `completion.py` refuses the leg.
manifest_companions() {
    leg_companions "$1" | jq -r 'join(",")'
}

# The remote fragment that runs a leg's companion suites into the staged
# reports, after the tier and before the after capture, from the records the
# shipped plan carries on the leg's cell. Their outcome never
# changes the leg's exit status. The prelude's PYTHONDONTWRITEBYTECODE keeps
# their bytecode out of the checkout.
unix_run_companions() {
    local os="$1" suites
    suites="$(leg_companions "${os}")"
    [[ "${suites}" != "[]" ]] || return 0
    cat <<EOF
mkdir -p "\$reports/companions"
set +e
BISCUIT_FRONTEND_REQUIRED=1 BISCUIT_REQUIRE_CARGO=1 BISCUIT_REQUIRE_JUST=1 \\
    BISCUIT_REQUIRE_JQ=1 BISCUIT_REQUIRE_BASH=1 python3 scripts/ci/companion_suites.py --suites '${suites}' --environment '${ENVIRONMENT[${os}]}' --gate L1 \\
    --plan "\$plan" --package '${package}' --install-node --out "\$reports/companions/${package}-L1.json"
echo "cross-check-companions-exit: \$?"
set -e
EOF
}

# `capture begin`'s arguments for one leg, apart from the checkout and the
# staging directory, which only the remote knows.
capture_args() {
    local os="$1"
    local output
    local -a args=(--cell "${package}/${ENVIRONMENT[${os}]}/L1" --mode "${mode}"
        --isolation disposable-checkout --output target)
    for output in "${NODE_OUTPUTS[@]}"; do args+=(--output "${output}"); done
    [[ -n "${capture_filter}" ]] && args+=(--filter "${capture_filter}")
    ((${#build_flags[@]} > 0)) && args+=(--features "${build_flags[*]}")
    [[ -n "${RETRY_OF[${os}]}" ]] && args+=(--retry-of "${RETRY_OF[${os}]}")
    printf '%s\n' "${args[@]}"
}

# The Unix capture helpers every captured leg shares. `capture_tool` builds
# the tested revision's own `evidence-client` (before an archive leg hides the
# producer's target dir); `capture before|after` runs `capture begin` in the
# checkout the tests read and prints the session ID as a marker;
# `capture_stage` puts the sessions and the verified build manifest beside
# the staged reports. None of them can fail the leg: a capture that does not
# happen is reported, and the leg publishes nothing.
unix_capture() {
    local os="$1" checkout="$2" arg observe_extra=""
    local -a args=()
    while IFS= read -r arg; do args+=("${arg}"); done < <(capture_args "${os}")
    [[ "${mode}" == "archive" ]] && observe_extra=" --tools-only"
    cat <<EOF
cap="\$base/cross-check-${run_id}-capture"
rm -rf "\$cap"
mkdir -p "\$cap/tools"
capture_tool() {
    if cargo build --release -p evidence-client-cli --bin evidence-client; then
        cp "\$repo/target/release/evidence-client" "\$cap/tools/"
    else
        echo "cross-check: the capture client could not be built; this leg captures nothing" >&2
    fi
}
capture() {
    local printed
    if [ -x "\$cap/tools/evidence-client" ] && printed="\$("\$cap/tools/evidence-client" capture begin \\
        --plan "\$plan" --checkout ${checkout} --staging "\$cap/\$1" $(shell_args "${args[@]}"))"; then
        echo "cross-check-capture-\$1: \$(printf '%s\n' "\$printed" | jq -r '.session')"
    else
        echo "cross-check-capture-\$1: unavailable"
    fi
    # Before the tests, what this host's run of the cell builds with and
    # which runner tools it has, observed where the tests run.
    if [ "\$1" = before ]; then
        if [ -x "\$cap/tools/evidence-client" ] && printed="\$("\$cap/tools/evidence-client" capture observe \\
            --plan "\$plan" --cell '${package}/${ENVIRONMENT[${os}]}/L1' --checkout ${checkout} --profile test${observe_extra})"; then
            echo "cross-check-observed: \$printed"
        else
            echo "cross-check-observed: unavailable"
        fi
    fi
}
capture_stage() {
    [ -d "\$reports_out" ] || return 0
    mkdir -p "\$reports_out/capture"
    for entry in before after build-manifest.json; do
        if [ -e "\$cap/\$entry" ]; then cp -R "\$cap/\$entry" "\$reports_out/capture/"; fi
    done
}
echo "cross-check-rust: \$(rustc -V | awk '{print \$2}')"
EOF
}

# `--mode native`: the repository's native recipes in the standing clone, which
# is the checkout the capture checks. Everything ignored except the declared
# `target/` is removed first, so no leftover of an earlier run is an input.
unix_run_native_captured() {
    local os="$1" environment="${ENVIRONMENT[$1]}"
    local -a recipe_args=(${feature_args[@]+"${feature_args[@]}"} ${run_args[@]+"${run_args[@]}"})
    cat <<EOF
consume="\$base/cross-check-${run_id}-consume"
reports="\$consume/reports"
reports_out="\$base/cross-check-${run_id}-reports"
rm -rf "\$consume" "\$reports_out"
mkdir -p "\$reports"
extra_cleanup() { rm -rf "\$consume" "\$cap"; }
git clean -fdxq -e /target
echo "cross-check-tree: \$(git rev-parse HEAD^{tree})"
echo "cross-check-dirty: \$(git status --porcelain | wc -l | tr -d ' ')"
export NEXTEST_PROFILE="\${NEXTEST_PROFILE:-ci}"
started=\$(date +%s)
capture_tool
export BISCUIT_JUNIT_STAGE_DIR="\$reports"
export BISCUIT_CI_ENVIRONMENT='${environment}'
capture before
set +e
BISCUIT_CI_COMPANION_SUITES='$(manifest_companions "${os}")' just _expected_manifest L1 '${package}' $(shell_args ${recipe_args[@]+"${recipe_args[@]}"})
manifest_code=\$?
set -e
echo "cross-check-manifest-exit: \$manifest_code"
set +e
just _test '${package}' --no-fail-fast $(shell_args ${recipe_args[@]+"${recipe_args[@]}"})
run_code=\$?
set -e
echo "cross-check-exit: \$run_code"
echo "cross-check-duration: \$(( \$(date +%s) - started ))"
EOF
    unix_run_companions "${os}"
    cat <<EOF
capture after
if [ -d "\$reports" ]; then
    cp -R "\$reports" "\$reports_out"
fi
capture_stage
exit \$run_code
EOF
}

# The producer/consumer sequence, identical on linux, wsl, and macos. Only the
# planned key, its producer, and the consuming environment differ, and all three
# come from the plan shipped with this script.
unix_run_archive() {
    local os="$1"
    local producer="${PRODUCER[${os}]}" environment="${ENVIRONMENT[${os}]}"
    local key="${BUILD_KEY[${os}]}" artifact="${BUILD_ARTIFACT[${os}]}"
    cat <<EOF
plan="\$base/cross-check-${run_id}-plan.json"
out="\$base/cross-check-${run_id}-build"
consume="\$base/cross-check-${run_id}-consume"
src="\$consume/src"
reports="\$consume/reports"
# Outlives the cleanup below so the orchestrating host can fetch it; it removes
# it afterwards.
reports_out="\$base/cross-check-${run_id}-reports"
rm -rf "\$out" "\$consume" "\$reports_out"
mkdir -p "\$out" "\$consume" "\$reports"
# Hide the producer's target dir so a compile-time build-host path cannot
# resolve; restore it on every exit so the cache survives. The second checkout
# is a git worktree, so removing it is a git operation, not an rm.
extra_cleanup() {
    cd "\$repo" 2> /dev/null || return 0
    git worktree remove --force "\$src" > /dev/null 2>&1 || true
    git worktree prune > /dev/null 2>&1 || true
    if [ -d target.hold ]; then rm -rf target; mv target.hold target; fi
    rm -rf "\$consume" "\$out" "\$cap"
}
# What the remote actually tested. Printed rather than assumed: an observation
# for this run is only publishable when this tree IS the outgoing head's tree
# and the worktree was clean (spec section 3.8).
echo "cross-check-tree: \$(git rev-parse HEAD^{tree})"
echo "cross-check-dirty: \$(git status --porcelain | wc -l | tr -d ' ')"
export NEXTEST_PROFILE="\${NEXTEST_PROFILE:-ci}"
started=\$(date +%s)

# 1. The producer tool, built exactly as CI's owner leg builds it: the feature
#    split that keeps sniff, duckdb, and gix out of a hashing helper.
cargo build --release --manifest-path scripts/Cargo.toml \\
    --no-default-features --features build-tools --bin ci-build
tool="\$repo/target/release/ci-build"
capture_tool

# 2. One record, named by the plan. \`produce\` refuses a key this toolchain is
#    not the planned host for, before it compiles anything.
"\$tool" produce --plan "\$plan" --producer '${producer}' --key '${key}' --out-dir "\$out"

# 3. The verifier travels with the thing it verifies, as it does in CI: the
#    consumer must not have to build the tool that judges its inputs.
mkdir -p "\$out/tools"
cp "\$tool" "\$out/tools/"

# 4. The transfer. The consumer is handed its own directory and never reads the
#    producer's, so a path that resolved only because the two were the same
#    directory fails here.
cp -R "\$out" "\$consume/build"

# 5. A different checkout at a different path, and the producer's target tree
#    hidden. A worktree rather than a copy: the same tree, cheaply, with no
#    build outputs to inherit.
git worktree prune > /dev/null 2>&1 || true
git worktree add --detach --quiet "\$src" '${tested_revision}'
mv target target.hold

# 6. Verification, before anything is extracted. A rejection exits non-zero and
#    the tier never starts; nothing here may compile a replacement.
cd "\$src"
just _ci_build_verify "\$consume/build" '${artifact}' '${environment}' "\$plan"
manifest="\$consume/build/${artifact}.manifest.json"
archive_file="\$consume/build/\$(jq -r '.archive.file' "\$manifest")"
echo "cross-check-key: \$(jq -r '.key' "\$manifest")"
echo "cross-check-digest: \$(jq -r '.digest' "\$manifest")"
# Reached only past the verifier: \`set -e\` ends the run on a rejection.
echo "cross-check-archive-verdict: verified"
echo "cross-check-archive-sha256: \$({ sha256sum "\$archive_file" 2> /dev/null || shasum -a 256 "\$archive_file"; } | awk '{print \$1}')"
cp "\$manifest" "\$cap/build-manifest.json"

# 7. The bindings CI's consumer steps export. \`cargo-nextest nextest\` is the
#    standalone driver: a consumer that reached \`cargo\` would be compiling.
export BISCUIT_NEXTEST_BIN='cargo-nextest nextest'
export BISCUIT_JUNIT_WORKSPACE_ROOT="\$src"
export BISCUIT_JUNIT_TARGET_DIR="\$src/target"
export INSTA_WORKSPACE_ROOT="\$src"
export BISCUIT_CI_BUILD_BIN="\$consume/build/tools/ci-build"
export BISCUIT_JUNIT_STAGE_DIR="\$reports"
export BISCUIT_CI_ENVIRONMENT='${environment}'
sidecar_dir="\$consume/build/${artifact}-sidecars"
if [ -d "\$sidecar_dir" ]; then
    export PATH="\$sidecar_dir:\$PATH"
fi

# 8. What the tier is expected to run, listed the way CI's producers list it,
#    BEFORE the tests. A failure here must not stop the tests (a smoke run is
#    still useful); it is reported, and publication declines for that reason.
#    The capture binds the consumer checkout first.
capture before
set +e
BISCUIT_CI_COMPANION_SUITES='$(manifest_companions "${os}")' just _expected_manifest L1 '${package}' \\
    --archive-file "\$archive_file" --workspace-remap "\$src" $(shell_args ${run_args[@]+"${run_args[@]}"})
manifest_code=\$?
set -e
echo "cross-check-manifest-exit: \$manifest_code"

# 9. The canonical tier recipe, in archive mode.
set +e
just _test '${package}' --no-fail-fast \\
    --archive-file "\$archive_file" --workspace-remap "\$src" $(shell_args ${run_args[@]+"${run_args[@]}"})
run_code=\$?
set -e
echo "cross-check-exit: \$run_code"
echo "cross-check-duration: \$(( \$(date +%s) - started ))"
EOF
    # 10. The cell's companion suites, in the consumer checkout.
    unix_run_companions "${os}"
    cat <<EOF
capture after
# The whole staging directory (manifest.jsonl, L1/<package>.xml, expected-L1.json)
# and the capture beside it: the orchestrating host judges it. Absent staging is
# reported by the host as a run that produced no report, never invented here.
if [ -d "\$reports" ]; then
    cp -R "\$reports" "\$reports_out"
fi
capture_stage
exit \$run_code
EOF
}

run_unix() {
    local os="$1" host="${HOST[$1]}"
    local script="${work_dir}/cross-check-${run_id}.sh"
    local base="${CLONE_DIR[${os}]}"
    local remote_script
    remote_script="$(printf '%q' "${base}/cross-check-${run_id}.sh")"
    # The checkout the tests read: the archive consumer's, or the clone itself.
    local checkout='"$repo"'
    [[ "${mode}" == "archive" ]] && checkout='"$src"'
    {
        unix_prelude "${base}"
        if ((captured)); then unix_capture "${os}" "${checkout}"; fi
        if [[ "${mode}" == "archive" ]]; then
            unix_run_archive "${os}"
        elif ((captured)); then
            unix_run_native_captured "${os}"
        else
            unix_run_native
        fi
    } > "${script}"
    local -a ship=("${script}")
    [[ -n "${bundle_file}" ]] && ship+=("${bundle_file}")
    ((captured)) && ship+=("${plan_file}")
    # Checked explicitly: `set -e` does not fire inside a function invoked as a
    # condition, so an unchecked upload failure becomes a green verdict for a
    # leg that ran nothing.
    "${SCP[@]}" "${ship[@]}" "${host}:${base}/" || {
        echo "cross-check: could not upload the run script to ${host}:${base}/ (is the disk full?)" >&2
        return 1
    }
    # A login shell is what puts cargo on PATH on every Unix host, but the run
    # script is handed to a NON-login `bash` inside it. A login shell that runs
    # a script file reports the status of the last command in the host's
    # `~/.bash_logout` instead of the script's: on the WSL guest that file ends
    # with `clear_console -q`, which fails without a tty, so every green run
    # came back as exit 1 (the "wsl FAIL with cross-check-exit: 0" the `os`
    # skill recorded on 2026-09-15; diagnosed 2026-09-22). `bash -lc` does not
    # do this, and the inner shell inherits the exported PATH.
    #
    # Every leg's output is teed so its `cross-check-*:` markers can be read
    # afterwards without hiding the run from the terminal. `set -e` is off
    # around the pipeline so a failing remote still reaches PIPESTATUS.
    local status=0
    set +e
    "${SSH[@]}" "${host}" "bash -lc 'bash \"\$0\"' ${remote_script}" \
        2>&1 | tee "${work_dir}/${os}.log"
    status="${PIPESTATUS[0]}"
    set -e
    return "${status}"
}

# Remove this run's staged reports directory from a host. A shared rig would
# otherwise accumulate one per run forever, so every captured leg drops it
# once the orchestrating host has fetched (or declined to fetch) it.
discard_remote_reports() {
    local os="$1"
    ((captured)) || return 0
    if [[ "${os}" == "windows" ]]; then
        "${SSH[@]}" "${HOST[windows]}" "Remove-Item -Recurse -Force $(powershell_quote "${CLONE_DIR[windows]}\\cross-check-${run_id}-reports") -ErrorAction SilentlyContinue" \
            > /dev/null 2>&1 || true
    else
        "${SSH[@]}" "${HOST[${os}]}" "rm -rf $(printf '%q' "${CLONE_DIR[${os}]}/cross-check-${run_id}-reports")" \
            > /dev/null 2>&1 || true
    fi
}

# Turn one finished captured leg into a published `rig` observation for that
# leg's own environment, or print why it cannot be one.
#
# "Qualifying" is the publisher's decision (`publish-receipt --kind rig`, from
# `evidence-client` or, under `notes`, `observation_notes.py`), not this
# script's: the client judges the captured facts (a reusable before session,
# an unchanged after session, a verified archive), the legacy publisher the
# tree/dirty/filter markers; both need a real expected-test manifest and a
# `completion.py` verdict over the fetched staging directory. Anything else
# prints the reason and publishes nothing (spec section 3.8). The uncaptured
# build-flag fallback never gets here.
publish_rig_observation() {
    local os="$1" environment="${ENVIRONMENT[$1]}"
    local raw="${work_dir}/${os}.log" log="${work_dir}/${os}.clean.log"
    if [[ "${AUTHORITY[${os}]}" != "notes" && "${EVIDENCE_WRITES}" != "true" ]]; then
        echo "cross-check: publishing no ${environment} observation - evidence writes are refused: ${ACTIVATION_SUMMARY}"
        return 0
    fi
    if [[ ! -f "${raw}" ]]; then
        echo "cross-check: publishing no ${environment} observation - the leg produced no output"
        return 0
    fi
    # PowerShell and `jq.exe` end lines with CRLF; a marker must not keep the CR.
    tr -d '\r' < "${raw}" > "${log}"
    marker() { sed -n "s/^cross-check-$1: //p" "${log}" | tail -n1; }
    local tested_tree dirty exit_code duration build_key build_digest manifest_exit
    tested_tree="$(marker tree)"
    dirty="$(marker dirty)"
    exit_code="$(marker exit)"
    duration="$(marker duration)"
    manifest_exit="$(marker manifest-exit)"
    # The remote's own manifest, not the local plan's expectation: an observation
    # that named a key nothing verified would be a claim rather than evidence.
    build_key="$(marker key)"
    build_digest="$(marker digest)"
    local -a captured_facts=()
    local fact flag
    for fact in capture-before:--capture-session capture-after:--capture-after rust:--rust \
        observed:--observed archive-verdict:--archive-verdict archive-sha256:--archive-sha256; do
        flag="${fact#*:}"
        fact="$(marker "${fact%%:*}")"
        [[ -n "${fact}" && "${fact}" != "unavailable" ]] && captured_facts+=("${flag}" "${fact}")
    done
    if [[ -z "${exit_code}" ]]; then
        echo "cross-check: publishing no ${environment} observation - the run never reached its tests (no cross-check-exit marker)"
        return 0
    fi
    if [[ "${manifest_exit:-missing}" != "0" ]]; then
        echo "cross-check: publishing no ${environment} observation - the expected-test manifest step reported '${manifest_exit:-nothing}' (cross-check-manifest-exit), so nothing says what should have run"
        return 0
    fi

    local remote_reports="${CLONE_DIR[${os}]}/cross-check-${run_id}-reports"
    [[ "${os}" == "windows" ]] && remote_reports="${remote_reports//\\//}"
    local fetch="${work_dir}/${os}-fetch"
    mkdir -p "${fetch}"
    if ! "${SCP_TREE[@]}" "${HOST[${os}]}:${remote_reports}" "${fetch}/" 2> /dev/null \
        || [[ ! -d "${fetch}/cross-check-${run_id}-reports" ]]; then
        echo "cross-check: publishing no ${environment} observation - the remote run left no staged reports to fetch"
        return 0
    fi

    local head_sha merge_base
    head_sha="$(git rev-parse HEAD)"
    if ! merge_base="$(git merge-base origin/main "${head_sha}" 2> /dev/null)"; then
        echo "cross-check: publishing no ${environment} observation - no merge base with origin/main"
        return 0
    fi
    local -a extra=()
    [[ -n "${build_key}" ]] && extra+=(--build-key "${build_key}")
    [[ -n "${build_digest}" ]] && extra+=(--build-digest "${build_digest}")
    [[ -n "${RETRY_OF[${os}]}" ]] && extra+=(--retry-of "${RETRY_OF[${os}]}")
    # The work directory is deleted when this script exits, so the proof the
    # observation cites is retained in the durable evidence directory the
    # pre-push hook also uses; the publisher creates the per-run directory.
    local status=0 rig_label
    local evidence_dir="${BISCUIT_CI_EVIDENCE_DIR:-${HOME}/.rusty-biscuit/ci-evidence}"
    case "${os}" in
        windows) rig_label="native Windows" ;;
        wsl) rig_label="WSL2" ;;
        linux) rig_label="Linux" ;;
        macos) rig_label="macOS" ;;
    esac
    local reports="${fetch}/cross-check-${run_id}-reports"
    local -a receipt=(
        --plan "${plan_file}" --package "${package}" --environment "${environment}"
        --reports-dir "${reports}"
        --evidence-dir "${evidence_dir}"
        --run-id "${run_id}" --head "${head_sha}" --base "${merge_base}"
        --exit-code "${exit_code}" --duration "${duration:-0}"
        --host-label "${rig_label} (${HOST[${os}]}, cross-check ${mode} mode)"
    )
    if [[ "${AUTHORITY[${os}]}" == "notes" ]]; then
        local -a legacy=(--tested-tree "${tested_tree:-}")
        [[ -n "${run_args[*]:-}" ]] && legacy+=(--run-filters "${run_args[*]}")
        [[ "${dirty:-1}" != "0" ]] && legacy+=(--remote-dirty)
        python3 scripts/ci/observation_notes.py publish-receipt --kind rig \
            "${receipt[@]}" --remote origin "${legacy[@]}" "${extra[@]+"${extra[@]}"}" || status=$?
    else
        [[ -d "${reports}/capture" ]] && receipt+=(--capture "${reports}/capture")
        receipt+=("${captured_facts[@]}" ${branch_scope[@]+"${branch_scope[@]}"})
        # `legacy` is the client's default and is passed as no flag, which a
        # client older than `--proof-writes` also accepts.
        [[ "${PROOF_WRITES}" != "legacy" ]] && receipt+=(--proof-writes "${PROOF_WRITES}")
        # `r2` uploads; `paused` (or an unreadable authority) makes the client
        # keep the leg as a pending bundle and exit 4, so nothing reaches a
        # remote and the proof outlives this script's work directory.
        [[ "${AUTHORITY[${os}]}" == "r2" ]] \
            || echo "cross-check: evidence publication paused; rerun after cutover - the ${environment} leg is kept as a pending bundle"
        python3 scripts/ci/evidence_client.py exec -- publish-receipt --kind rig \
            "${receipt[@]}" --repo . "${extra[@]+"${extra[@]}"}" || status=$?
    fi
    case "${status}" in
        0 | 4 | 3) ;; # the publisher printed which
        7) echo "cross-check: publishing no ${environment} observation - canonical evidence authority or inbox capability was unavailable (exit 7)" ;;
        *) echo "cross-check: publishing no ${environment} observation - the publisher failed (exit ${status})" ;;
    esac
}

# The native-Windows body of `Invoke-CrossCheck`: the same seven steps the Unix
# archive script performs, in PowerShell 5's idiom.
#
# Every path this hands to `just` goes through `_native_path` first. `just`
# pastes a recipe's `*args` list raw into a bash array, so bash processes
# backslash escapes and `C:\Users\…\x.tar.zst` reaches nextest as
# `C:Usersken…` — a missing-file error for a path nobody typed (measured on
# `build-win-native`, 2026-09-14). `_native_path` is the shipped rule for the
# one spelling both layers accept; restating it here would be a second copy of
# it to keep in step.
windows_run_archive() {
    local producer="${PRODUCER[windows]}" environment="${ENVIRONMENT[windows]}"
    local key="${BUILD_KEY[windows]}" artifact="${BUILD_ARTIFACT[windows]}"
    cat <<EOF
    \$env:NEXTEST_PROFILE = \$(if (\$env:NEXTEST_PROFILE) { \$env:NEXTEST_PROFILE } else { 'ci' })
    \$started = [int][double]::Parse((Get-Date -UFormat %s))
    Write-Host "cross-check-tree: \$(git rev-parse 'HEAD^{tree}')"
    Write-Host "cross-check-dirty: \$((git status --porcelain | Measure-Object -Line).Lines)"

    cargo build --release --manifest-path scripts/Cargo.toml --no-default-features --features build-tools --bin ci-build
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    # The scripts crate is a member of the root workspace, so its binaries land
    # in the workspace target dir: the one Move-Item hides below, not a target
    # dir of its own. Never exercised until 2026-09-22, because the storage
    # preflight refused this leg before it could reach the tool.
    \$tool = "\$repo\\target\\release\\ci-build.exe"
    Invoke-CaptureTool

    & \$tool produce --plan \$plan --producer '${producer}' --key '${key}' --out-dir \$out
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }

    New-Item -ItemType Directory -Force -Path "\$out\\tools" | Out-Null
    Copy-Item \$tool "\$out\\tools\\" -Force
    New-Item -ItemType Directory -Force -Path \$consume | Out-Null
    Copy-Item \$out "\$consume\\build" -Recurse -Force
    New-Item -ItemType Directory -Force -Path \$reports | Out-Null

    git worktree prune 2>&1 | Out-Null
    git worktree add --detach --quiet \$src '${tested_revision}'
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    Move-Item "\$repo\\target" "\$repo\\target.hold"

    Set-Location \$src
    \$nativeSrc = (just _native_path \$src | Select-Object -Last 1)
    \$nativeBuild = (just _native_path "\$consume\\build" | Select-Object -Last 1)
    just _ci_build_verify \$nativeBuild '${artifact}' '${environment}' \$plan
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    \$manifest = "\$consume\\build\\${artifact}.manifest.json"
    \$archiveName = (Get-Content \$manifest -Raw | ConvertFrom-Json).archive.file
    \$archiveFile = (just _native_path "\$consume\\build\\\$archiveName" | Select-Object -Last 1)
    \$parsed = (Get-Content \$manifest -Raw | ConvertFrom-Json)
    Write-Host "cross-check-key: \$(\$parsed.key)"
    Write-Host "cross-check-digest: \$(\$parsed.digest)"
    # Reached only past the verifier, which returns on a rejection.
    Write-Host "cross-check-archive-verdict: verified"
    Write-Host "cross-check-archive-sha256: \$((Get-FileHash -Algorithm SHA256 "\$consume\\build\\\$archiveName").Hash.ToLower())"
    Copy-Item \$manifest "\$cap\\build-manifest.json" -Force

    \$env:BISCUIT_NEXTEST_BIN = 'cargo-nextest nextest'
    \$env:BISCUIT_JUNIT_WORKSPACE_ROOT = \$nativeSrc
    \$env:BISCUIT_JUNIT_TARGET_DIR = "\$nativeSrc/target"
    \$env:INSTA_WORKSPACE_ROOT = \$nativeSrc
    \$env:BISCUIT_CI_BUILD_BIN = "\$consume\\build\\tools\\ci-build.exe"
    \$env:BISCUIT_JUNIT_STAGE_DIR = (just _native_path \$reports | Select-Object -Last 1)
    \$env:BISCUIT_CI_ENVIRONMENT = '${environment}'
    \$sidecarDir = "\$consume\\build\\${artifact}-sidecars"
    if (Test-Path \$sidecarDir) { \$env:PATH = "\$sidecarDir;\$env:PATH" }

    # What the tier is expected to run, listed the way CI's producers list it,
    # BEFORE the tests. A failure here must not stop the tests; it is reported,
    # and publication declines for that reason. The capture binds the consumer
    # checkout first.
    Invoke-Capture before \$src
    just _expected_manifest L1 '${package}' --archive-file \$archiveFile --workspace-remap \$nativeSrc $(powershell_args ${run_args[@]+"${run_args[@]}"})
    Write-Host "cross-check-manifest-exit: \$LASTEXITCODE"

    just _test '${package}' --no-fail-fast --archive-file \$archiveFile --workspace-remap \$nativeSrc $(powershell_args ${run_args[@]+"${run_args[@]}"})
    \$runCode = \$LASTEXITCODE
    Write-Host "cross-check-exit: \$runCode"
    Write-Host "cross-check-duration: \$([int][double]::Parse((Get-Date -UFormat %s)) - \$started)"
    Invoke-Capture after \$src
    # The whole staging directory and the capture beside it, for the
    # orchestrating host to fetch and judge.
    if (Test-Path \$reports) {
        Copy-Item \$reports \$reportsOut -Recurse -Force
    }
    Save-Capture
    \$script:code = \$runCode
EOF
}

# `--mode native` on native Windows: the native recipes in the standing clone,
# under PowerShell and the Windows toolchain, never a WSL process. Everything
# ignored except the declared `target\` is removed first, so no leftover of an
# earlier run is an input.
windows_run_native_captured() {
    local environment="${ENVIRONMENT[windows]}"
    local -a recipe_args=(${feature_args[@]+"${feature_args[@]}"} ${run_args[@]+"${run_args[@]}"})
    cat <<EOF
    \$env:NEXTEST_PROFILE = \$(if (\$env:NEXTEST_PROFILE) { \$env:NEXTEST_PROFILE } else { 'ci' })
    \$started = [int][double]::Parse((Get-Date -UFormat %s))
    git clean -fdxq -e /target
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    Write-Host "cross-check-tree: \$(git rev-parse 'HEAD^{tree}')"
    Write-Host "cross-check-dirty: \$((git status --porcelain | Measure-Object -Line).Lines)"
    Invoke-CaptureTool
    New-Item -ItemType Directory -Force -Path \$reports | Out-Null
    \$env:BISCUIT_JUNIT_STAGE_DIR = (just _native_path \$reports | Select-Object -Last 1)
    \$env:BISCUIT_CI_ENVIRONMENT = '${environment}'
    Invoke-Capture before \$repo
    just _expected_manifest L1 '${package}' $(powershell_args ${recipe_args[@]+"${recipe_args[@]}"})
    Write-Host "cross-check-manifest-exit: \$LASTEXITCODE"
    just _test '${package}' --no-fail-fast $(powershell_args ${recipe_args[@]+"${recipe_args[@]}"})
    \$runCode = \$LASTEXITCODE
    Write-Host "cross-check-exit: \$runCode"
    Write-Host "cross-check-duration: \$([int][double]::Parse((Get-Date -UFormat %s)) - \$started)"
    Invoke-Capture after \$repo
    if (Test-Path \$reports) {
        Copy-Item \$reports \$reportsOut -Recurse -Force
    }
    Save-Capture
    \$script:code = \$runCode
EOF
}

# The PowerShell twin of `unix_capture`: build the tested revision's own
# client, run `capture begin` before and after the tests, and stage the
# sessions and the verified build manifest beside the reports. A capture that
# does not happen is reported as `unavailable` and never fails the leg.
windows_capture() {
    local arg observe_extra=""
    local -a args=()
    [[ "${mode}" == "archive" ]] && observe_extra=" --tools-only"
    while IFS= read -r arg; do args+=("${arg}"); done < <(capture_args windows)
    cat <<EOF
\$cap = "\$base\\cross-check-${run_id}-capture"
\$client = "\$cap\\tools\\evidence-client.exe"
function Invoke-CaptureTool {
    New-Item -ItemType Directory -Force -Path "\$cap\\tools" | Out-Null
    cargo build --release -p evidence-client-cli --bin evidence-client
    if (\$LASTEXITCODE -eq 0) {
        Copy-Item "\$repo\\target\\release\\evidence-client.exe" "\$cap\\tools\\" -Force
    } else {
        Write-Host "cross-check: the capture client could not be built; this leg captures nothing"
    }
    Write-Host "cross-check-rust: \$((rustc -V).Split(' ')[1])"
}
function Invoke-Capture([string]\$Phase, [string]\$Checkout) {
    \$printed = \$null
    if (Test-Path \$client) {
        \$printed = & \$client capture begin --plan \$plan --checkout \$Checkout --staging "\$cap\\\$Phase" $(powershell_args "${args[@]}") | Select-Object -Last 1
    }
    if (\$printed -and \$LASTEXITCODE -eq 0) {
        Write-Host "cross-check-capture-\${Phase}: \$((\$printed | ConvertFrom-Json).session)"
    } else {
        Write-Host "cross-check-capture-\${Phase}: unavailable"
    }
    # Before the tests, what this host's run of the cell builds with and
    # which runner tools it has, observed where the tests run.
    if (\$Phase -eq 'before') {
        \$observed = \$null
        if (Test-Path \$client) {
            \$observed = & \$client capture observe --plan \$plan --cell '${package}/${ENVIRONMENT[windows]}/L1' --checkout \$Checkout --profile test${observe_extra} | Select-Object -Last 1
        }
        if (\$observed -and \$LASTEXITCODE -eq 0) {
            Write-Host "cross-check-observed: \$observed"
        } else {
            Write-Host "cross-check-observed: unavailable"
        }
    }
}
function Save-Capture {
    if (-not (Test-Path \$reportsOut)) { return }
    New-Item -ItemType Directory -Force -Path "\$reportsOut\\capture" | Out-Null
    foreach (\$entry in 'before', 'after', 'build-manifest.json') {
        if (Test-Path "\$cap\\\$entry") { Copy-Item "\$cap\\\$entry" "\$reportsOut\\capture\\" -Recurse -Force }
    }
}
EOF
}

windows_run_native() {
    cat <<EOF
    cargo nextest run -p '${package}' --no-fail-fast $(powershell_args ${extra_args[@]+"${extra_args[@]}"})
    \$script:code = \$LASTEXITCODE
EOF
}

run_windows() {
    local host="${HOST[windows]}"
    local script="${work_dir}/cross-check-${run_id}.ps1"
    local base="${CLONE_DIR[windows]}"
    local windows_body
    local windows_capture_functions=""
    if [[ "${mode}" == "archive" ]]; then
        windows_body="$(windows_run_archive)"
    elif ((captured)); then
        windows_body="$(windows_run_native_captured)"
    else
        windows_body="$(windows_run_native)"
    fi
    ((captured)) && windows_capture_functions="$(windows_capture)"
    # The remote shell is Windows PowerShell 5: no '&&', and a native
    # command's failure does not fail the session, so every step checks
    # \$LASTEXITCODE and the lock is released in `finally`.
    #
    # The run's exit code is a SCRIPT-SCOPED variable, never `Invoke-CrossCheck`'s
    # return value. A PowerShell function's output stream carries everything the
    # native commands inside it wrote to stdout, so `$code = Invoke-CrossCheck`
    # binds an array whose first element is a git message and `exit $code`
    # reports that — a tier that exited 1 was summarized `windows  pass` on
    # `build-win-native`, 2026-09-14. `| Out-Host` keeps the function's output
    # on the console, where the log needs it, without binding it to anything.
    cat > "${script}" <<EOF
\$base = $(powershell_quote "${base}")
\$repo = "\$base\\rusty-biscuit"
# No Python bytecode for the whole run, as the Unix prelude explains.
\$env:PYTHONDONTWRITEBYTECODE = '1'
${required_backends:+\$env:BISCUIT_TEST_REQUIRED_BACKENDS = '${required_backends}'}
${min_free_gib:+\$env:BISCUIT_BUILD_MIN_FREE_GIB = '${min_free_gib}'}
${narrow:+\$env:BISCUIT_TEST_NARROW = $(powershell_args "${narrow}")}
${selectors:+\$env:BISCUIT_TEST_SELECTORS = $(powershell_args "${selectors}")}
\$lock = "\$base\\.cross-check.lock"
\$bundle = "\$base\\cross-check-${run_id}.bundle"
\$plan = "\$base\\cross-check-${run_id}-plan.json"
\$out = "\$base\\cross-check-${run_id}-build"
\$consume = "\$base\\cross-check-${run_id}-consume"
\$src = "\$consume\\src"
\$reports = "\$consume\\reports"
\$reportsOut = "\$base\\cross-check-${run_id}-reports"
\$self = "\$base\\cross-check-${run_id}.ps1"
\$cap = \$null
${windows_capture_functions}
Remove-Item -Recurse -Force \$reportsOut -ErrorAction SilentlyContinue
\$waited = 0
while (\$true) {
    try { New-Item -ItemType Directory -Path \$lock -ErrorAction Stop | Out-Null; break }
    catch {
        \$owner = Get-Content "\$lock\\owner" -ErrorAction SilentlyContinue
        if (\$waited -eq 0) { Write-Host "cross-check: waiting for lock on \$(\$env:COMPUTERNAME):\$base; held by: \$owner" }
        if (\$waited -ge ${LOCK_WAIT_SECS}) {
            Write-Host "cross-check: gave up after ${LOCK_WAIT_SECS}s; \$lock still held by: \$owner"
            Write-Host "cross-check: if that run is dead its owner removes the lock by hand; never remove someone else's"
            Remove-Item -Force \$bundle, \$plan, \$self -ErrorAction SilentlyContinue
            exit 75
        }
        Start-Sleep -Seconds 5
        \$waited += 5
    }
}
Set-Content -Path "\$lock\\owner" -Value '${owner}'
\$script:code = 1
function Invoke-CrossCheck {
    if (-not (Test-Path "\$repo\\.git")) {
        # The clone's own checkout needs long paths too; the config below
        # comes too late for it.
        git clone --quiet -c core.longpaths=true '${origin_url}' \$repo
        if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    }
    Set-Location \$repo
    # Git for Windows refuses a path over 260 characters unless told otherwise,
    # whatever the OS allows, and this repository has paths deep enough to hit
    # that from a clone directory of ordinary length (measured 2026-09-22:
    # a darkmatter benchmark sample under the run's second checkout).
    git config core.longpaths true
    git fetch --quiet origin
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    git reset --quiet --hard
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    git clean -fdq
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    # The bundle's only prerequisite is the base the fetch above just supplied.
    if (Test-Path \$bundle) {
        git fetch --quiet \$bundle '${synthetic_ref}'
        if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
    }
    # Nothing is applied on top: a checkout that is not this revision, or is
    # dirty, is what \`ci-build\` refuses, so it must fail here instead.
    git checkout --quiet --detach '${tested_revision}'
    if (\$LASTEXITCODE -ne 0) { \$script:code = \$LASTEXITCODE; return }
${windows_body}
}
try { Invoke-CrossCheck | Out-Host }
finally {
    Set-Location \$repo -ErrorAction SilentlyContinue
    git worktree remove --force \$src 2>&1 | Out-Null
    git worktree prune 2>&1 | Out-Null
    if (Test-Path "\$repo\\target.hold") {
        Remove-Item -Recurse -Force "\$repo\\target" -ErrorAction SilentlyContinue
        Move-Item "\$repo\\target.hold" "\$repo\\target" -ErrorAction SilentlyContinue
    }
    Remove-Item -Recurse -Force \$consume, \$out -ErrorAction SilentlyContinue
    if (\$cap) { Remove-Item -Recurse -Force \$cap -ErrorAction SilentlyContinue }
    Remove-Item -Recurse -Force \$lock, \$bundle, \$plan, \$self -ErrorAction SilentlyContinue
}
exit \$script:code
EOF
    local -a ship=("${script}")
    [[ -n "${bundle_file}" ]] && ship+=("${bundle_file}")
    ((captured)) && ship+=("${plan_file}")
    # Checked explicitly, not left to `set -e`: this function is called as
    # `if run_windows; then`, and bash suppresses `set -e` inside a function
    # whose invocation is a condition. An unchecked failure here therefore ran
    # on and reported `pass` for a leg that never executed a test — which is
    # what a full `W:` produced on 2026-09-21 ("scp: write remote ... Failure"
    # followed by "windows pass"). scp takes the forward-slash spelling of a
    # Windows path.
    "${SCP[@]}" "${ship[@]}" "${host}:${base//\\//}/" || {
        echo "cross-check: could not upload the run script to ${host}:${base} (is the volume full?)" >&2
        return 1
    }
    # Teed like every rig leg so the `cross-check-*:` markers can be read
    # afterwards; `set -e` is off so a failing remote still reaches PIPESTATUS.
    local status=0
    set +e
    "${SSH[@]}" "${host}" "powershell -NoProfile -ExecutionPolicy Bypass -File $(powershell_quote "${base}\\cross-check-${run_id}.ps1"); exit \$LASTEXITCODE" \
        2>&1 | tee "${work_dir}/windows.log"
    status="${PIPESTATUS[0]}"
    set -e
    return "${status}"
}

declare -a results=("" "" "" "")
current_os=""
phase=""

print_summary() {
    local os
    echo
    echo "cross-check summary for ${package}:"
    summary_status=0
    for os in "${ORDER[@]}"; do
        [[ -n "${results[${os}]:-}" ]] || continue
        printf '  %-8s %s\n' "${os}" "${results[${os}]}"
        [[ "${results[${os}]}" == "pass" ]] || summary_status=1
    done
}

# Ctrl-C or TERM: the interrupted leg earns nothing, so no observation is
# recorded for it; every observation published by an earlier leg stays where it
# is. Bash runs this once the foreground ssh has ended, which is before the
# publication step could start, so a leg interrupted while running never
# reaches it. The EXIT trap still removes the work directory and synthetic ref.
on_interrupt() {
    trap '' INT TERM
    if [[ -n "${current_os}" ]]; then
        results[${current_os}]="INTERRUPTED"
        if [[ "${phase}" == "leg" ]]; then
            echo "cross-check: ${current_os} interrupted; no observation recorded" >&2
        else
            echo "cross-check: ${current_os} interrupted while recording its observation; the local notes ref or pending evidence may or may not hold it, and it was not reported as published" >&2
        fi
    else
        echo "cross-check: interrupted between legs; observations already published are unchanged" >&2
    fi
    print_summary
    exit "$1"
}
trap 'on_interrupt 130' INT
trap 'on_interrupt 143' TERM

# Every selected host is pruned and prepared before any leg starts; a host that
# cannot be prepared fails its leg without running it.
echo
for os in "${ORDER[@]}"; do
    [[ -n "${want[${os}]:-}" ]] || continue
    prepare_host "${os}" || results[${os}]="FAIL"
done
for os in "${ORDER[@]}"; do
    [[ -n "${want[${os}]:-}" && -z "${results[${os}]}" ]] || continue
    echo
    if [[ "${mode}" == "archive" ]]; then
        echo "== ${os} (${HOST[${os}]}, archive ${BUILD_KEY[${os}]} from ${PRODUCER[${os}]}) =="
    elif ((captured && ARCHIVE_ONLY[${os}])); then
        echo "== ${os} (${HOST[${os}]}, native, smoke: ${ENVIRONMENT[${os}]} runs only a verified archive) =="
    else
        echo "== ${os} (${HOST[${os}]}, native) =="
    fi
    # A leg retries only an observation that exists before it starts; naming one
    # after the run would let a delayed publication pose as its predecessor. The
    # predecessor and the publication both follow the run's one activation
    # reading, so they come from the same path; a leg that may write nothing
    # names no predecessor. Under r2 the client names only a whole-tier
    # predecessor whose recorded evidence the publication can carry (and says
    # why on stderr when it names none), so a filtered leg, which covers less
    # than the tier, names none.
    if ((captured)); then
        AUTHORITY[${os}]="${EVIDENCE_AUTHORITY}"
        case "${AUTHORITY[${os}]}" in
            notes)
                RETRY_OF[${os}]=""
                if notes_records "${os}"; then
                    RETRY_OF[${os}]="$(python3 scripts/ci/observation_notes.py retry-predecessor \
                        --head HEAD --environment "${ENVIRONMENT[${os}]}" --package "${package}" 2> /dev/null || true)"
                fi
                ;;
            r2)
                RETRY_OF[${os}]=""
                [[ "${EVIDENCE_WRITES}" == "true" && -z "${capture_filter}" ]] \
                    && RETRY_OF[${os}]="$(python3 scripts/ci/evidence_client.py exec -- retry-predecessor \
                    --head HEAD --environment "${ENVIRONMENT[${os}]}" --package "${package}" --repo . \
                    ${branch_scope[@]+"${branch_scope[@]}"} \
                    || true)"
                ;;
            *) RETRY_OF[${os}]="" ;;
        esac
    fi
    current_os="${os}"
    phase="leg"
    leg_status=0
    if [[ "${os}" == "windows" ]]; then
        run_windows || leg_status=$?
    else
        run_unix "${os}" || leg_status=$?
    fi
    phase="record"
    case "${leg_status}" in
        0) results[${os}]="pass" ;;
        75)
            results[${os}]="BUSY"
            echo "cross-check: ${os} rig busy - its lock is still held by another run (exit 75); nothing ran and nothing is recorded" >&2
            ;;
        255)
            results[${os}]="UNREACHABLE"
            echo "cross-check: ${os} (${HOST[${os}]}) was unreachable over SSH (exit 255); nothing ran and nothing is recorded" >&2
            ;;
        *) results[${os}]="FAIL" ;;
    esac
    # The leg is recorded the moment it finishes, before the next one starts. A
    # lock-busy or unreachable rig ran nothing, so there is nothing to record.
    if ((captured)) && [[ "${leg_status}" != 75 && "${leg_status}" != 255 ]] \
        && { [[ "${AUTHORITY[${os}]}" != "notes" ]] || notes_records "${os}"; }; then
        publish_rig_observation "${os}" || true
    fi
    discard_remote_reports "${os}"
    current_os=""
    phase=""
done

print_summary
exit "${summary_status}"
