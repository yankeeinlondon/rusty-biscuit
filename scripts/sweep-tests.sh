#!/usr/bin/env bash
# Isolated behavior fixtures for scripts/sweep.sh.
#
# usage: bash scripts/sweep-tests.sh <case>
#
# Runs exactly one named case and exits 0 only when that case passed; an
# unknown case or a wrong argument count exits 2. The case IDs are the ones
# the `sweep` maintenance registration lists
# (ci-planner/lib/src/maintenance/sweep.rs); the CI runner invokes this
# script once per listed case and records one result each.
#
# Each case runs the real sweep.sh, under the same Bash that runs this file,
# with `env -i` and a fixture-owned HOME, XDG and Cargo directories, TMPDIR,
# working directory, and orphan-scan location, all beneath a temporary path
# that contains a space. PATH holds only two fixture directories: Bash stubs
# for cargo, df, du, and tmutil, which log their arguments and report
# simulated sizes, and links to the host's real find, awk, rm, and the other
# tools sweep.sh calls, so deletion is real but confined to fixture trees. A
# Cargo-tagged stale directory in the fixture's XDG cache, outside the
# scanned location, proves the orphan pass cannot escape.
set -euo pipefail

here="$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
sweep="$here/sweep.sh"
bash_bin="$BASH"

usage() {
    echo "usage: bash scripts/sweep-tests.sh <case>" >&2
}

if [[ $# -ne 1 ]]; then
    usage
    exit 2
fi
case_id="$1"

case "$case_id" in
    configuration_invalid_floor | configuration_overrides | \
        incremental_at_budget | incremental_empty | incremental_one_kind | \
        incremental_over_budget | incremental_per_target | \
        orphan_cdpath_relative_root | orphan_cdpath_relative_target | \
        other_passes_preserve_artifacts | \
        space_above_floor | space_at_floor | space_below_floor | \
        space_empty | space_malformed | space_query_failed) ;;
    *)
        echo "sweep-tests: unknown case '$case_id'" >&2
        usage
        exit 2
        ;;
esac

tmp="$(mktemp -d "${TMPDIR:-/tmp}/sweep-tests.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
tmp="$(CDPATH= cd -- "$tmp" && pwd -P)"

GIB=1048576
INCREMENTAL_BUDGET_KB=$(( 15 * GIB ))
FLOOR_KB=$(( 100 * GIB ))

failures=0
fail() {
    echo "sweep-tests[$case_id]: FAIL ($label): $*" >&2
    failures=$(( failures + 1 ))
}

# ---------------------------------------------------------------------------
# Fixture construction

fixture_count=0

# Creates a fresh fixture and sets fx, stubs, tools, state, home, root.
new_fixture() {
    label="$1"
    fixture_count=$(( fixture_count + 1 ))
    fx="$tmp/run $fixture_count/with space"
    stubs="$fx/stub bin"
    tools="$fx/tool bin"
    state="$fx/state"
    home="$fx/home"
    root="$fx/repo root"
    mkdir -p "$stubs" "$tools" "$state" "$home/.cache" "$home/.config" \
        "$home/.local/share" "$home/.local/state" "$home/.cargo" \
        "$fx/tmp" "$fx/cwd" "$fx/orphans" "$fx/cargo target" "$root/src"
    : > "$state/du-sizes"
    echo 'fn main() {}' > "$root/src/main.rs"

    local tool real
    for tool in awk cat dirname find grep head rm sort; do
        real="$(command -v "$tool")"
        ln -s "$real" "$tools/$tool"
    done

    for tool in cargo df du tmutil; do
        ln -s "$tmp/stub" "$stubs/$tool"
    done

    # Out of the scanned location: would be removed if the orphan pass fell
    # back to its XDG cache default.
    make_cargo_tagged "$home/.cache/stale target"
    echo keep > "$home/.cache/unrelated file"
    age_tree "$home/.cache"
    # In the scanned location: proves the orphan pass ran.
    make_cargo_tagged "$fx/orphans/agent build"
    age_tree "$fx/orphans"
}

# One program behind every stub name, written once per case: macOS scans each
# newly created executable on its first exec (~0.1 s), so per-fixture copies
# would dominate the run time. The link's directory locates its fixture.
# Every invocation is one log line of <arg> fields.
write_stub_program() {
    {
        printf '#!%s\n' "$bash_bin"
        cat <<'STUB'
name="${0##*/}"
state="${0%/*}/../state"
line=""
for arg in "$@"; do line="$line<$arg>"; done
printf '%s\n' "$line" >> "$state/$name.log"
case "$name" in
    df)
        [[ -f "$state/df.out" ]] && cat "$state/df.out"
        status=0
        [[ -f "$state/df.status" ]] && read -r status < "$state/df.status"
        exit "$status"
        ;;
    du)
        total=0
        with_total=""
        for arg in "$@"; do
            case "$arg" in
                -*c*) with_total=1; continue ;;
                -*) continue ;;
            esac
            kb=0
            while IFS=$'\t' read -r path size; do
                [[ "$path" == "$arg" ]] && kb="$size"
            done < "$state/du-sizes"
            printf '%s\t%s\n' "$kb" "$arg"
            total=$(( total + kb ))
        done
        [[ -n "$with_total" ]] && printf '%s\ttotal\n' "$total"
        ;;
esac
exit 0
STUB
    } > "$tmp/stub"
    chmod +x "$tmp/stub"
}

make_cargo_tagged() {
    mkdir -p "$1/debug"
    printf 'Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag created by cargo.\n' \
        > "$1/CACHEDIR.TAG"
    echo artifact > "$1/debug/libstale.rlib"
}

age_tree() {
    find "$1" -exec touch -t 200001010000 {} +
}

set_size() {
    printf '%s\t%s\n' "$1" "$2" >> "$state/du-sizes"
}

# make_target DIR ORDINARY_KB KACHE_KB; an empty size omits that cache kind.
make_target() {
    local target="$1" ordinary="$2" kache="$3"
    mkdir -p "$target/debug/deps"
    echo dep > "$target/debug/deps/libdep.rlib"
    if [[ -n "$ordinary" ]]; then
        mkdir -p "$target/debug/incremental/crate-1abc"
        echo graph > "$target/debug/incremental/crate-1abc/dep-graph.bin"
        set_size "$target/debug/incremental" "$ordinary"
    fi
    if [[ -n "$kache" ]]; then
        mkdir -p "$target/debug/incremental.kache-auto/crate-2def"
        echo graph > "$target/debug/incremental.kache-auto/crate-2def/dep-graph.bin"
        set_size "$target/debug/incremental.kache-auto" "$kache"
    fi
}

set_df() {
    printf 'Filesystem 1024-blocks Used Available Capacity Mounted on\n/dev/fixture 1 1 %s 50%% /\n' "$1" \
        > "$state/df.out"
}

write_stub_program

# ---------------------------------------------------------------------------
# Running sweep.sh

# run_sweep [NAME=VALUE ...] -- ROOT ...
run_sweep() {
    local extra
    extra=()
    while [[ $# -gt 0 && "$1" != "--" ]]; do
        extra+=("$1")
        shift
    done
    shift
    set +e
    (
        cd "$fx/cwd" && env -i \
            PATH="$stubs:$tools" \
            HOME="$home" \
            LC_ALL=C \
            TMPDIR="$fx/tmp" \
            XDG_CACHE_HOME="$home/.cache" \
            XDG_CONFIG_HOME="$home/.config" \
            XDG_DATA_HOME="$home/.local/share" \
            XDG_STATE_HOME="$home/.local/state" \
            CARGO_HOME="$home/.cargo" \
            CARGO_TARGET_DIR="$fx/cargo target" \
            SWEEP_ORPHAN_DIRS="$fx/orphans" \
            ${extra[@]+"${extra[@]}"} \
            "$bash_bin" "$sweep" "$@"
    ) > "$state/stdout" 2> "$state/stderr"
    status=$?
    set -e
}

# ---------------------------------------------------------------------------
# Assertions

show_output() {
    echo "--- stdout" >&2
    cat "$state/stdout" >&2
    echo "--- stderr" >&2
    cat "$state/stderr" >&2
}

assert_status() {
    if [[ "$status" -ne "$1" ]]; then
        fail "exit status $status, expected $1"
        show_output
    fi
}

# assert_log NAME LINE ...; no lines means the stub was never invoked.
assert_log() {
    local name="$1" expected actual=""
    shift
    expected="$(if [[ $# -gt 0 ]]; then printf '%s\n' "$@"; fi)"
    [[ -f "$state/$name.log" ]] && actual="$(cat "$state/$name.log")"
    if [[ "$actual" != "$expected" ]]; then
        fail "$name invocations differ"
        printf -- '--- expected\n%s\n--- actual\n%s\n' "$expected" "$actual" >&2
    fi
}

assert_output_has() {
    grep -qF -- "$2" "$state/$1" || fail "$1 lacks: $2"
}

assert_output_lacks() {
    if grep -qF -- "$2" "$state/$1"; then fail "$1 unexpectedly has: $2"; fi
}

assert_exists() {
    [[ -e "$1" ]] || fail "missing: $1"
}

assert_gone() {
    if [[ -e "$1" ]]; then fail "not removed: $1"; fi
}

assert_sentinel() {
    assert_exists "$home/.cache/stale target/CACHEDIR.TAG"
    assert_exists "$home/.cache/stale target/debug/libstale.rlib"
    assert_exists "$home/.cache/unrelated file"
}

# The three cargo-sweep passes for each ROOT in order: cargo_expected DAYS CAP ROOT ...
cargo_lines=()
cargo_expected() {
    local days="$1" cap="$2" r
    shift 2
    cargo_lines=()
    for r in "$@"; do
        cargo_lines+=("<sweep><-r><--installed><$r>")
        cargo_lines+=("<sweep><-r><--time><$days><$r>")
        cargo_lines+=("<sweep><-r><--maxsize><$cap><$r>")
    done
}

# A completed run: exit 0, done, the given cargo passes, snapshot thinning,
# in-scope orphan removed, external sentinel intact.
assert_completed() {
    local days="$1" cap="$2"
    shift 2
    assert_status 0
    assert_output_has stdout "sweep: done"
    cargo_expected "$days" "$cap" "$@"
    assert_log cargo "${cargo_lines[@]}"
    assert_log tmutil "<thinlocalsnapshots></><9999999999>"
    assert_gone "$fx/orphans/agent build"
    assert_sentinel
}

# A pressure-cap run whose free space could not be read.
assert_unavailable_fallback() {
    assert_completed 14 120GB "$root"
    assert_output_has stderr "free space unavailable -- applying maxsize backstop"
}

# ---------------------------------------------------------------------------
# Cases

case_space_above_floor() {
    local free
    for free in $(( FLOOR_KB + 1 )) "000$(( FLOOR_KB * 2 ))" 9223372036854775807; do
        new_fixture "free $free"
        set_df "$free"
        run_sweep -- "$root"
        assert_completed 14 200GB "$root"
        assert_log df "<-Pk><$root>"
        assert_output_has stdout "floor -- applying unconditional cap"
    done
}

case_space_at_floor() {
    new_fixture "free = floor"
    set_df "$FLOOR_KB"
    run_sweep -- "$root"
    assert_completed 14 200GB "$root"
    assert_output_has stdout "100.0 GiB free >= 100.0 GiB floor -- applying unconditional cap"
}

case_space_below_floor() {
    new_fixture "free = floor - 1 KiB"
    set_df $(( FLOOR_KB - 1 ))
    run_sweep -- "$root"
    assert_completed 14 120GB "$root"
    assert_output_has stdout "< 100.0 GiB floor -- applying maxsize backstop"
}

case_space_malformed() {
    local value
    for value in Available -5 12.5 N/A 1e12 9223372036854775808 99999999999999999999; do
        new_fixture "free $value"
        set_df "$value"
        run_sweep -- "$root"
        assert_unavailable_fallback
    done
    new_fixture "header only"
    printf 'Filesystem 1024-blocks Used Available Capacity Mounted on\n' > "$state/df.out"
    run_sweep -- "$root"
    assert_unavailable_fallback
}

case_space_empty() {
    new_fixture "no output"
    run_sweep -- "$root"
    assert_unavailable_fallback
    new_fixture "blank lines"
    printf '\n\n' > "$state/df.out"
    run_sweep -- "$root"
    assert_unavailable_fallback
}

case_space_query_failed() {
    new_fixture "df fails silently"
    echo 1 > "$state/df.status"
    run_sweep -- "$root"
    assert_unavailable_fallback
    # The figure would select the hard cap if the failed run's output counted.
    new_fixture "df fails after numeric output"
    set_df $(( FLOOR_KB * 2 ))
    echo 2 > "$state/df.status"
    run_sweep -- "$root"
    assert_unavailable_fallback
    assert_output_lacks stdout "[capacity]"
}

case_incremental_at_budget() {
    new_fixture "sum = budget"
    set_df $(( FLOOR_KB * 2 ))
    make_target "$root/target" $(( 10 * GIB )) $(( 5 * GIB ))
    run_sweep -- "$root"
    assert_completed 14 200GB "$root"
    assert_exists "$root/target/debug/incremental/crate-1abc/dep-graph.bin"
    assert_exists "$root/target/debug/incremental.kache-auto/crate-2def/dep-graph.bin"
    assert_output_lacks stdout "[incremental]"
}

case_incremental_over_budget() {
    new_fixture "each kind under, sum over"
    set_df $(( FLOOR_KB * 2 ))
    make_target "$root/target" $(( 8 * GIB )) $(( 8 * GIB ))
    run_sweep -- "$root"
    assert_completed 14 200GB "$root"
    assert_gone "$root/target/debug/incremental"
    assert_gone "$root/target/debug/incremental.kache-auto"
    assert_exists "$root/target/debug/deps/libdep.rlib"
    assert_exists "$root/src/main.rs"
    assert_output_has stdout "16.0 GiB > 15.0 GiB combined cap -- removing incremental caches under $root/target"
}

case_incremental_one_kind() {
    local other
    new_fixture "single kind over budget"
    other="$fx/kache root"
    set_df $(( FLOOR_KB * 2 ))
    make_target "$root/target" $(( INCREMENTAL_BUDGET_KB + 1 )) ""
    make_target "$other/target" "" $(( INCREMENTAL_BUDGET_KB + 1 ))
    make_target "$root/small/target" $(( INCREMENTAL_BUDGET_KB )) ""
    make_target "$other/small/target" "" $(( INCREMENTAL_BUDGET_KB ))
    run_sweep -- "$root" "$other"
    assert_completed 14 200GB "$root" "$other"
    assert_gone "$root/target/debug/incremental"
    assert_gone "$other/target/debug/incremental.kache-auto"
    assert_exists "$root/target/debug/deps/libdep.rlib"
    assert_exists "$other/target/debug/deps/libdep.rlib"
    assert_exists "$root/small/target/debug/incremental/crate-1abc/dep-graph.bin"
    assert_exists "$other/small/target/debug/incremental.kache-auto/crate-2def/dep-graph.bin"
}

case_incremental_empty() {
    local bare
    new_fixture "no caches"
    bare="$fx/no target root"
    mkdir -p "$bare"
    set_df $(( FLOOR_KB * 2 ))
    make_target "$root/target" "" ""
    mkdir -p "$root/crates/empty/target/debug/incremental"
    run_sweep -- "$root" "$bare"
    assert_completed 14 200GB "$root" "$bare"
    assert_exists "$root/target/debug/deps/libdep.rlib"
    assert_exists "$root/crates/empty/target/debug/incremental"
    assert_output_lacks stdout "[incremental]"
}

case_incremental_per_target() {
    new_fixture "two targets, one root"
    set_df $(( FLOOR_KB * 2 ))
    # 20 GiB from two sub-budget kinds, beside a 10 GiB target; the 30 GiB
    # root-wide sum would remove both if the budget were not per target.
    make_target "$root/target" $(( 12 * GIB )) $(( 8 * GIB ))
    make_target "$root/crates/inner/target" $(( 6 * GIB )) $(( 4 * GIB ))
    run_sweep -- "$root"
    assert_completed 14 200GB "$root"
    assert_gone "$root/target/debug/incremental"
    assert_gone "$root/target/debug/incremental.kache-auto"
    assert_exists "$root/crates/inner/target/debug/incremental/crate-1abc/dep-graph.bin"
    assert_exists "$root/crates/inner/target/debug/incremental.kache-auto/crate-2def/dep-graph.bin"
}

case_configuration_overrides() {
    local caps="SWEEP_MAX_SIZE=50GB SWEEP_HARD_MAX_SIZE=300GB"

    new_fixture "caps, age, incremental, floor 010 below"
    # 9 GiB free: under a base-10 floor of 10 GiB, over an octal reading of 8.
    set_df $(( 9 * GIB ))
    make_target "$root/target" $(( GIB + 1 )) ""
    make_target "$root/crates/a/target" "" $(( GIB ))
    run_sweep $caps SWEEP_TIME_DAYS=3 SWEEP_INCREMENTAL_MAX_GIB=1 SWEEP_MIN_FREE_GIB=010 -- "$root"
    assert_completed 3 50GB "$root"
    assert_gone "$root/target/debug/incremental"
    assert_exists "$root/crates/a/target/debug/incremental.kache-auto/crate-2def/dep-graph.bin"
    assert_output_has stdout "9.0 GiB free < 10.0 GiB floor"

    local floor free
    for floor in 010:$(( 10 * GIB )) 007:$(( 7 * GIB )) 0:0 000:0 8796093022207:9223372036854775807; do
        free="${floor#*:}"
        floor="${floor%%:*}"
        new_fixture "floor $floor at free $free"
        set_df "$free"
        run_sweep $caps SWEEP_MIN_FREE_GIB="$floor" -- "$root"
        assert_completed 14 300GB "$root"
    done
    new_fixture "max floor, free 1 KiB short"
    set_df 9223372036853727231
    run_sweep $caps SWEEP_MIN_FREE_GIB=8796093022207 -- "$root"
    assert_completed 14 50GB "$root"

    local setting
    for setting in omitted empty; do
        for free in "$FLOOR_KB:200GB" "$(( FLOOR_KB - 1 )):120GB"; do
            new_fixture "floor $setting, free ${free%%:*}"
            set_df "${free%%:*}"
            if [[ "$setting" == empty ]]; then
                run_sweep SWEEP_MIN_FREE_GIB= -- "$root"
            else
                run_sweep -- "$root"
            fi
            assert_completed 14 "${free#*:}" "$root"
        done
    done
}

case_configuration_invalid_floor() {
    local value
    new_fixture "invalid floors"
    set_df $(( FLOOR_KB * 2 ))
    make_target "$root/target" $(( 8 * GIB )) $(( 8 * GIB ))
    for value in -1 1.5 abc " 5" +5 0x10 1e3 8796093022208 99999999999999999999; do
        label="floor '$value'"
        run_sweep SWEEP_MIN_FREE_GIB="$value" -- "$root"
        assert_status 2
        assert_output_has stderr "SWEEP_MIN_FREE_GIB must be an integer from 0 to 8796093022207, got: $value"
        assert_output_lacks stdout "sweep: done"
        assert_log cargo
        assert_log df
        assert_log du
        assert_log tmutil
        assert_exists "$root/target/debug/incremental/crate-1abc/dep-graph.bin"
        assert_exists "$root/target/debug/incremental.kache-auto/crate-2def/dep-graph.bin"
        assert_exists "$fx/orphans/agent build/CACHEDIR.TAG"
        assert_sentinel
    done
}

# Bash's cd prints its destination when CDPATH supplies it, which would leak
# into a path captured from cd. "$fx/cdpath" is an empty fixture-owned entry.
case_orphan_cdpath_relative_root() {
    new_fixture "relative root under CDPATH"
    set_df $(( FLOOR_KB * 2 ))
    mkdir -p "$fx/cdpath"
    make_cargo_tagged "$fx/cwd/active root"
    make_cargo_tagged "$fx/cwd/old build"
    age_tree "$fx/cwd"
    run_sweep CDPATH=".:$fx/cdpath" SWEEP_ORPHAN_DIRS="$fx/cwd:$fx/orphans" -- "active root"
    assert_completed 14 200GB "active root"
    assert_exists "$fx/cwd/active root/CACHEDIR.TAG"
    assert_exists "$fx/cwd/active root/debug/libstale.rlib"
    assert_gone "$fx/cwd/old build"
}

case_orphan_cdpath_relative_target() {
    new_fixture "relative CARGO_TARGET_DIR under CDPATH"
    set_df $(( FLOOR_KB * 2 ))
    mkdir -p "$fx/cdpath"
    make_cargo_tagged "$fx/cwd/active target"
    make_cargo_tagged "$fx/cwd/old build"
    age_tree "$fx/cwd"
    run_sweep CDPATH=".:$fx/cdpath" CARGO_TARGET_DIR="active target" \
        SWEEP_ORPHAN_DIRS="$fx/cwd:$fx/orphans" -- "$root"
    assert_completed 14 200GB "$root"
    assert_exists "$fx/cwd/active target/CACHEDIR.TAG"
    assert_exists "$fx/cwd/active target/debug/libstale.rlib"
    assert_gone "$fx/cwd/old build"

    # Candidates are resolved through cd too: a bare relative scan location
    # goes through CDPATH, while "." and an absolute location do not.
    local scan
    for scan in scan . "@abs@"; do
        new_fixture "absolute target, scan location '$scan', under CDPATH"
        [[ "$scan" == "@abs@" ]] && scan="$fx/cwd/scan"
        set_df $(( FLOOR_KB * 2 ))
        mkdir -p "$fx/cdpath"
        make_cargo_tagged "$fx/cwd/scan/active target"
        make_cargo_tagged "$fx/cwd/scan/old build"
        age_tree "$fx/cwd/scan"
        run_sweep CDPATH=".:$fx/cdpath" CARGO_TARGET_DIR="$fx/cwd/scan/active target" \
            SWEEP_ORPHAN_DIRS="$scan:$fx/orphans" -- "$root"
        assert_completed 14 200GB "$root"
        assert_exists "$fx/cwd/scan/active target/CACHEDIR.TAG"
        assert_exists "$fx/cwd/scan/active target/debug/libstale.rlib"
        assert_gone "$fx/cwd/scan/old build"
    done
}

case_other_passes_preserve_artifacts() {
    local active
    new_fixture "full pass order"
    set_df $(( FLOOR_KB * 2 ))
    make_target "$root/target" $(( 16 * GIB )) $(( GIB ))
    mkdir -p "$root/target/debug/.fingerprint/crate-1abc" "$root/target/release"
    echo fp > "$root/target/debug/.fingerprint/crate-1abc/lib-crate"
    echo not-a-cache > "$root/target/release/incremental"
    echo notes > "$root/target/debug/incremental notes.txt"
    # CARGO_TARGET_DIR inside the scanned location is in use, not orphaned.
    active="$fx/orphans/active target"
    make_cargo_tagged "$active"
    age_tree "$active"
    run_sweep CARGO_TARGET_DIR="$active" -- "$root"
    assert_completed 14 200GB "$root"
    if [[ "$(grep -c -- '<--maxsize>' "$state/cargo.log")" -ne 1 ]]; then
        fail "expected exactly one --maxsize invocation"
    fi
    assert_gone "$root/target/debug/incremental"
    assert_gone "$root/target/debug/incremental.kache-auto"
    assert_exists "$root/target/debug/deps/libdep.rlib"
    assert_exists "$root/target/debug/.fingerprint/crate-1abc/lib-crate"
    assert_exists "$root/target/release/incremental"
    assert_exists "$root/target/debug/incremental notes.txt"
    assert_exists "$root/src/main.rs"
    assert_exists "$active/CACHEDIR.TAG"
    assert_output_has stdout "[orphan]"
}

"case_$case_id"

if (( failures > 0 )); then
    echo "sweep-tests[$case_id]: $failures assertion(s) failed" >&2
    exit 1
fi
echo "sweep-tests[$case_id]: ok"
