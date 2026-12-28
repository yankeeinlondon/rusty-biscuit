#!/usr/bin/env bash
# What one CI run starts of the lists already stored in the evidence bucket
# (Cloudflare R2). It selects nothing: the machine that pushed a commit stored
# the commit's one list of tests, and this reads it.
#
#   start-list.sh pull_request --head SHA --pull-request N [--all-environments]
#   start-list.sh push --head SHA
#
#   [--credit false]                          reuse no stored result
#   [--repo DIR]                              the checkout of SHA (default: .)
#   [--release-comparison FILE --release-guard PATH]
#
# It needs `evidence-client` on PATH or named in BISCUIT_EVIDENCE_CLIENT, and
# the planner named in BISCUIT_CI_PLANNER.
#
# `pull_request` starts the entries of SHA's list on the systems a pull request
# runs, less those a stored result already closes. A failed check of those
# results reuses nothing, so it runs more, never less. `push` starts every
# entry of every list that landed on main and is still open; what is closed is
# decided while that is read.
#
# Written to the current directory: `resolved-plan.json`, `scope.json` (the
# projection the workflow dispatches from), `evidence-advisory.json` when there
# is one, and `start-report.json` (`source`, `evidence_failure`,
# `advisory_unavailable`). Exit 1, with an annotation and nothing started, when
# a list is missing or cannot be read.
set -euo pipefail

usage() {
    echo "start-list.sh: $*" >&2
    exit 2
}
event="${1:-}"
[[ "${event}" == pull_request || "${event}" == push ]] || usage "the event is pull_request or push, not '${event}'"
shift
head=""
pull_request=""
credit=true
repo="."
all_environments=()
release_args=()
while (($#)); do
    case "$1" in
        --all-environments) all_environments=(--all-environments); shift; continue ;;
    esac
    [[ $# -ge 2 ]] || usage "$1 needs a value"
    case "$1" in
        --head) head="$2" ;;
        --pull-request) pull_request="$2" ;;
        --credit) credit="$2" ;;
        --repo) repo="$2" ;;
        --release-comparison | --release-guard) release_args+=("$1" "$2") ;;
        *) usage "unknown option $1" ;;
    esac
    shift 2
done
[[ "${head}" =~ ^[0-9a-f]{40}$ ]] || usage "--head must be a 40-digit commit ID, not '${head}'"
if [[ "${event}" == pull_request ]]; then
    [[ "${pull_request}" =~ ^[1-9][0-9]*$ ]] || usage "--pull-request must be a number, not '${pull_request}'"
fi
planner="${BISCUIT_CI_PLANNER:-}"
[[ -n "${planner}" && -x "${planner}" ]] || usage "BISCUIT_CI_PLANNER names no planner"
client="${BISCUIT_EVIDENCE_CLIENT:-evidence-client}"

# The planner reads no evidence, so it is given no credential.
plan() {
    env -u GH_TOKEN -u GITHUB_TOKEN -u EVIDENCE_R2_READ_ENDPOINT -u EVIDENCE_R2_READ_BUCKET \
        -u EVIDENCE_R2_READ_ACCESS_KEY_ID -u EVIDENCE_R2_READ_SECRET_ACCESS_KEY "${planner}" "$@"
}
# Stops the run, repeating on one annotation line what a tool printed.
refuse() {
    local detail
    detail="$(tr '\n' ' ' < start-error.txt)"
    detail="${detail//%/%25}"
    rm -f resolved-plan.json scope.json
    echo "::error title=Tests to start::$1: ${detail}" >&2
    exit 1
}

rm -f resolved-plan.json scope.json evidence-advisory.json start-report.json start-error.txt
evidence_failure=""
advisory_unavailable=""
if [[ "${event}" == push ]]; then
    "${client}" open-work read --head "${head}" --event push --repo "${repo}" --out open-work.json 2> start-error.txt \
        || refuse "what main still owes at ${head:0:9} could not be read, so no test is started"
    plan start --open-work open-work.json --repo "${repo}" ${release_args[@]+"${release_args[@]}"} \
        --plan-out resolved-plan.json > scope.json 2> start-error.txt \
        || refuse "main's open entries at ${head:0:9} could not be started"
    source="the open entries of $(jq -r '[.lists[] | if .pull_request then "#\(.pull_request)" else .commit[0:9] end]
        | unique | if length == 0 then "no list: main owes nothing" else join(", ") end' open-work.json)"
    advisory_unavailable="open-work"
else
    "${client}" plan fetch --commit "${head}" --out stored-list.json > /dev/null 2> start-error.txt \
        || refuse "there is no list of tests to start for ${head:0:9}"
    plan start --list stored-list.json --event pull_request ${all_environments[@]+"${all_environments[@]}"} \
        --repo "${repo}" ${release_args[@]+"${release_args[@]}"} --plan-out resolved-plan.json > scope.json 2> start-error.txt \
        || refuse "the stored list of ${head:0:9} could not be started"
    source="the stored list of ${head:0:9}"
    if [[ "${credit}" != true ]]; then
        evidence_failure="evidence credit refused"
        advisory_unavailable="credit-refused"
    else
        advisory_args=()
        if jq -e '.schema_version == 15' resolved-plan.json > /dev/null; then
            advisory_args=(--advisory evidence-advisory.json)
        else
            advisory_unavailable="plan-generation-$(jq -r '.schema_version' resolved-plan.json)"
        fi
        status=0
        "${client}" verify --plan resolved-plan.json --base "$(jq -r '.base' resolved-plan.json)" --head "${head}" \
            --pull-request "${pull_request}" ${advisory_args[@]+"${advisory_args[@]}"} \
            --output json > evidence-decision.json || status=$?
        if ((status != 0)); then
            evidence_failure="verifier failed (exit ${status})"
            advisory_unavailable="verifier-failed"
        else
            plan apply --selection resolved-plan.json --verification evidence-decision.json \
                --scope "prs/${pull_request}" --plan-out applied-plan.json > applied-scope.json || status=$?
            if ((status == 0)); then
                mv applied-plan.json resolved-plan.json
                mv applied-scope.json scope.json
            else
                evidence_failure="overlay failed (exit ${status})"
            fi
        fi
        if [[ -z "${advisory_unavailable}" && ! -f evidence-advisory.json ]]; then
            advisory_unavailable="advisory-unwritten"
        fi
    fi
    if [[ -n "${evidence_failure}" ]]; then
        rm -f applied-plan.json applied-scope.json
        echo "::warning title=CI scope::stored results: ${evidence_failure}; every entry of the list is started" >&2
    fi
fi
rm -f start-error.txt
jq -cn --arg source "${source}" --arg failure "${evidence_failure}" --arg advisory "${advisory_unavailable}" \
    '{source: $source, evidence_failure: $failure, advisory_unavailable: $advisory}' > start-report.json
