#!/usr/bin/env bash
# Scheduled runner for the Unix Cargo sweep on macOS, and the entry point for
# installing, removing, and inspecting its launchd agent (sweep-schedule.py).
#
# Usage: macos-cargo-sweep.sh <run|install|uninstall|status>
#
# `run` sweeps every live worktree of this checkout's repository; launchd
# records its output in ~/Library/Logs/rusty-biscuit-sweep.log.
# sweep-schedule-contract: 1
set -euo pipefail

operation="${1:-status}"
script_dir=$(CDPATH= cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd -P)

case "$operation" in
    run)
        # shellcheck source=scripts/cargo-path.sh
        source "$script_dir/cargo-path.sh"
        cd -- "$repo_root"
        exec bash "$script_dir/sweep.sh" < /dev/null
        ;;
    install | uninstall | status)
        exec python3 -B "$script_dir/sweep-schedule.py" macos "$operation"
        ;;
    *) printf 'Unknown sweep schedule operation: %s\n' "$operation" >&2; exit 2 ;;
esac
