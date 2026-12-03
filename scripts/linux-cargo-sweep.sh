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

# Copies stdin to the file $1, or to stdout without one, and keeps reading
# after a write fails, so a sink that stops accepting output (a full log
# volume, a closed scheduler pipe) never stops the cleanup writing into it.
# Returns 1 after naming the lost history on stderr.
relay() {
    local reason
    if [[ $# -gt 0 ]]; then
        reason=$(cat 2>&1 >> "$1") && return 0
    else
        { reason=$(cat 2>&1 >&3) && return 0; } 3>&1
    fi
    cat > /dev/null
    reason=${reason##*: }
    echo "sweep: history unavailable: could not write to ${1:-the scheduler output}: ${reason:-the output was closed}" >&2 || true
    return 1
}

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

        # Unavailable history never stops the cleanup: skipping it would let
        # the disk fill, which is the failure this whole script exists to
        # prevent. The run's output then goes to the scheduler (journal or cron
        # mail), and a nonzero exit keeps the lost history visible as the last
        # result.
        history=$log_path
        if ! reason=$({ mkdir -p -- "$(dirname -- "$log_path")" && : >> "$log_path"; } 2>&1); then
            echo "sweep: history unavailable: could not append to $log_path: ${reason##*: }" >&2 || true
            history=""
        fi
        # sweep-schedule.py reads the newest bracketed block's outcome line
        # and exit status as cron's last result, and as the systemd timer's
        # when the block's start falls within that run.
        set +e
        {
            echo "=== $(date -Is) ==="
            bash "$script_dir/sweep.sh" "$@" 2>&1 < /dev/null
            status=$?
            echo "=== exit $status ==="
            exit "$status"
        } | relay ${history:+"$history"}
        results=("${PIPESTATUS[@]}")
        set -e
        status=${results[0]}
        if [[ ${results[1]} -ne 0 || -z $history ]]; then
            exit $((status == 0 ? 1 : status))
        fi
        # Keep the log from growing without bound, which is the failure this
        # whole script exists to prevent. A log that can be appended to but not
        # read is left as it is: the run's own result is already recorded, so a
        # trim that fails is reported without changing it.
        if [[ -f $log_path ]] && lines=$(wc -l < "$log_path" 2> /dev/null) && [[ $lines -gt 2000 ]]; then
            if ! reason=$({ tail -n 1000 "$log_path" > "$log_path.tmp" && mv -- "$log_path.tmp" "$log_path"; } 2>&1); then
                rm -f -- "$log_path.tmp" 2> /dev/null || true
                echo "sweep: $log_path was not trimmed: ${reason##*: }" >&2 || true
            fi
        fi
        tail -n 20 "$log_path" 2> /dev/null || true
        exit "$status"
        ;;

    install | uninstall | status)
        # Status ends with the tail of each registered job's log, named with
        # its source; this shell's SWEEP_LOG describes a manual run, not the job.
        exec python3 -B "$script_dir/sweep-schedule.py" linux "$operation"
        ;;

    *)
        echo "usage: linux-cargo-sweep.sh <run|install|uninstall|status> [ROOT ...]" >&2
        exit 2
        ;;
esac
