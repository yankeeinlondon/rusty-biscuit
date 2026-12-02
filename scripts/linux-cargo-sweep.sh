#!/usr/bin/env bash
# Scheduled runner for the Unix Cargo sweep on Linux and WSL2, and the entry
# point for installing, removing, and inspecting its schedule. Counterpart to
# scripts/windows-cargo-sweep.ps1, which schedules the native Windows policy
# and does not see a WSL2 guest's filesystem at all.
#
# Usage: linux-cargo-sweep.sh <run|install|uninstall|status> [ROOT ...]
#
# `run` sweeps every live worktree of this checkout's repository, or only the
# given ROOTs, and appends the result to the log. sweep-schedule.py owns the
# registration: a systemd user timer where a user manager is usable, because
# a dev host is routinely off at 04:00 and `Persistent=true` catches up the
# missed run on next boot, else cron (build-linux: `~/.config` is a read-only
# CIFS mount).
# sweep-schedule-contract: 1
set -euo pipefail

script_dir=$(CDPATH= cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
repo_root=$(CDPATH= cd -- "$script_dir/.." && pwd -P)
log_path="${SWEEP_LOG:-${XDG_STATE_HOME:-$HOME/.local/state}/rusty-biscuit-sweep.log}"

operation="${1:-status}"
shift || true

case "$operation" in
    run)
        # Both schedulers hand this script a minimal PATH that omits Cargo's bin
        # directory, so sweep.sh's `cargo sweep` calls would exit 127. Sourced
        # here rather than pinned into the systemd unit so the cron path gets it
        # too, and so a relocated CARGO_HOME still resolves.
        # shellcheck source=scripts/cargo-path.sh
        source "$script_dir/cargo-path.sh"
        # Without ROOTs the policy discovers the worktrees from this checkout.
        [[ $# -gt 0 ]] || cd -- "$repo_root"

        mkdir -p "$(dirname "$log_path")"
        # sweep-schedule.py reads the last `=== exit N ===` line as the
        # cron schedule's last result.
        status=0
        {
            echo "=== $(date -Is) ==="
            bash "$script_dir/sweep.sh" "$@" 2>&1 < /dev/null || status=$?
            echo "=== exit $status ==="
        } >> "$log_path"
        # Keep the log from growing without bound, which is the failure this
        # whole script exists to prevent.
        if [[ $(wc -l < "$log_path") -gt 2000 ]]; then
            tail -n 1000 "$log_path" > "$log_path.tmp" && mv "$log_path.tmp" "$log_path"
        fi
        tail -n 20 "$log_path"
        exit "$status"
        ;;

    install | uninstall | status)
        python3 -B "$script_dir/sweep-schedule.py" linux "$operation"
        if [[ "$operation" == status && -f "$log_path" ]]; then
            echo "--- last run ---"
            tail -n 5 "$log_path"
        fi
        ;;

    *)
        echo "usage: linux-cargo-sweep.sh <run|install|uninstall|status> [ROOT ...]" >&2
        exit 2
        ;;
esac
