#!/usr/bin/env bash
# Computes the one list of tests of a commit and stores it in the evidence
# bucket (Cloudflare R2) with this machine's writer key.
#
#   store-list.sh [--base REF] [--repo DIR]
#
# A push stores the list itself; this is for a commit that has none (pushed
# without the hook, or while evidence was still in Git notes). The commit is
# the HEAD of DIR (default: this checkout), which must be clean, and the list
# holds what differs from its merge base with REF (default: origin/main). For
# a commit already on main, REF is the commit of main before it.
#
# This checkout's planner and evidence client do the work whatever DIR holds,
# so a commit older than them can be listed too. Storing the same list again
# changes nothing; a different list for the same commit is refused.
set -euo pipefail
unset CDPATH

tools="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)"
base="origin/main"
repo="${tools}"
usage() {
    echo "usage: store-list.sh [--base REF] [--repo DIR]" >&2
    exit 2
}
while (($#)); do
    case "$1" in
        --base | --repo)
            [[ $# -ge 2 && -n "$2" ]] || usage
            if [[ "$1" == --base ]]; then base="$2"; else repo="$2"; fi
            shift 2
            ;;
        *) usage ;;
    esac
done
fail() {
    echo "store-list: $*" >&2
    exit 1
}
python=python3
if [[ "${OS:-}" == "Windows_NT" ]] || ! command -v python3 > /dev/null 2>&1; then
    python=python
fi

repo="$(git -C "${repo}" rev-parse --show-toplevel)" || fail "'${repo}' is not a Git checkout"
head="$(git -C "${repo}" rev-parse HEAD)"
status="$(git -C "${repo}" status --porcelain --untracked-files=normal)" || fail "the status of ${repo} cannot be read"
[[ -z "${status}" ]] || fail "${repo} has uncommitted work, so its list would not be the one of ${head}; commit or stash it first"
merge_base="$(git -C "${repo}" merge-base "${base}" "${head}")" || fail "'${base}' and ${head} have no common commit; name another with --base"
[[ "${merge_base}" != "${head}" ]] \
    || fail "'${base}' already holds ${head}, so nothing differs; name the commit of main before it with --base"

work="$(mktemp -d "${TMPDIR:-/tmp}/biscuit-store-list.XXXXXX")"
trap 'rm -rf "${work}"' EXIT
git -C "${repo}" diff --name-status -z "${merge_base}" "${head}" \
    | "${python}" "${tools}/scripts/ci/diff_scope.py" > "${work}/paths"
path_args=()
while IFS= read -r -d '' argument; do
    path_args+=("${argument}")
done < "${work}/paths"

bash "${tools}/scripts/ci/ci-planner.sh" calc select --repo "${repo}" --resolved-plan --plan-generation 15 \
    --event pull_request --all-environments --base "${merge_base}" --head "${head}" \
    --plan-out "${work}/list.json" "${path_args[@]}" > /dev/null
echo "The list of ${head:0:9}, compared with ${merge_base:0:9}: $(jq -r '[.cells[].package] | unique | length' "${work}/list.json") package(s)."
"${python}" "${tools}/scripts/ci/evidence_client.py" exec -- plan publish "${work}/list.json"
