#!/usr/bin/env bash
# Capture `claudine sequence <fleet> --dry-run --json` for the shipped fleets
# in a hermetic home with provider stubs. Usage: capture.sh <claudine-bin> <stub-bin> <out-dir>
set -u
BIN="$1"; STUB="$2"; OUT="$3"
REPO="$(git rev-parse --show-toplevel)"
WORK="$(mktemp -d /tmp/msq-capture.XXXXXX)"
mkdir -p "$WORK/home" "$WORK/bin" "$WORK/spool" "$OUT"
for p in claude codex gemini opencode goose kimi qwen kilo pi antigravity agy; do cp "$STUB" "$WORK/bin/$p"; done
FLEETS=(
$(cd "$REPO" && ls claudine/docs/research/*/_fleet.md claudine/docs/research/*/*/_fleet.md | sort)
biscuit-tui/docs/style-guide/_style-guide.md
biscuit-terminal/docs/research/multiplexing/_fleet.md
biscuit-terminal/docs/research/terminals/_fleet.md
darkmatter/docs/research/parsing/overview.md
biscuit-tui/docs/components/_build.md
)
: > "$OUT/commands.txt"
for f in "${FLEETS[@]}"; do
  name="$(echo "$f" | tr '/' '_' | sed 's/\.md$//')"
  setter=()
  rp="$(cd "$REPO" && md get "$f" initialize --output json 2>/dev/null | python3 -c 'import json,sys
try:
  v=json.load(sys.stdin)
  print(v[0]["set"]["research_prompt"])
except Exception: pass')"
  [ -n "$rp" ] && setter=("research_prompt=$rp")
  echo "claudine sequence $f --dry-run --json ${setter[*]}" >> "$OUT/commands.txt"
  (cd "$REPO" && env -i HOME="$WORK/home" USERPROFILE="$WORK/home" PATH="$WORK/bin:/usr/bin:/bin" \
     NO_COLOR=1 CLAUDINE_RENDEZVOUS_REPORT=false PLAYA_DRY_RUN=1 PLAYA_SPOOL_DIR="$WORK/spool" \
     "$BIN" sequence "$f" --dry-run --json "${setter[@]}" > "$OUT/$name.raw.json" 2> "$OUT/$name.stderr")
  echo "$? $f" >> "$OUT/status.txt"
  (cd "$REPO" && env -i HOME="$WORK/home" USERPROFILE="$WORK/home" PATH="$WORK/bin:/usr/bin:/bin" \
     NO_COLOR=1 CLAUDINE_RENDEZVOUS_REPORT=false PLAYA_DRY_RUN=1 PLAYA_SPOOL_DIR="$WORK/spool" \
     "$BIN" sequence "$f" --dry-run "${setter[@]}" > "$OUT/$name.preview.txt" 2> "$OUT/$name.report.txt")
  echo "$? $f" >> "$OUT/status-human.txt"
done
(cd "$REPO" && { echo "HEAD $(git rev-parse HEAD)"; echo "dirty (git status --porcelain):"; git status --porcelain; } > "$OUT/revision.txt")
# normalize machine-local roots
for j in "$OUT"/*.raw.json "$OUT"/*.stderr "$OUT"/*.txt; do
  sed -i -e "s#$REPO#<repo>#g" -e "s#$WORK/home#<home>#g" -e "s#$WORK#<work>#g" "$j"
done
rm -rf "$WORK"
