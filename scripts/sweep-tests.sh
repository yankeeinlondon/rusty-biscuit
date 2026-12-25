#!/usr/bin/env bash
# Runs one group of the sweep's own tests (scripts/test-sweep.py) for CI.
#
# usage: bash scripts/sweep-tests.sh <case>
#
# Exits 0 only when that group passed; an unknown case or a wrong argument
# count exits 2. The case IDs are the ones the `sweep` maintenance
# registration lists (ci-planner/lib/src/maintenance/sweep.rs); the CI runner
# invokes this script once per listed case and records one result each.
#
# Only groups that pass without Cargo are here, because these CI cells install
# no toolchain. Run `python3 scripts/test-sweep.py` for the whole suite.
set -euo pipefail

usage() {
    echo "usage: bash scripts/sweep-tests.sh <case>" >&2
    exit 2
}

[[ $# -eq 1 ]] || usage
case "$1" in
    estimate) group=EstimateTests ;;
    fingerprint_search) group=FingerprintSearchTests ;;
    launcher) group=LauncherTests ;;
    mirror_parent) group=MirrorParentTests ;;
    preflight) group=PreflightTests ;;
    remote_quoting) group=RemoteQuotingTests ;;
    worktree_list_shape) group=WorktreeListShapeTests ;;
    *) usage ;;
esac

here="$(CDPATH='' cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
exec python3 -B "$here/test-sweep.py" "$group"
