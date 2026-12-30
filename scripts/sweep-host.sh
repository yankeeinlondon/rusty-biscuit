#!/usr/bin/env bash
set -euo pipefail

operation="$1"
host="${2:-}"
case "$operation" in
    run | status | install | uninstall) ;;
    *) echo "sweep: unknown operation: $operation" >&2; exit 2 ;;
esac

case "${SWEEP_STATUS_RENDER:-}" in
    plain | bold | color) render="$SWEEP_STATUS_RENDER" ;;
    *)
        render=plain
        if [[ -t 1 && "${TERM:-dumb}" != dumb ]]; then
            render=bold
            if [[ -z "${NO_COLOR:-}" ]]; then render=color; fi
        fi
        ;;
esac

if [[ ( "$operation" == status || "$operation" == run ) && "$host" != all && -t 1 && -t 2 &&
      "${TERM:-dumb}" != dumb && -z "${SWEEP_STATUS_RENDER+x}" ]]; then
    caption="Scanning sweep candidates"
    if [[ "$operation" == run ]]; then caption="Sweeping Cargo artifacts"; fi
    if [[ -n "$host" ]]; then
        caption+=" on $host"
    fi
    (
        sleep 0.25
        while :; do
            for frame in '|' '/' '-' '\'; do
                printf '\r\033[K%s  %s' "$frame" "$caption" >&2
                sleep 0.12
            done
        done
    ) &
    spinner=$!
    stop_spinner() {
        kill "$spinner" 2>/dev/null || true
        wait "$spinner" 2>/dev/null || true
        printf '\r\033[K' >&2
    }
    trap stop_spinner EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    result=0
    # A build wait can last indefinitely. Stream its first message immediately
    # and retire the spinner before the terminal starts displaying output.
    SWEEP_STATUS_RENDER="$render" bash "${BASH_SOURCE[0]}" "$operation" "$host" 2>&1 | {
        if IFS= read -r first; then
            stop_spinner
            printf '%s\n' "$first"
            cat
        fi
    } || result=$?
    stop_spinner
    trap - EXIT INT TERM
    exit "$result"
fi

if [[ "$operation" == install || "$operation" == uninstall ]]; then
    if [[ -n "$host" ]]; then
        echo "Sweep schedule changes apply to the local host." >&2
        exit 2
    fi
elif [[ "$host" == all ]]; then
    failed=0
    seen=()
    for variable in local BUILD_WIN BUILD_WSL BUILD_MACOS BUILD_LINUX; do
        destination=""
        label="Local"
        if [[ "$variable" != local ]]; then
            destination="${!variable-}"
            [[ -n "$destination" ]] || continue
            label="$destination ($variable)"
            if [[ "$destination" == all ]]; then
                printf '%s: all is reserved for the host group\n' "$variable" >&2
                failed=1
                continue
            fi
            for prior in "${seen[@]+"${seen[@]}"}"; do
                [[ "$prior" != "$destination" ]] || continue 2
            done
            seen+=("$destination")
        fi
        printf '\n-- %s --\n' "$label"
        if ! bash "${BASH_SOURCE[0]}" "$operation" "$destination"; then
            printf 'Sweep %s failed for %s.\n' "$operation" "$label" >&2
            failed=1
        fi
    done
    exit "$failed"
fi

if [[ -n "$host" ]]; then
    source scripts/cross-check-hosts.sh
    calling_host_identity
    clone="$origin_host--$worktree/rusty-biscuit"
    # No PTY: stdin carries the shipped files, and BatchMode (in SSH) never prompts.
    ssh_cmd=("${SSH[@]}" -T -- "$host")
    # The native Windows rigs use PowerShell as their SSH shell. Also
    # recognize cmd so a Windows SSH alias does not need a BUILD_WIN entry.
    remote_os=$("${ssh_cmd[@]}" 'echo "sweep-powershell=$env:OS sweep-cmd=%OS%"')
    case "$remote_os" in
        *sweep-powershell=Windows_NT* | *sweep-cmd=Windows_NT*)
            # Ship this checkout's PowerShell sweep scripts on stdin so the
            # destination runs the calling version against its own checkout.
            # The fixed loader goes in the command line, which must fit
            # through cmd.exe as well as PowerShell login shells.
            loader=$(iconv -f UTF-8 -t UTF-16LE scripts/windows-sweep-remote.ps1 | base64 | tr -d '\n')
            command="powershell.exe -NoProfile -NonInteractive -OutputFormat Text -ExecutionPolicy Bypass -EncodedCommand $loader"
            if (( ${#command} >= 8191 )); then
                echo "sweep: the Windows loader no longer fits cmd.exe's 8,191-character command line" >&2
                exit 2
            fi
            bundle=$(python3 -c '
import base64, json, sys
operation, style, clone = sys.argv[1:4]
files = {name: base64.b64encode(open("scripts/" + name, "rb").read()).decode() for name in sys.argv[4:]}
bundle = {"operation": operation, "style": style, "clone": clone, "files": files}
print(base64.b64encode(json.dumps(bundle).encode()).decode())
' "$operation" "$render" "$clone" windows-cargo-sweep.ps1 windows-sweep-preview.ps1 \
                windows-sweep-scope.ps1 windows-sweep-policy.ps1 windows-sweep-schedule.ps1)
            printf '%s\n' "$bundle" | "${ssh_cmd[@]}" "$command" || exit $?
            exit 0
            ;;
        *)
            # Ship this checkout's sweep engine as a tar stream on stdin so
            # preview and cleanup run the calling version even on an older
            # fallback checkout. The fixed loader picks the checkout, which
            # anchors worktree discovery, and stages the files in a scratch
            # directory it always removes.
            loader='set -eu
unset CDPATH
operation=$1 clone=$2
coding=${CODING_DIR:-$HOME/coding}
repo=$coding/rusty-biscuit
[ -f "$repo/scripts/sweep.sh" ] || repo=$coding/$clone
if [ ! -f "$repo/scripts/sweep.sh" ]; then
    echo "No sweep checkout found on $(hostname)." >&2
    exit 1
fi
staged=$(mktemp -d "${TMPDIR:-/tmp}/rusty-biscuit-sweep.XXXXXX")
trap '"'"'rm -rf -- "$staged"'"'"' EXIT
tar -xf - -C "$staged"
cd -- "$repo"
. "$staged/cargo-path.sh"
set -- --status
[ "$operation" != run ] || set -- --install-tools --wait
status=0
python3 -B "$staged/sweep-report.py" "$@" < /dev/null || status=$?
exit "$status"'
            # Quotes stay out of the substitution itself: Bash 3.2 (macOS)
            # keeps the backslashes of a quoted replacement, Bash 5 does not.
            quote() { local sq="'" q="'\\''"; printf "'%s'" "${1//$sq/$q}"; }
            command="SWEEP_STATUS_RENDER=$(quote "$render") bash -lc $(quote "$loader") sweep $(quote "$operation") $(quote "$clone")"
            status=0
            COPYFILE_DISABLE=1 tar -C scripts -cf - sweep.sh sweep-report.py sweep_scope.py sweep-schedule.py \
                cargo-path.sh ensure-cargo-sweep.sh | "${ssh_cmd[@]}" "$command" || status=$?
            exit "$status"
            ;;
    esac
fi

platform=$(uname -s)
case "$platform" in
    CYGWIN* | MINGW* | MSYS*)
        if [[ "$operation" == status ]]; then
            exec powershell.exe -NoProfile -ExecutionPolicy Bypass \
                -File scripts/windows-sweep-preview.ps1 -Style "$render"
        fi
        wait_flag=()
        [[ "$operation" != run ]] || wait_flag=(-Wait -Style "$render")
        exec powershell.exe -NoProfile -ExecutionPolicy Bypass \
            -File scripts/windows-cargo-sweep.ps1 -Operation "$operation" "${wait_flag[@]+"${wait_flag[@]}"}"
        ;;
    Darwin | Linux) ;;
    *) echo "sweep: unsupported platform: $platform" >&2; exit 2 ;;
esac

if [[ "$operation" == install || "$operation" == uninstall ]]; then
    if [[ "$platform" == Darwin ]]; then
        exec bash scripts/macos-cargo-sweep.sh "$operation"
    fi
    exec bash scripts/linux-cargo-sweep.sh "$operation"
fi

source scripts/cargo-path.sh
result=0
if [[ "$operation" == run ]]; then
    python3 -B scripts/sweep-report.py --install-tools --wait < /dev/null || result=$?
else
    python3 -B scripts/sweep-report.py --status < /dev/null || result=$?
fi
exit "$result"
