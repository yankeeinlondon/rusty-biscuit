#!/usr/bin/env bash
# Scheduled runner for the Unix Cargo sweep on macOS, and the entry point for
# installing, removing, and inspecting its launchd agent (sweep-schedule.py).
#
# Usage: macos-cargo-sweep.sh <run|install|uninstall|status>
#
# `run` sweeps every live worktree of this checkout's repository; launchd
# records its output in ~/Library/Logs/rusty-biscuit-sweep.log.
# sweep-schedule.py reads the newest bracketed block's outcome line and exit
# status as the result of launchd's last run.
# sweep-schedule-contract: 1
set -euo pipefail

# Copies stdin to stdout and keeps reading after a write fails, so an output
# that stops accepting writes never stops the cleanup writing into it. Returns
# 1 after naming the lost history on stderr, which launchd may point at the
# same unwritable log.
relay() {
    local reason
    { reason=$(cat 2>&1 >&3) && return 0; } 3>&1
    cat > /dev/null
    reason=${reason##*: }
    echo "sweep: history unavailable: could not write the run's output: ${reason:-the output was closed}" >&2 || true
    return 1
}

operation="${1:-status}"
script_dir=$(CDPATH= cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd -P)

case "$operation" in
    run)
        # Bracketed before anything can fail, so a run that stops before
        # worktree discovery still leaves its own block, never an older one.
        # launchd opens the log, but these writes are the runner's: a log that
        # stops accepting them (a full volume) loses the history, never the
        # cleanup, and the nonzero exit keeps that visible as launchd's result.
        set +e
        {
            echo "=== $(date -u +%Y-%m-%dT%H:%M:%S+00:00) ==="
            # shellcheck source=scripts/cargo-path.sh
            (source "$script_dir/cargo-path.sh" && cd -- "$repo_root" && bash "$script_dir/sweep.sh" < /dev/null) 2>&1
            status=$?
            echo "=== exit $status ==="
            exit "$status"
        } | relay
        results=("${PIPESTATUS[@]}")
        set -e
        status=${results[0]}
        if [[ ${results[1]} -ne 0 && $status -eq 0 ]]; then
            status=1
        fi
        exit "$status"
        ;;
    install | uninstall | status)
        exec python3 -B "$script_dir/sweep-schedule.py" macos "$operation"
        ;;
    *) printf 'Unknown sweep schedule operation: %s\n' "$operation" >&2; exit 2 ;;
esac
