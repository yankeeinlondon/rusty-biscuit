#!/usr/bin/env bash
# Export the deployment changes of the Rust CI planner as patches.
#
#   bootstrap.patch  baseline -> bootstrap  (the final ci-planner/** and
#                                            evidence-client/** less the held-
#                                            back workspace audits, release
#                                            registration, pin tools, setup
#                                            action, the sweep's plan-aware
#                                            guard; Python planner and scope
#                                            note still live)
#   cutover.patch    bootstrap -> cutover   (everything else: the working tree)
#   rollback.patch   cutover -> rollback    (the coordinated rollback: the
#                                            bootstrap's Python planner callers
#                                            with the scope-note transport kept
#                                            retired, i.e. the bootstrap plus
#                                            rollback-hunks.patch)
#
# All trees are built in throwaway Git indexes (GIT_INDEX_FILE); the ordinary
# index is only read, and the script fails if its entries change. features/ is
# held at the baseline in every tree, so no patch touches it.
#
# Usage: export-patches.sh            (BASELINE=<rev> overrides f7cc37c24)
# Writes bootstrap.patch, cutover.patch, rollback.patch and trees.env beside
# this script.
set -euo pipefail
export GIT_TERMINAL_PROMPT=0 LC_ALL=C
unset CDPATH

HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
REPO=$(git -C "$HERE" rev-parse --show-toplevel)
cd "$REPO"

BASELINE=$(git rev-parse --verify --quiet "${BASELINE:-f7cc37c24}^{commit}") || {
    echo "export-patches: the baseline revision does not resolve" >&2
    exit 2
}
HUNKS="$HERE/bootstrap-hunks.patch"
HOLDBACK="$HERE/bootstrap-holdback.patch"
# Bootstrap -> rollback, hand-maintained: what the rollback changes in the
# bootstrap's own files so no scope receipt is fetched, adopted, recorded, or
# published, with the tests and docs of that behavior.
ROLLBACK_HUNKS="$HERE/rollback-hunks.patch"
FEATURES=features

# Whole files and directories the bootstrap takes from the working tree.
# Everything here is bootstrap-only in the working tree's diff against the
# baseline. The two released packages come in full, docs included, so a
# release cut from the bootstrap is the final shipped source.
PACKAGE_PATHS=(ci-planner evidence-client)
BOOTSTRAP_PATHS=(
    "${PACKAGE_PATHS[@]}"
    release-plz.toml
    .github/distribution/rollout.json
    docs/deployment.yaml
    scripts/ci/distribution.py
    scripts/distribution/build.sh
    .github/actions/setup-ci-planner
    scripts/ci/ci_planner_pin.py
    scripts/ci/test_setup_ci_planner.py
    scripts/ci/test_distribution.py
    scripts/ci/test_release_path.py
    scripts/distribution/test_inspect.py
    tools/test-toolkit/tests/fixtures/release_path/driver.py
    # Its whole diff is the sweep's plan-aware client guard, which reads only
    # `evidence-client compatibility`.
    .github/workflows/evidence-maintenance.yml
)
# Files whose working-tree diff mixes bootstrap and cutover hunks; the
# bootstrap takes only the hunks in bootstrap-hunks.patch.
MIXED_PATHS=$(sed -n 's|^+++ b/||p' "$HUNKS")
# Test files inside the packages whose final content audits the checkout
# against the planner's embedded tables (the suite registry). Those audits
# hold only once the cutover switches the workspace, so the bootstrap takes
# the final files minus bootstrap-holdback.patch (written bootstrap -> final,
# applied here in reverse). No shipped source may appear in it.
HELD_PATHS=$(sed -n 's|^+++ b/||p' "$HOLDBACK")

git_plain() { git -c core.quotePath=false -c diff.noprefix=false -c diff.mnemonicPrefix=false "$@"; }
patch_of() {
    git_plain --no-pager diff --binary --full-index --no-renames --no-ext-diff --no-textconv --no-color "$1" "$2"
}

ordinary_index=$(git rev-parse --path-format=absolute --git-path index)
index_entries() { git ls-files --stage -z | git hash-object --stdin; }
before_entries=$(index_entries)
before_file=$(git hash-object --no-filters -- "$ordinary_index")

work=$(mktemp -d "${TMPDIR:-/tmp}/rb-export.XXXXXX")
trap 'rm -rf "$work"' EXIT
boot_git() { GIT_INDEX_FILE="$work/bootstrap.index" git_plain "$@"; }
cut_git() { GIT_INDEX_FILE="$work/cutover.index" git_plain "$@"; }
back_git() { GIT_INDEX_FILE="$work/rollback.index" git_plain "$@"; }

# --- Bootstrap tree -------------------------------------------------------
# Outside the two package directories, documentation rides the cutover.
for path in "${BOOTSTRAP_PATHS[@]}"; do
    case "$path" in *.md)
        echo "export-patches: $path is Markdown; documentation outside the packages rides the cutover" >&2
        exit 1 ;;
    esac
    [ -e "$path" ] || { echo "export-patches: bootstrap path $path is missing" >&2; exit 1; }
done
boot_git read-tree "$BASELINE"
boot_git add -- "${BOOTSTRAP_PATHS[@]}"
boot_git apply --cached "$HUNKS"
for path in $HELD_PATHS; do
    case "$path" in
        ci-planner/*/tests/* | evidence-client/*/tests/*) ;;
        *) echo "export-patches: the holdback names $path, which is not a package test file" >&2; exit 1 ;;
    esac
done
boot_git apply --cached -R "$HOLDBACK"
BOOTSTRAP_TREE=$(boot_git write-tree)

# Every line the hunk patch adds must exist in the target state of its file:
# the working tree, or, for a file the cutover deletes, its last committed
# content (HEAD while the cutover is uncommitted; once the cutover is
# committed, the parent of the commit that deleted it). Otherwise the
# bootstrap would carry a change the cutover then reverts.
missing=0
for path in $MIXED_PATHS; do
    target="$work/target"
    if [ -e "$path" ]; then
        cp -- "$path" "$target"
    elif git cat-file -e "HEAD:$path" 2>/dev/null; then
        git show "HEAD:$path" >"$target"
    else
        deleted_by=$(git rev-list -1 HEAD -- "$path")
        git show "$deleted_by^:$path" >"$target"
    fi
    added=$(awk -v want="+++ b/$path" '
        /^\+\+\+ / { on = ($0 == want); next }
        /^diff --git / { on = 0 }
        on && /^\+/ { print substr($0, 2) }' "$HUNKS")
    while IFS= read -r line; do
        [ -z "$line" ] && continue
        if ! grep -Fxq -- "$line" "$target"; then
            echo "export-patches: $path: bootstrap line not in the target state: $line" >&2
            missing=1
        fi
    done <<<"$added"
done
[ "$missing" -eq 0 ] || exit 1

# --- Cutover tree ---------------------------------------------------------
# Start from a copy of the ordinary index for its stat cache only; `add -A`
# then makes every path outside features/ match the working tree.
cp -- "$ordinary_index" "$work/cutover.index"
cut_git add -A -- . ":(exclude)$FEATURES"
cut_git rm -r -q --cached --ignore-unmatch -- "$FEATURES"
cut_git read-tree --prefix="$FEATURES/" "$BASELINE:$FEATURES"
CUTOVER_TREE=$(cut_git write-tree)

# --- Rollback tree --------------------------------------------------------
# The bootstrap plus the rollback hunks. They may touch neither the released
# packages (final in both directions) nor features/.
for path in $(sed -n 's|^+++ b/||p' "$ROLLBACK_HUNKS"); do
    case "$path" in
        ci-planner/* | evidence-client/* | "$FEATURES"/*)
            echo "export-patches: rollback-hunks.patch touches $path" >&2; exit 1 ;;
    esac
done
back_git read-tree "$BOOTSTRAP_TREE"
back_git apply --cached "$ROLLBACK_HUNKS"
ROLLBACK_TREE=$(back_git write-tree)

BASELINE_TREE=$(git rev-parse "$BASELINE^{tree}")
patch_of "$BASELINE_TREE" "$BOOTSTRAP_TREE" >"$HERE/bootstrap.patch"
patch_of "$BOOTSTRAP_TREE" "$CUTOVER_TREE" >"$HERE/cutover.patch"
patch_of "$CUTOVER_TREE" "$ROLLBACK_TREE" >"$HERE/rollback.patch"
# The rollback's file inventory, for the deployment checklist.
git_plain diff --stat=200 "$CUTOVER_TREE" "$ROLLBACK_TREE" >"$HERE/rollback.stat"
git_plain diff --name-status --no-renames "$CUTOVER_TREE" "$ROLLBACK_TREE" >"$HERE/rollback.files"

# The released packages are final in the bootstrap: between the two trees
# they differ in exactly the held-back test files.
package_delta=$(git_plain diff --name-only "$BOOTSTRAP_TREE" "$CUTOVER_TREE" -- "${PACKAGE_PATHS[@]}")
# shellcheck disable=SC2086 # one path per word
if [ "$package_delta" != "$(printf '%s\n' $HELD_PATHS | sort)" ]; then
    echo "export-patches: the packages differ between bootstrap and cutover beyond the holdback:" >&2
    printf '%s\n' "$package_delta" | sed 's/^/  /' >&2
    exit 1
fi

# No patch may touch features/.
if grep -q "^diff --git a/$FEATURES/" "$HERE/bootstrap.patch" "$HERE/cutover.patch" "$HERE/rollback.patch"; then
    echo "export-patches: a patch touches $FEATURES/" >&2
    exit 1
fi

cat >"$HERE/trees.env" <<EOF
# Written by export-patches.sh; read by rehearse.sh.
BASELINE=$BASELINE
BASELINE_TREE=$BASELINE_TREE
BOOTSTRAP_TREE=$BOOTSTRAP_TREE
CUTOVER_TREE=$CUTOVER_TREE
ROLLBACK_TREE=$ROLLBACK_TREE
EXPORTED_FROM_HEAD=$(git rev-parse HEAD)
EOF

# --- Report ---------------------------------------------------------------
after_entries=$(index_entries)
after_file=$(git hash-object --no-filters -- "$ordinary_index")

echo "baseline        $BASELINE (tree $BASELINE_TREE)"
echo "bootstrap tree  $BOOTSTRAP_TREE"
echo "cutover tree    $CUTOVER_TREE"
echo "rollback tree   $ROLLBACK_TREE"
echo
echo "bootstrap.patch: $(git_plain diff --shortstat "$BASELINE_TREE" "$BOOTSTRAP_TREE")"
echo "cutover.patch:  $(git_plain diff --shortstat "$BOOTSTRAP_TREE" "$CUTOVER_TREE")"
echo "rollback.patch: $(git_plain diff --shortstat "$CUTOVER_TREE" "$ROLLBACK_TREE")"
untracked=$(git ls-files --others --exclude-standard -- . ":(exclude)$FEATURES")
if [ -n "$untracked" ]; then
    echo
    echo "untracked files the export carries (review them):"
    printf '%s\n' "$untracked" | sed 's/^/  /'
fi
echo
if [ "$before_entries" != "$after_entries" ]; then
    echo "FAIL ordinary index: its entries changed during the export" >&2
    exit 1
fi
echo "PASS ordinary index entries unchanged ($after_entries)"
if [ "$before_file" = "$after_file" ]; then
    echo "PASS ordinary index file unchanged ($after_file)"
else
    # Entries are identical, so only stat data moved: another process
    # (an editor or a concurrent `git status`) refreshed the index.
    echo "NOTE ordinary index file rewritten by another process with identical entries"
fi
