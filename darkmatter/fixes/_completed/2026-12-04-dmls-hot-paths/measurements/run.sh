#!/usr/bin/env bash
# Takes the samples in this directory. Run on an idle Linux host, after
#   cargo build --release --locked -p darkmatter-lsp --bin dmls
#   cp darkmatter/fixes/2026-12-04-dmls-hot-paths/measurements/cold-index.rs \
#      darkmatter/dmls/examples/cold_index_sample.rs
#   cargo build --release --locked -p darkmatter-lsp --example cold_index_sample
# (then remove the example). Usage: run.sh <output directory>
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
repo=$(git -C "$here" rev-parse --show-toplevel)
target=$(cd "$repo" && cargo metadata --no-deps --format-version 1 \
    | python3 -c 'import json, sys; print(json.load(sys.stdin)["target_directory"])')
drivers=$repo/darkmatter/reviews/2026-12-04-dmls-perf/measure
out=$1
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out" "$work/tiny"
cp "$here"/tiny/*.md "$work/tiny"
git -C "$work/tiny" init -q
git -C "$work/tiny" add -A

session() { # <name> <root> <document>
    for n in 1 2; do
        python3 "$drivers/latency-driver.py" --dmls "$target/release/dmls" --root "$2" --doc "$3" \
            --out "$work/$1-$n" --cache "$work/cache-$1-$n" --no-index --edits 30 > /dev/null
        cp "$work/$1-$n/result.json" "$out/$1-$n.json"
        python3 "$here/stage-times.py" "$work/$1-$n/server.log" > "$out/$1-$n.stages.json"
    done
}
uptime > "$out/load.txt"
session tiny "$work/tiny" a.md
session lifecycle "$repo" prompts/_implement/implement-plan.md
session large "$repo" darkmatter/docs/lsp/indexing.md
mkdir "$work/store"
python3 "$drivers/cpu-time.py" -n 1 -- "$target/release/examples/cold_index_sample" \
    "$repo" "$work/store" "$out/cold-index.json" > "$out/cold-index.cpu.txt"
uptime >> "$out/load.txt"
