#!/usr/bin/env bash
# run.sh <label> <bin> <scenario: tiny|plan|big> [runs]   (SPIKE_OFF inherited)
S=$SCRATCH; R=/home/build/wt/rusty-biscuit/feat-fix-sequence; M=$R/darkmatter/reviews/2026-12-04-dmls-perf/measure
l=$1; b=$2; sc=$3; n=${4:-1}
case $sc in tiny) root=$S/tiny; doc=a.md;; plan) root=$R; doc=prompts/_implement/implement-plan.md;; big) root=$R; doc=darkmatter/docs/lsp/indexing.md;; esac
for i in $(seq $n); do
  o=$S/out/$l-$sc-$i; rm -rf $S/cache/$l-$sc-$i
  python3 $M/latency-driver.py --dmls $S/bin/$b --root $root --out $o --doc $doc --no-index --cache $S/cache/$l-$sc-$i --edits 30 >/dev/null 2>&1
  python3 - "$o/result.json" "$l $sc" <<'PY'
import json,sys; r=json.load(open(sys.argv[1]))
g=lambda k:(r[k]["med"] if isinstance(r.get(k),dict) and "med" in r[k] else r.get(k))
print(f"{sys.argv[2]:18s} open={g('first_open_to_diagnostics_ms'):7.1f} cpu0={r['cpu_after_startup_s']:.2f} rss={r['rss_after_startup']['VmRSS']:4d} key={g('body_edit_1_open'):6.1f} fmkey={g('frontmatter_comment_edit_1_open') or 0:6.1f} hover={g('hover_frontmatter'):5.1f} compl={g('completion_frontmatter'):5.1f} sem={g('semantic_tokens_full'):5.1f} act={g('code_action'):5.1f} burst={r['burst_20']['to_last_diag_ms']:7.1f}")
PY
done
