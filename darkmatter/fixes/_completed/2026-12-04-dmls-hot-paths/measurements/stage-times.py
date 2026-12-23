#!/usr/bin/env python3
"""stage-times.py <server.log>: DMLS's own stage times for one session, as JSON.

For each message kind, and for schema validation: how often it ran, and the
median and largest milliseconds of each stage. The log itself is not kept: it
holds the text of every message.
"""
import collections, json, re, statistics, sys

stages = collections.defaultdict(lambda: collections.defaultdict(list))
for line in open(sys.argv[1], errors="replace"):
    kind = re.match(r"\S+ DEBUG dmls::(request|validation)_timing: ", line)
    if not kind:
        continue
    method = re.search(r'method="([^"]+)"', line)
    name = method[1] if method else "schema validation"
    for stage, ms in re.findall(r"\b(\w+_ms)=(?:Some\()?([0-9.]+)", line):
        stages[name][stage].append(float(ms))
print(json.dumps({
    name: {
        stage: {"n": len(ms), "med": statistics.median(ms), "max": max(ms)}
        for stage, ms in sorted(found.items())
    }
    for name, found in sorted(stages.items())
}, indent=1))
