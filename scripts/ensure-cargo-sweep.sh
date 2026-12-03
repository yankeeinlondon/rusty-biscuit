#!/usr/bin/env bash
# Install cargo-sweep when it is missing. Shared by `just _ensure-cargo-sweep`
# and `just sweep`, which runs it only after scope discovery and the
# active-build check.
set -euo pipefail

script_dir=$(CDPATH= cd -- "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
source "$script_dir/cargo-path.sh"

if cargo sweep --version &> /dev/null; then
    exit 0
fi

if command -v cargo-binstall &> /dev/null; then
    RUSTC_WRAPPER="" cargo binstall --no-confirm cargo-sweep \
        || RUSTC_WRAPPER="" cargo install --locked cargo-sweep
else
    RUSTC_WRAPPER="" cargo install --locked cargo-sweep
fi
