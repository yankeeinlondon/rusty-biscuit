#!/usr/bin/env bash
# Prune Cargo target/ directories, which cargo never garbage-collects.
#
# Four escalating passes per root, most-targeted first:
#   1. combined incremental caches per target over SWEEP_INCREMENTAL_MAX_GIB (default 15)
#   2. artifacts from uninstalled toolchains
#   3. artifacts untouched for more than SWEEP_TIME_DAYS (default 14)
#   4. cap each target/ at SWEEP_HARD_MAX_SIZE (default 200GB), oldest first;
#      below SWEEP_MIN_FREE_GIB free (default 100), use the tighter
#      SWEEP_MAX_SIZE (default 120GB) instead
#
# Then one pass over the whole host:
#   5. out-of-tree target dirs untouched for more than SWEEP_ORPHAN_DAYS,
#      under the SWEEP_ORPHAN_DIRS locations (default ~/.cache), removed whole
#
# Swept artifacts come back as link-restores rather than recompiles when a host
# has opted into kache as the rustc wrapper; activation is a per-host decision
# and nothing here assumes it. Sweep remains required either way because Cargo
# does not garbage-collect target directories, and a lean target/ keeps kache's
# per-crate keying fast (~100x slower on huge trees).
# Decisions and sizing evidence: docs/kache-strategy.md.
#
# Usage: sweep.sh [ROOT ...]   (default: the enclosing git worktree root)
set -euo pipefail

time_days="${SWEEP_TIME_DAYS:-14}"
max_size="${SWEEP_MAX_SIZE:-120GB}"
hard_max_size="${SWEEP_HARD_MAX_SIZE:-200GB}"
incremental_max_kb=$(( ${SWEEP_INCREMENTAL_MAX_GIB:-15} * 1024 * 1024 ))

# Prints $1 without leading zeros, failing unless it is a base-10 integer no
# greater than $2 (itself without leading zeros). Bash arithmetic reads a
# leading 0 as octal, and a value past its signed 64-bit range wraps silently,
# so both are settled on the digit string before any arithmetic sees it.
canonical_decimal() {
    local value="$1" max="$2"
    [[ "$value" =~ ^[0-9]+$ ]] || return 1
    value="${value#"${value%%[!0]*}"}"
    value="${value:-0}"
    if (( ${#value} > ${#max} )) || { (( ${#value} == ${#max} )) && [[ "$value" > "$max" ]]; }; then
        return 1
    fi
    printf '%s\n' "$value"
}

# The ceiling keeps the floor's KiB value inside Bash's signed 64-bit range.
if ! min_free_gib="$(canonical_decimal "${SWEEP_MIN_FREE_GIB:-100}" 8796093022207)"; then
    echo "SWEEP_MIN_FREE_GIB must be an integer from 0 to 8796093022207, got: ${SWEEP_MIN_FREE_GIB}" >&2
    exit 2
fi
min_free_kb=$(( min_free_gib * 1024 * 1024 ))

if [[ $# -gt 0 ]]; then
    roots=("$@")
else
    roots=("$(git rev-parse --show-toplevel 2>/dev/null || pwd)")
fi

for root in "${roots[@]}"; do
    if [[ ! -d "$root" ]]; then
        echo "sweep: skipping missing root: $root" >&2
        continue
    fi

    echo "==> $root"

    # Census: the 10 largest target/ dirs before sweeping, so cap sizing is
    # driven by the log rather than guesses.
    find "$root" -type d -name target -prune 2>/dev/null \
        | while IFS= read -r target; do du -sk "$target" 2>/dev/null; done \
        | sort -rn \
        | head -10 \
        | awk '{printf "[census] %8.1f GiB  %s\n", $1 / 1048576, $2}'

    # Incremental caches are capped by size because the --time pass below
    # structurally cannot reach them: every build re-touches the incremental
    # directory of each crate it compiles, so these artifacts are perpetually
    # fresh no matter how stale the work behind them is. Removing them costs a
    # single non-incremental rebuild of the workspace crates; dependency
    # artifacts under deps/ are untouched. cargo-sweep does not cover this.
    find "$root" -type d -name target -prune 2>/dev/null \
        | while IFS= read -r target; do
            incremental_dirs=()
            while IFS= read -r -d '' inc; do
                incremental_dirs+=("$inc")
            done < <(find "$target" -type d \( -name incremental -o -name incremental.kache-auto \) -prune -print0 2>/dev/null)
            (( ${#incremental_dirs[@]} > 0 )) || continue
            size_kb=$(du -skc "${incremental_dirs[@]}" 2>/dev/null | awk 'END {print $1}')
            [[ -n "${size_kb:-}" ]] || continue
            if (( size_kb > incremental_max_kb )); then
                awk -v k="$size_kb" -v c="$incremental_max_kb" -v p="$target" 'BEGIN {
                    printf "[incremental] %.1f GiB > %.1f GiB combined cap -- removing incremental caches under %s\n",
                           k / 1048576, c / 1048576, p
                }'
                rm -rf "${incremental_dirs[@]}"
            fi
        done

    cargo sweep -r --installed "$root"
    cargo sweep -r --time "$time_days" "$root"

    # Bound target growth even on roomy volumes; reserve the tighter cap for
    # disk pressure because eviction can discard reusable dependencies.
    # A failed df can still print a plausible figure, so its output counts
    # only when the process succeeded; anything else falls to the backstop.
    free_kb=""
    if df_out="$(df -Pk "$root" 2>/dev/null)"; then
        free_kb="$(canonical_decimal "$(printf '%s\n' "$df_out" | awk 'END { print $4 }')" 9223372036854775807)" \
            || free_kb=""
    fi
    if [[ -n "$free_kb" ]] && (( free_kb >= min_free_kb )); then
        awk -v f="$free_kb" -v m="$min_free_kb" 'BEGIN {
            printf "[capacity] %.1f GiB free >= %.1f GiB floor -- applying unconditional cap\n",
                   f / 1048576, m / 1048576
        }'
        cargo sweep -r --maxsize "$hard_max_size" "$root"
    else
        if [[ -z "$free_kb" ]]; then
            echo "[capacity] free space unavailable -- applying maxsize backstop" >&2
        else
            awk -v f="$free_kb" -v m="$min_free_kb" 'BEGIN {
                printf "[capacity] %.1f GiB free < %.1f GiB floor -- applying maxsize backstop\n",
                       f / 1048576, m / 1048576
            }'
        fi
        cargo sweep -r --maxsize "$max_size" "$root"
    fi
done

# Out-of-tree target directories, swept once for the host rather than per root.
#
# The passes above can only reach target dirs *inside* a root, and only ones
# literally named "target". A build invoked with an explicit --target-dir
# elsewhere -- what agent sessions and one-off benchmark runs do routinely --
# lands outside every root under an arbitrary name, so no pass ever sees it and
# it grows without bound. Three such directories reached 119 GiB on one WSL host
# while `just sweep` reported success every time it ran.
#
# These are orphans by construction: no Cargo project points at them, so a stale
# one will never be reused and there is nothing worth sweeping incrementally --
# the whole directory goes. Cargo writes a CACHEDIR.TAG naming itself into every
# target dir it creates, which is what identifies a candidate here.
orphan_days="${SWEEP_ORPHAN_DAYS:-$time_days}"
IFS=: read -r -a orphan_dirs <<< "${SWEEP_ORPHAN_DIRS:-${XDG_CACHE_HOME:-$HOME/.cache}}"

# A target dir that a root or the environment actively points at is not an
# orphan even when it sits inside a scanned location. Every path captured from
# cd clears CDPATH: a cd resolved through CDPATH also prints its destination,
# and that extra line would make a protected path miss its comparison below.
protected=()
for root in "${roots[@]}"; do
    [[ -d "$root" ]] && protected+=("$(CDPATH='' cd -- "$root" && pwd -P)")
done
if [[ -n "${CARGO_TARGET_DIR:-}" && -d "${CARGO_TARGET_DIR}" ]]; then
    protected+=("$(CDPATH='' cd -- "$CARGO_TARGET_DIR" && pwd -P)")
fi

for orphan_dir in "${orphan_dirs[@]}"; do
    [[ -d "$orphan_dir" ]] || continue

    # -mindepth 2 keeps the scanned location itself from ever being a candidate.
    while IFS= read -r tag; do
        grep -qi 'created by cargo' "$tag" 2> /dev/null || continue
        candidate=$(dirname "$tag")
        resolved=$(CDPATH='' cd -- "$candidate" 2> /dev/null && pwd -P) || continue

        skip=""
        for guarded in "${protected[@]}"; do
            if [[ "$resolved" == "$guarded" || "$resolved" == "$guarded"/* ]]; then
                skip=1
                break
            fi
        done
        [[ -n "$skip" ]] && continue

        # Build churn lands in the profile subtrees, so freshness is decided
        # there; -quit makes the still-in-use case stop at the first hit instead
        # of walking a tree that can hold millions of files.
        if [[ -n "$(find "$candidate" -maxdepth 3 -mtime "-${orphan_days}" -print -quit 2> /dev/null)" ]]; then
            continue
        fi

        size_kb=$(du -sk "$candidate" 2> /dev/null | awk '{print $1}')
        awk -v k="${size_kb:-0}" -v d="$orphan_days" -v p="$candidate" 'BEGIN {
            printf "[orphan] %.1f GiB  untouched >%s days -- removing %s\n", k / 1048576, d, p
        }'
        rm -rf "$candidate"
    done < <(find "$orphan_dir" -mindepth 2 -maxdepth 3 -name CACHEDIR.TAG -type f 2> /dev/null)
done

# APFS local snapshots can pin freed blocks; thin them so the space actually
# returns to the volume. macOS only.
if command -v tmutil &> /dev/null; then
    tmutil thinlocalsnapshots / 9999999999 2> /dev/null || true
fi

echo "sweep: done"
