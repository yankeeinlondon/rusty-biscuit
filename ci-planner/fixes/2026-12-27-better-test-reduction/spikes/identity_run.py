"""Local benchmark using the workspace's prebuilt release libraries."""

import os
from pathlib import Path
import tempfile
import subprocess
from time import perf_counter

head = "1c537b5e7f1a734e3512ce8abbf735319b2ed371"
root = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())
deps = root / "target/release/deps"
with tempfile.TemporaryDirectory() as temp:
    binpath = Path(temp) / ("benchmark.exe" if os.name == "nt" else "benchmark")
    args = [
        "rustc",
        "--edition=2024",
        "-O",
        str(Path(__file__).with_name("identity_probe.rs")),
        "-o",
        str(binpath),
        "-L",
        f"dependency={deps}",
    ]
    for name in ("tree_sitter", "tree_sitter_rust", "biscuit_hash", "evidence_client"):
        lib = max(deps.glob("lib" + name + "-*.rlib"), key=lambda f: f.stat().st_mtime)
        print(name, lib)
        args.extend(["--extern", name + "=" + str(lib)])
    subprocess.run(args, check=True)
    commits = subprocess.check_output(
        ["git", "rev-list", "--first-parent", "-n", "5", head], text=True, cwd=root
    ).splitlines()

    def run(mode, n=5, group="multi", start_at=0):
        cache = Path(temp) / (group if mode == "disk" else mode)
        start = perf_counter()
        output = subprocess.check_output(
            [str(binpath), mode, str(cache), *commits[start_at : start_at + n]], cwd=root
        )
        print(
            mode,
            n,
            "wall",
            round(perf_counter() - start, 4),
            "cache bytes",
            cache.stat().st_size if cache.exists() else 0,
            flush=True,
        )
        return output

    def compare(a, b):
        if a != b:
            raise ValueError((a, b))

    compare(run("current", 1), run("mirror", 1))
    compare(run("current"), run("mirror"))
    single = run("disk", 1, "single")
    print(single)
    compare(single, run("disk", 1, "single"))
    run("disk", 1, "incremental", 4)
    compare(single, run("disk", 1, "incremental"))
    sequence = run("disk")
    compare(sequence, run("disk"))
    compare(sequence, run("memory"))
    compare(sequence, run("none"))
    observed = [row.split()[1] for row in sequence.splitlines()[:4]]
    if observed[0] != observed[2] or observed[0] != observed[3] or observed[0] == observed[1]:
        raise ValueError("The controlled reader failed to isolate the second snapshot")
    print("All paired identities matched")
