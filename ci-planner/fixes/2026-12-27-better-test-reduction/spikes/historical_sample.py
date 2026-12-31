import io
import pathlib
import re
import statistics
import subprocess
import sys
from collections import defaultdict

ROOT = pathlib.Path(__file__).resolve().parents[4]
TIP = "829512cb910b2fb92ced401896e68122aa0c459f"


def git(*args, data=None):
    return subprocess.check_output(["git", *args], cwd=ROOT, input=data)


def snapshot(rev, directory):
    entries = []
    for row in git("ls-tree", "-r", "-z", rev, "--", directory).split(b"\0"):
        if row.startswith(b"100"):
            meta, path = row.split(b"\t", 1)
            entries.append((meta.split()[2], path))
    data = io.BytesIO(
        git("cat-file", "--batch", data=b"".join(oid + b"\n" for oid, _ in entries))
    )
    result = io.BytesIO()
    for oid, path in entries:
        name, kind, n = data.readline().split()
        assert name == oid and kind == b"blob" and b"\n" not in path
        result.write(n + b" " + path + b"\n" + data.read(int(n)))
        assert data.read(1) == b"\n"
    return result.getvalue() + b"\n"


groups = defaultdict(list)
all_owners = {}
merges = git(
    "log", TIP, "--first-parent", "--merges", "-120", "--format=%H %P %s"
).decode()
for row in merges.splitlines():
    head, base, _, subject = row.split(" ", 3)
    pr = int(re.match(r"Merge pull request #(\d+)", subject)[1])
    paths = (
        git("diff", "--no-renames", "--name-only", "-z", base, head)
        .decode()
        .split("\0")[:-1]
    )
    rust = [p for p in paths if p.endswith(".rs")]
    size = len(rust)
    key = "0" if not size else "1-3" if size <= 3 else "4-15" if size <= 15 else "16+"
    manifests = git("ls-tree", "-r", "--name-only", head).decode().splitlines()
    dirs = {p[:-11] for p in manifests if p.endswith("/Cargo.toml")}
    owned = defaultdict(list)
    for path in rust:
        directory = max(
            (d for d in dirs if path.startswith(d + "/")), key=len, default=""
        )
        if directory:
            owned[directory].append(path)
    all_owners[pr] = owned
    groups[key].append((pr, base, head, rust))

print(
    "group,merges,rs_paths,median_rs,only_tests_paths,one_area,one_package,median_packages,unassigned_paths,observations,small,small_test_paths,small_src,merges_with_small",
    flush=True,
)
for key, group in groups.items():
    counts = [len(r) for *_, r in group]
    observations = [paths for pr, *_ in group for paths in all_owners[pr].values()]
    small = [paths for paths in observations if len(paths) <= 3]
    print(
        key,
        len(group),
        sum(counts),
        statistics.median(counts),
        sum(bool(r) and all("/tests/" in p for p in r) for *_, r in group),
        sum(len({p.split("/")[0] for p in r}) == 1 for *_, r in group),
        sum(len(all_owners[pr]) == 1 for pr, *_ in group),
        statistics.median(len(all_owners[pr]) for pr, *_ in group),
        sum(len(r) - sum(map(len, all_owners[pr].values())) for pr, _, _, r in group),
        len(observations),
        len(small),
        sum(all("/tests/" in p for p in paths) for paths in small),
        sum(any("/src/" in p for p in paths) for paths in small),
        sum(
            any(len(paths) <= 3 for paths in all_owners[pr].values())
            for pr, *_ in group
        ),
        sep=",",
        flush=True,
    )

print(
    "group,pr,package,rs,changes,symbols,empty,uncertain,limits,inventory,reached,reasons",
    flush=True,
)
for key, group in sorted(groups.items()):
    if key == "0" or (len(sys.argv) > 2 and key not in sys.argv[2:]):
        continue
    samples = min(8, len(group))
    for i in range(samples):
        pr, base, head, _ = group[(2 * i + 1) * len(group) // (2 * samples)]
        owned = all_owners[pr]
        if not owned:
            print(key, pr, "no-package", sep=",", flush=True)
            continue
        directory = min(owned, key=lambda d: (-len(owned[d]), d))
        if len(sys.argv) == 1:
            print(key, pr, directory, len(owned[directory]), sep=",")
            continue
        data = snapshot(base, directory) + snapshot(head, directory)
        try:
            result = subprocess.check_output(
                [sys.argv[1], directory, *owned[directory]], input=data, timeout=30
            )
            print(
                key,
                pr,
                directory,
                len(owned[directory]),
                result.decode().strip(),
                sep=",",
                flush=True,
            )
        except (subprocess.TimeoutExpired, subprocess.CalledProcessError) as e:
            print(key, pr, directory, type(e).__name__, sep=",", flush=True)
