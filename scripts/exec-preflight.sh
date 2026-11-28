#!/usr/bin/env bash
# Refuse to start a timed macOS test run while the host cannot start a new
# executable promptly.
#
# macOS checks a new file's code signature on its first exec, before `main`.
# When that service (`syspolicyd`) is backlogged, every fresh executable a test
# starts, and at worst every test process, waits at `_dyld_start`: unrelated
# 0.01 s tests then report `TIMEOUT [30s]` together, a later rerun passes, and
# nothing in the failed run says why. Nextest runs this as a setup script after
# its build and listing and before the first test, so the wait lands here,
# where there is no test timeout, and is named.
#
# The probe starts a fresh copy of a tiny binary and a freshly written script,
# the two shapes that have stalled here. A slow start is reported and the run
# continues; a stalled one is sampled once (the `sample` report shows where it
# waits) and, past the bound, the run is refused before any test starts.
set -euo pipefail

[[ "$(uname -s)" == "Darwin" ]] || exit 0

readonly bound_seconds=60
readonly notice_seconds=2   # report a start that took this long
readonly sample_seconds=5   # sample a probe still waiting this long

root="${NEXTEST_WORKSPACE_ROOT:-$(pwd)}"
report_dir="${CARGO_TARGET_DIR:-$root/target}/exec-stall"
probe_dir="$(mktemp -d "${TMPDIR:-/tmp}/exec-preflight.XXXXXX")"
trap 'rm -rf "$probe_dir"' EXIT

cp /usr/bin/true "$probe_dir/binary"
printf '#!/bin/sh\nexit 0\n' > "$probe_dir/script"
chmod +x "$probe_dir/script"

SECONDS=0
"$probe_dir/binary" & binary_pid=$!
"$probe_dir/script" & script_pid=$!

sampled=""
while kill -0 "$binary_pid" 2>/dev/null || kill -0 "$script_pid" 2>/dev/null; do
    if (( SECONDS >= bound_seconds )); then
        kill -9 "$binary_pid" "$script_pid" 2>/dev/null || true
        echo "exec preflight: a fresh executable has not started after ${bound_seconds} s." >&2
        echo "macOS's code-signing check (syspolicyd) or the filesystem is stalled, so every test would time out; no test was started." >&2
        [[ -n "$sampled" ]] && echo "Where the probe waited: $sampled-*.txt" >&2
        echo "See the os skill's macOS page (first-run code-signing cost) before rerunning." >&2
        exit 1
    fi
    if [[ -z "$sampled" ]] && (( SECONDS >= sample_seconds )) && command -v sample >/dev/null 2>&1; then
        mkdir -p "$report_dir"
        sampled="$report_dir/$(date +%Y%m%dT%H%M%S)"
        for pid in "$binary_pid" "$script_pid"; do
            if kill -0 "$pid" 2>/dev/null; then
                sample "$pid" 1 -file "$sampled-$pid.txt" >/dev/null 2>&1 || true
            fi
        done
    fi
    sleep 0.1
done
wait "$binary_pid" "$script_pid" || true

elapsed=$SECONDS
if (( elapsed >= notice_seconds )); then
    echo "exec preflight: a fresh executable took about ${elapsed} s to start (normally under 0.2 s)." >&2
    echo "macOS's code-signing check (syspolicyd) is backlogged; a test over its budget in this run may be waiting on it rather than slow itself." >&2
    [[ -n "$sampled" ]] && echo "Where the probe waited: $sampled-*.txt" >&2
fi
exit 0
