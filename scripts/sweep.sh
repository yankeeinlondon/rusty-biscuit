#!/usr/bin/env bash
# Prune Cargo target directories, which Cargo never garbage-collects.
#
# Usage: sweep.sh [--dry-run] [ROOT ...]
#
# Without ROOTs, sweeps every live worktree of the Git repository that
# contains the current directory, primary checkout first. With ROOTs, sweeps
# only those directories. --dry-run previews the same passes without changing
# anything. The policy, its SWEEP_* settings, and the reports live in
# sweep-report.py; this launcher keeps the entry point the schedulers and
# `just sweep` call.
#
# Swept artifacts come back as link-restores rather than recompiles when a host
# has opted into kache as the rustc wrapper; activation is a per-host decision
# and nothing here assumes it. Sweep remains required either way because Cargo
# does not garbage-collect target directories, and a lean target/ keeps kache's
# per-crate keying fast (~100x slower on huge trees).
# Decisions and sizing evidence: docs/kache-strategy.md.
# sweep-schedule-contract: 1
set -euo pipefail

script_dir=$(CDPATH= cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
exec python3 -B "$script_dir/sweep-report.py" "$@"
