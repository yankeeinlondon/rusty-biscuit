#!/usr/bin/env bash
# Runs what `main` still owes on this machine, and stores each result on `main`
# in the evidence bucket (Cloudflare R2) with this machine's writer key.
#
#   open-entries.sh [--plan] [--repo DIR]
#
# An entry is one gate of one package on one system. The run of `main` on
# GitHub starts every open entry; one that already passed here is closed, so
# GitHub does not start it again. This machine runs only the entries of its own
# system: native Windows or Linux. `main` never owes one to macOS, and WSL2's
# are proved only by the archive GitHub builds, so neither runs anything here.
#
# `--plan` shows the open entries and runs none.
#
# The commit is the HEAD of DIR (default: this checkout), which must be clean
# and on origin/main. This checkout's planner, evidence client, and `ci-push` do
# the work.
#
# Exit 0: everything that ran passed and is stored, or nothing is open here.
set -euo pipefail
unset CDPATH

# On Windows the tools are native programs, which cannot open Bash's own paths.
native() {
    if command -v cygpath > /dev/null 2>&1; then cygpath -m "$1"; else printf '%s\n' "$1"; fi
}

tools="$(native "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)")"
repo="${tools}"
preview=()
usage() {
    echo "usage: open-entries.sh [--plan] [--repo DIR]" >&2
    exit 2
}
while (($#)); do
    case "$1" in
        --plan) preview=(--preview); shift ;;
        --repo)
            [[ $# -ge 2 && -n "$2" ]] || usage
            repo="$2"
            shift 2
            ;;
        *) usage ;;
    esac
done
fail() {
    echo "open-entries: $*" >&2
    exit 1
}
python=python3
if [[ "${OS:-}" == "Windows_NT" ]] || ! command -v python3 > /dev/null 2>&1; then
    python=python
fi
client() {
    "${python}" "${tools}/scripts/ci/evidence_client.py" "$@"
}
export GIT_TERMINAL_PROMPT=0

repo="$(git -C "${repo}" rev-parse --show-toplevel)" || fail "'${repo}' is not a Git checkout"
head="$(git -C "${repo}" rev-parse HEAD)"
status="$(git -C "${repo}" status --porcelain --untracked-files=normal)" || fail "the status of ${repo} cannot be read"
[[ -z "${status}" ]] || fail "${repo} has uncommitted work, so a run would not be of ${head:0:9}; commit or stash it first"

authority="$(client authority)" || fail "where main's results are kept cannot be read"
authority="${authority%$'\r'}"
[[ "${authority}" == r2 ]] \
    || fail "main's results are not kept in Cloudflare R2 now (the evidence authority is '${authority}'), so nothing can be stored there and nothing runs"

# A list's pull request is found through its head commit, which a squash or a
# rebase leaves off main.
git -C "${repo}" fetch --quiet origin '+refs/heads/main:refs/remotes/origin/main' '+refs/pull/*/head:refs/remotes/origin/pull/*' \
    || fail "origin's main and pull requests could not be fetched"
git -C "${repo}" merge-base --is-ancestor "${head}" refs/remotes/origin/main \
    || fail "${head:0:9} is not on origin/main, and only main's own commits can close its entries; check out main"
behind="$(git -C "${repo}" rev-list --count "${head}..refs/remotes/origin/main")"
[[ "${behind}" == 0 ]] || echo "open-entries: ${head:0:9} is ${behind} commit(s) behind origin/main; what landed after it is not looked at." >&2

if [[ -z "${GITHUB_TOKEN:-}" ]]; then
    GITHUB_TOKEN="${GH_TOKEN:-$(gh auth token 2> /dev/null || true)}"
    [[ -n "${GITHUB_TOKEN}" ]] || fail "reading main's merged pull requests needs a GitHub token; set GITHUB_TOKEN, or sign in with gh"
    export GITHUB_TOKEN
fi

work="$("${python}" -c 'import pathlib, tempfile; print(pathlib.Path(tempfile.mkdtemp(prefix="biscuit-open-entries.")).as_posix())')"
work="${work%$'\r'}"
trap 'rm -rf "${work}"' EXIT
client exec -- open-work read --head "${head}" --event push --repo "${repo}" --out "${work}/open-work.json" \
    || fail "what main still owes at ${head:0:9} could not be read, so nothing runs"
bash "${tools}/scripts/ci/ci-planner.sh" calc start --open-work "${work}/open-work.json" --repo "${repo}" \
    --plan-out "${work}/plan.json" > /dev/null \
    || fail "main's open entries at ${head:0:9} could not be planned, so nothing runs"

# `ci-push` acts on the checkout it is started in.
cd "${repo}"
cargo run --quiet --manifest-path "${tools}/Cargo.toml" -p repo-deps --no-default-features --features local-tools \
    --bin ci-push -- --open-entries "${work}/plan.json" ${preview[@]+"${preview[@]}"}
