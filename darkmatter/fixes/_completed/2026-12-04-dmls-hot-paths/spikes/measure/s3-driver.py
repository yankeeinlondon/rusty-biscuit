#!/usr/bin/env python3
"""S3: resident memory vs live heap at points of a DMLS session.
s3-driver.py --dmls BIN --root DIR --doc REL [--extra N] [--index] [--trim]
At each point: VmRSS, then glibc malloc_stats() totals (via gdb attach), optionally malloc_trim(0) and VmRSS again."""
import argparse, json, os, queue, re, subprocess, sys, threading, time
from pathlib import Path
ap = argparse.ArgumentParser()
ap.add_argument("--dmls"); ap.add_argument("--root"); ap.add_argument("--doc"); ap.add_argument("--extra", type=int, default=0)
ap.add_argument("--index", action="store_true"); ap.add_argument("--trim", action="store_true"); ap.add_argument("--cache")
A = ap.parse_args(); root = Path(A.root).resolve()
env = dict(os.environ); env["DMLS_CACHE_DIR"] = A.cache
err = open(A.cache + ".stderr", "w+")
import ctypes
def allow_ptrace(): ctypes.CDLL(None).prctl(0x59616d61, ctypes.c_ulong(-1).value, 0, 0, 0)
proc = subprocess.Popen([A.dmls, "--stdio", "--log-level", "error"], cwd=root, preexec_fn=allow_ptrace, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err, env=env)
responses = {}; diag = {}; cv = threading.Condition(); wlock = threading.Lock(); nid = [1]; last = [time.monotonic()]
def send(o):
    d = json.dumps(o).encode()
    with wlock: proc.stdin.write(b"Content-Length: %d\r\n\r\n" % len(d) + d); proc.stdin.flush()
def reader():
    f = proc.stdout
    while True:
        n = None
        while True:
            line = f.readline()
            if not line: return
            line = line.strip()
            if not line: break
            if line.lower().startswith(b"content-length:"): n = int(line.split(b":")[1])
        m = json.loads(f.read(n)); last[0] = time.monotonic()
        if "method" in m and "id" in m: send({"jsonrpc": "2.0", "id": m["id"], "result": None})
        elif m.get("method") == "textDocument/publishDiagnostics":
            with cv: diag[m["params"]["uri"]] = True; cv.notify_all()
        elif "id" in m and m["id"] in responses: responses[m["id"]].put(m)
threading.Thread(target=reader, daemon=True).start()
def request(method, params, timeout=900):
    i = nid[0]; nid[0] += 1; responses[i] = queue.Queue(); send({"jsonrpc": "2.0", "id": i, "method": method, "params": params}); return responses[i].get(timeout=timeout)
def notify(method, params): send({"jsonrpc": "2.0", "method": method, "params": params})
def quiet(sec=1.5):
    while time.monotonic() - last[0] < sec: time.sleep(0.1)
def rss():
    for l in open(f"/proc/{proc.pid}/status"):
        if l.startswith("VmRSS"): return int(l.split()[1]) // 1024
def gdb(cmd):
    subprocess.run(["gdb", "-q", "-batch", "-p", str(proc.pid), "-ex", cmd], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
def malloc_totals():
    err.seek(0, 2); at = err.tell(); gdb("call (void)malloc_stats()"); time.sleep(0.2); err.seek(at); text = err.read()
    tail = text[text.rfind("Total (incl. mmap)"):]
    nums = [int(x) for x in re.findall(r"=\s*(\d+)", tail)]
    arenas = len(re.findall(r"^Arena \d+:", text, re.M))
    return {"arenas": arenas, "system_mb": nums[0] // 2**20, "in_use_mb": nums[1] // 2**20} if len(nums) >= 2 else {"raw": text[-300:]}
def point(label):
    quiet(); r = {"point": label, "rss_mb": rss(), **malloc_totals()}
    if A.trim: gdb("call (int)malloc_trim(0)"); r["rss_after_trim_mb"] = rss()
    print(json.dumps(r), flush=True)
def uri(rel): return (root / rel).as_uri()
def open_doc(rel):
    notify("textDocument/didOpen", {"textDocument": {"uri": uri(rel), "languageId": "markdown", "version": 1, "text": (root / rel).read_text()}})
    with cv:
        while uri(rel) not in diag: cv.wait(60)
request("initialize", {"processId": os.getpid(), "rootUri": root.as_uri(), "capabilities": {"window": {"workDoneProgress": True}}, "workspaceFolders": [{"uri": root.as_uri(), "name": root.name}]})
notify("initialized", {}); open_doc(A.doc); point("first document open")
if A.extra:
    files = [l for l in subprocess.run(["git", "ls-files", "*.md"], cwd=root, capture_output=True, text=True).stdout.split("\n") if l and l != A.doc]
    step = max(1, len(files) // A.extra)
    for rel in files[::step][:A.extra]: open_doc(rel)
    point(f"{A.extra + 1} documents open")
if A.index:
    request("workspace/symbol", {"query": "index"}); point("after index build")
    request("workspace/symbol", {"query": "index"}); point("after a second workspace/symbol")
request("shutdown", None, timeout=30); notify("exit", None)
