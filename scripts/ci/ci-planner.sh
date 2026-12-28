#!/usr/bin/env bash
# The one launcher every local caller runs `ci-planner` through.
#
#   ci-planner.sh calc ARGS...      a fresh calculation (`select`, or `apply`
#                                   on a plan this run just calculated)
#   ci-planner.sh carried ARGS...   an operation on an already-resolved plan
#                                   (`project --plan FILE`, `apply --selection FILE`)
#
# ARGS are the planner's own subcommand and flags; stdout, stderr, and the
# exit status are the planner's.
#
# `calc` keeps the binary fresh with this checkout's sources: it runs
# `cargo build --locked` (a no-op when nothing changed) and executes the
# optimized binary: planning a large change is several times slower
# unoptimized, which outweighs the longer first build.
#
# `carried` needs no Cargo. It runs the first already-built binary that can
# read the carried plan: `$CARGO_TARGET_DIR` (when set), then this checkout's
# `target/`, each `release/` before `debug/`. "Can read" means its
# `compatibility --json` lists the plan's `schema_version` in `plan_read`.
# With none, it builds as `calc` does when Cargo is on PATH, and otherwise
# fails naming what it looked for.
#
# `BISCUIT_CI_PLANNER` names the binary for both modes (CI and tests inject a
# prebuilt one this way): `calc` runs it without building, and `carried` still
# refuses it when it cannot read the plan. A `ci-planner` on PATH is never used.
set -euo pipefail
# A relative `cd` resolved against the caller's CDPATH would print the
# directory (and could land in another checkout).
unset CDPATH

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)"
exe=""
if [[ "${OS:-}" == "Windows_NT" ]]; then
    exe=".exe"
fi

fail() {
    echo "ci-planner.sh: $*" >&2
    exit 1
}

# The workspace target directory as Cargo resolves it (environment, then
# configuration). `cargo metadata` prints JSON; the one string is read
# without a JSON tool, and its escaped backslashes (a Windows path) undone.
cargo_target_dir() {
    local metadata dir
    metadata="$(cd "${root}" && cargo metadata --format-version 1 --no-deps --locked 2> /dev/null)" \
        || fail "cargo metadata failed in ${root}"
    dir="$(sed -n 's/.*"target_directory"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' <<< "${metadata}")"
    [[ -n "${dir}" ]] || fail "cargo metadata named no target directory"
    printf '%s\n' "${dir//\\\\/\\}"
}

build() {
    command -v cargo > /dev/null 2>&1 || fail "cargo is not on PATH, so ci-planner cannot be built here"
    # A person watching sees Cargo's progress; a hook's or CI's log stays quiet.
    local quiet=(--quiet)
    [[ ! -t 2 ]] || quiet=()
    (cd "${root}" && cargo build ${quiet[@]+"${quiet[@]}"} --release --locked -p ci-planner-cli --bin ci-planner) >&2 \
        || fail "cargo build -p ci-planner-cli failed"
    local directory
    directory="$(cargo_target_dir)" || exit 1
    built="${directory}/release/ci-planner${exe}"
    [[ -x "${built}" ]] || fail "the build left no executable at ${built}"
}

# One JSON field read with whichever reader the host has: `jq`, else Python.
json_field() {
    local file="$1" expression="$2"
    if command -v jq > /dev/null 2>&1; then
        command jq -c "${expression}" "${file}" 2> /dev/null | tr -d '\r'
    elif command -v python3 > /dev/null 2>&1; then
        python3 -c 'import json, sys
value = json.load(open(sys.argv[1], encoding="utf-8"))
for key in sys.argv[2].lstrip(".").split("."):
    value = value[key] if isinstance(value, dict) and key in value else None
print(json.dumps(value, separators=(",", ":")))' "${file}" "${expression}" 2> /dev/null
    else
        fail "reading ${file} needs jq or python3"
    fi
}

# Whether `$1` reports a `plan_read` that includes `$plan_version`.
compatible() {
    local candidate="$1" report versions
    [[ -n "${plan_version}" ]] || return 0
    report="$(mktemp "${TMPDIR:-/tmp}/ci-planner-compat.XXXXXX")"
    if ! "${candidate}" compatibility --json > "${report}" 2> /dev/null; then
        rm -f "${report}"
        return 1
    fi
    versions="$(json_field "${report}" '.plan_read')"
    rm -f "${report}"
    [[ ",${versions//[\[\] ]/}," == *",${plan_version},"* ]]
}

mode="${1:-}"
[[ "${mode}" == "calc" || "${mode}" == "carried" ]] || {
    echo "usage: ci-planner.sh calc|carried SUBCOMMAND [ARGS...]" >&2
    exit 2
}
shift

if [[ "${mode}" == "calc" ]]; then
    if [[ -n "${BISCUIT_CI_PLANNER:-}" ]]; then
        exec "${BISCUIT_CI_PLANNER}" "$@"
    fi
    build
    exec "${built}" "$@"
fi

# The carried plan: `project --plan FILE` or `apply --selection FILE`.
plan=""
previous=""
for argument in "$@"; do
    case "${previous}" in
        --plan | --selection) plan="${argument}" ;;
    esac
    case "${argument}" in
        --plan=* | --selection=*) plan="${argument#*=}" ;;
    esac
    previous="${argument}"
done
plan_version=""
if [[ -n "${plan}" ]]; then
    [[ -s "${plan}" ]] || fail "the carried plan ${plan} is missing or empty"
    plan_version="$(json_field "${plan}" '.schema_version')"
    [[ "${plan_version}" =~ ^[0-9]+$ ]] || fail "the carried plan ${plan} has no numeric schema_version"
fi

if [[ -n "${BISCUIT_CI_PLANNER:-}" ]]; then
    [[ -x "${BISCUIT_CI_PLANNER}" ]] || fail "BISCUIT_CI_PLANNER '${BISCUIT_CI_PLANNER}' is not an executable file"
    compatible "${BISCUIT_CI_PLANNER}" \
        || fail "BISCUIT_CI_PLANNER '${BISCUIT_CI_PLANNER}' cannot read plan schema_version ${plan_version}"
    exec "${BISCUIT_CI_PLANNER}" "$@"
fi

directories=()
[[ -n "${CARGO_TARGET_DIR:-}" ]] && directories+=("${CARGO_TARGET_DIR}")
directories+=("${root}/target")
looked=()
for directory in "${directories[@]}"; do
    for profile in release debug; do
        candidate="${directory}/${profile}/ci-planner${exe}"
        looked+=("${candidate}")
        if [[ -f "${candidate}" && -x "${candidate}" ]] && compatible "${candidate}"; then
            exec "${candidate}" "$@"
        fi
    done
done

command -v cargo > /dev/null 2>&1 || fail "no built ci-planner that reads plan schema_version ${plan_version:-?} \
(looked at ${looked[*]}), and cargo is not on PATH to build one; set BISCUIT_CI_PLANNER to a compatible binary"
build
compatible "${built}" || fail "this checkout's ci-planner cannot read plan schema_version ${plan_version}"
exec "${built}" "$@"
