#!/usr/bin/env bash
# Keep active lifecycle examples on the classified user-event contract.
# Removed fields may be explained under a "Deprecated aliases" or "Removed
# fields" heading. Prose may be displayed but never used as a guard.

set -euo pipefail

# Compute script_dir without letting a `cd` CDPATH match leak to stdout: clear
# CDPATH for the subshell and silence the cd. (A stray CDPATH echo would make
# script_dir a multi-line string and corrupt the path — the bug the companion
# transport guard hit when invoked directly with CDPATH set.)
script_dir="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" >/dev/null 2>&1 && pwd)"
repo_root="$(CDPATH= cd -- "${script_dir}/.." >/dev/null 2>&1 && pwd)"

if [[ $# -eq 0 ]]; then
    # Every public lifecycle/composition topic that documents lifecycle `err.*`.
    # The deprecated aliases are allowed only inside an explicit
    # "Deprecated aliases" section (see the window logic below).
    files=(
        "${repo_root}/claudine/docs/topics/flow-control/lifecycle.md"
        "${repo_root}/claudine/docs/topics/composition.md"
        "${repo_root}/claudine/docs/topics/frontmatter-properties.md"
        "${repo_root}/darkmatter/docs/topics/lifecycle/index.md"
        "${repo_root}/darkmatter/docs/topics/lifecycle/error-handling.md"
    )
else
    files=("$@")
fi

mentions_alias() {
    local s="$1"
    [[ "$s" =~ err\.(msg|category|variant|is_transient|is_throttled|is_correctable|reset_at|retry_after_ms|retry_after)([^a-zA-Z0-9_]|$) ]]
}

matches_on_prose() {
    local s="$1"
    [[ "$s" == *"err.message"* || "$s" == *"err.msg"* ]] || return 1
    [[ "$s" == *"when:"* || "$s" == *"until:"* || "$s" == *"while:"* ]]
}

# A line opens/labels the exempt window when it is a Markdown heading whose text
# contains "deprecated aliases" (case-insensitive). `nocasematch` keeps this
# portable to bash 3.2 (no `${var,,}` lowercasing).
is_deprecated_heading() {
    local s="$1"
    [[ "$s" == \#* ]] || return 1
    local rc=0
    shopt -s nocasematch
    [[ "$s" == *"deprecated aliases"* || "$s" == *"removed fields"* ]] || rc=1
    shopt -u nocasematch
    return $rc
}

violations=0
for f in "${files[@]}"; do
    if [[ ! -f "$f" ]]; then
        echo "lifecycle-doc-facets guard: file not found: $f" >&2
        exit 1
    fi
    rel="${f#"${repo_root}/"}"
    lineno=0
    in_deprecated=0
    while IFS= read -r line || [[ -n "$line" ]]; do
        lineno=$((lineno + 1))
        if [[ "$line" == \#* ]]; then
            # Any heading closes a prior exempt window; a deprecated-aliases
            # heading opens a new one.
            if is_deprecated_heading "$line"; then
                in_deprecated=1
            else
                in_deprecated=0
            fi
            continue
        fi
        # The prose-matching rule has no exempt window: there is no context in
        # which branching on `err.message` is the thing to teach.
        if matches_on_prose "$line"; then
            printf '%s:%d: `err.message` used as a match target — branch on err.code / err.detail.*, not prose\n    %s\n' \
                "${rel}" "${lineno}" "${line}" >&2
            violations=$((violations + 1))
            continue
        fi
        [[ ${in_deprecated} -eq 1 ]] && continue
        mentions_alias "$line" || continue
        printf '%s:%d: removed err field used outside the "Deprecated aliases" section\n    %s\n' \
            "${rel}" "${lineno}" "${line}" >&2
        violations=$((violations + 1))
    done < "${f}"
done

if [[ ${violations} -gt 0 ]]; then
    {
        echo
        echo "lifecycle-doc-facets guard: ${violations} violation(s)."
        echo "New lifecycle docs/examples must match the classified contract: err.code, err.type, err.subtype,"
        echo "err.disposition, err.origin, err.detail.* (see the event catalog). Keep removed"
        echo "fields only inside a 'Removed fields' section, and never match on"
        echo "err.message — render it freely, but branch on err.code / err.detail.*."
    } >&2
    exit 1
fi

echo "✅ lifecycle-doc-facets guard: lifecycle docs use the classified err.* contract."
