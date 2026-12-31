"""Compare the planner's Tree Hugger API with per-test LLVM coverage."""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import sys
from collections import Counter

os.environ["RUSTUP_TOOLCHAIN"] = subprocess.check_output(["rustup", "show", "active-toolchain"], text=True).split()[0]
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCES = [
    "claudine/lib/src/render/prompt/tokens.rs",
    "claudine/lib/src/signals/version.rs",
    "darkmatter/lib/src/style/warning.rs",
    "evidence-client/lib/src/git_inputs/just/shell.rs",
]


def run(*args, **env):
    return subprocess.check_output(args, text=True, cwd=scratch, env={**os.environ, **env})


totals = {depth: Counter() for depth in ("1", "3", "8")}


def sample(path):
    text = run("git", "-C", ROOT, "show", f"5dccc3d796:{path}")
    (scratch / "sample.rs").write_text(text)
    (scratch / "lib.rs").write_text("mod sample;\n")
    run("rustc", "--test", "--edition=2024", "-C", "instrument-coverage", "lib.rs", "-o", suite)
    tests = run(suite, "--list", LLVM_PROFILE_FILE="list.profraw")
    observed = {}
    for test in re.findall(r"^(.+): test$", tests, re.M):
        output = run(suite, "--exact", test, LLVM_PROFILE_FILE="one.profraw")
        assert "1 passed" in output
        run(tools / "llvm-profdata", "merge", "-sparse", "one.profraw", "-o", "one.profdata")
        data = json.loads(run(tools / "llvm-cov", "export", suite, "-instr-profile=one.profdata"))
        observed[test] = {
            record["regions"][0][0]
            for record in data["data"][0]["functions"]
            if record["count"] and record["filenames"][0].endswith("sample.rs")
        }
    assert observed
    for match in re.finditer(r"^ *(?:pub(?:\(\w+\))? )?fn (\w+)\([^{}]+?\{", text.split("#[cfg(test)]")[0], re.M):
        line = 1 + text.count("\n", 0, match.start())
        hits = {name for name, lines in observed.items() if line in lines}
        (scratch / "base.rs").write_text(text[:match.end()] + " let _probe = 1;" + text[match.end():])
        records = run(probe).splitlines()
        assert len(records) == 3, records
        for record in records:
            depth, source, symbol, flags, names = record.split("\t")
            assert int(source) == line and match[1] in symbol
            selected = set(names.split(",")) if names else set()
            assert selected <= observed.keys()
            fallback = observed.keys() if flags != "[]" or not selected else selected
            totals[depth].update(symbols=1, pairs=len(observed), observed=len(hits),
                                 predicted=len(selected), hits=len(hits & selected),
                                 retained=len(fallback), missed_after_fallback=len(hits - fallback))
            print(path, line, match[1], depth, len(observed), len(hits), len(selected), len(hits & selected),
                  flags, ",".join(sorted(hits - selected)), ",".join(sorted(selected - hits)), sep="\t")


with tempfile.TemporaryDirectory() as folder:
    scratch = Path(folder)
    probe = scratch / "probe"
    suite = scratch / "suite"
    deps = ROOT / "target/debug/deps"
    library = (Path(os.environ["TREE_HUGGER_RLIB"]).resolve() if "TREE_HUGGER_RLIB" in os.environ
               else max(deps.glob("libtree_hugger-*.rlib"), key=lambda p: p.stat().st_mtime))
    print(library, file=sys.stderr)
    host = re.search(r"host: (.*)", run("rustc", "-vV"))[1]
    tools = Path(run("rustc", "--print", "sysroot").strip()) / "lib/rustlib" / host / "bin"
    run("rustc", "--edition=2024", "-L", f"dependency={library.parent}", "--extern",
        f"tree_hugger={library}", HERE / "coverage_probe.rs", "-o", probe)
    print("file\tline\tfunction\tdepth\ttests\tobserved\tselected\thits\tflags\tmissed\textra")
    for path in SOURCES:
        sample(path)
    for depth, summary in totals.items():
        print(depth, dict(summary), file=sys.stderr)
