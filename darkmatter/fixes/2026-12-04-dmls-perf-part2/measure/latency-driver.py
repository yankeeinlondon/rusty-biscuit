#!/usr/bin/env python3
"""Framed-stdio LSP driver for DMLS latency sampling. Logs times only, never text.

drive.py --dmls BIN --root DIR --out DIR --doc REL [--extra REL ...] [--scenario NAME]
"""
import argparse, json, os, queue, re, statistics, subprocess, sys, threading, time
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--dmls"); ap.add_argument("--root"); ap.add_argument("--out")
ap.add_argument("--doc"); ap.add_argument("--extra", nargs="*", default=[])
ap.add_argument("--edits", type=int, default=40)
ap.add_argument("--no-index", action="store_true"); ap.add_argument("--watch", action="store_true")
ap.add_argument("--cache", default=None)
A = ap.parse_args()
root = Path(A.root).resolve(); out = Path(A.out); out.mkdir(parents=True, exist_ok=True)
log = out / "server.log"
if log.exists(): log.unlink()
env = dict(os.environ)
if A.cache: env["DMLS_CACHE_DIR"] = A.cache
T0 = time.monotonic()
proc = subprocess.Popen([A.dmls, "--stdio", "--log-level", "debug", "--log-file", str(log)], cwd=root,
                        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env)
responses = {}; diag = {}; diag_cv = threading.Condition(); progress_end = {}; last_msg = [time.monotonic()]
wlock = threading.Lock(); next_id = [1]

def send(obj):
    data = json.dumps(obj).encode()
    with wlock:
        proc.stdin.write(b"Content-Length: %d\r\n\r\n" % len(data) + data); proc.stdin.flush()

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
        msg = json.loads(f.read(n)); now = time.monotonic(); last_msg[0] = now
        if "method" in msg and "id" in msg:  # server request
            send({"jsonrpc": "2.0", "id": msg["id"], "result": None})
        elif "method" in msg:
            if msg["method"] == "textDocument/publishDiagnostics":
                p = msg["params"]
                with diag_cv:
                    diag.setdefault(p["uri"], []).append((now, p.get("version"), len(p["diagnostics"]))); diag_cv.notify_all()
            elif msg["method"] == "$/progress":
                v = msg["params"]["value"]
                if v.get("kind") == "end": progress_end[msg["params"]["token"]] = now
        elif "id" in msg:
            q = responses.get(msg["id"])
            if q: q.put((now, msg))
threading.Thread(target=reader, daemon=True).start()

def request(method, params, timeout=120):
    i = next_id[0]; next_id[0] += 1; q = queue.Queue(); responses[i] = q
    t = time.monotonic(); send({"jsonrpc": "2.0", "id": i, "method": method, "params": params})
    now, msg = q.get(timeout=timeout)
    return (now - t) * 1000, msg

def notify(method, params): send({"jsonrpc": "2.0", "method": method, "params": params})
def uri(rel): return (root / rel).as_uri()
def wait_diag(u, version, since, timeout=60):
    end = time.monotonic() + timeout
    with diag_cv:
        while True:
            for (t, v, n) in diag.get(u, []):
                if t >= since and (version is None or v == version): return (t - since) * 1000
            rem = end - time.monotonic()
            if rem <= 0: return None
            diag_cv.wait(rem)
def quiet(sec=1.5, cap=120):
    end = time.monotonic() + cap
    while time.monotonic() < end and time.monotonic() - last_msg[0] < sec: time.sleep(0.1)
def cpu():
    with open(f"/proc/{proc.pid}/stat") as f: s = f.read().split(")")[1].split()
    return (int(s[11]) + int(s[12])) / os.sysconf("SC_CLK_TCK")
def rss():
    d = {}
    for l in open(f"/proc/{proc.pid}/status"):
        if l.startswith(("VmHWM", "VmRSS")): d[l.split(":")[0]] = int(l.split()[1]) // 1024
    return d
def stats(xs):
    xs = sorted(x for x in xs if x is not None)
    if not xs: return None
    return {"n": len(xs), "med": round(statistics.median(xs), 1), "p90": round(xs[int(0.9 * (len(xs) - 1))], 1), "max": round(xs[-1], 1)}

R = {}
caps = {"workspace": {"didChangeWatchedFiles": {"dynamicRegistration": True, "relativePatternSupport": True}, "workspaceFolders": True, "configuration": True},
        "window": {"workDoneProgress": True},
        "textDocument": {"publishDiagnostics": {"versionSupport": True, "relatedInformation": True}, "hover": {"contentFormat": ["markdown"]},
                         "completion": {"completionItem": {"snippetSupport": True}}, "semanticTokens": {"requests": {"full": True}, "tokenTypes": [], "tokenModifiers": [], "formats": ["relative"]}}}
ms, _ = request("initialize", {"processId": os.getpid(), "rootUri": root.as_uri(), "capabilities": caps,
                               "workspaceFolders": [{"uri": root.as_uri(), "name": root.name}]})
R["spawn_to_initialize_ms"] = round((time.monotonic() - T0) * 1000, 1)
notify("initialized", {})
texts = {}; versions = {}
def open_doc(rel):
    texts[rel] = (root / rel).read_text(); versions[rel] = 1
    t = time.monotonic()
    notify("textDocument/didOpen", {"textDocument": {"uri": uri(rel), "languageId": "markdown", "version": 1, "text": texts[rel]}})
    return wait_diag(uri(rel), 1, t)
R["first_open_to_diagnostics_ms"] = round(open_doc(A.doc) or -1, 1)
R["spawn_to_first_diagnostics_ms"] = round((time.monotonic() - T0) * 1000, 1)
quiet(2.0)
R["startup_listing_end_ms"] = round((progress_end.get("dmls/startup-index", T0) - T0) * 1000, 1)
R["cpu_after_startup_s"] = cpu(); R["rss_after_startup"] = rss()
R["doc_bytes"] = len(texts[A.doc]); R["doc_lines"] = texts[A.doc].count("\n")

def fm_end(text):
    if not text.startswith("---"): return 0
    i = text.find("\n---", 3)
    return i + 4 if i > 0 else 0
def body_pos(rel):
    t = texts[rel]; return max(fm_end(t), len(t) - 1)
def edit(rel, where, wait=True):
    """Insert one letter at a byte position; full-sync change."""
    t = texts[rel]; pos = where(rel) if callable(where) else where
    texts[rel] = t[:pos] + "x" + t[pos:]; versions[rel] += 1
    s = time.monotonic()
    notify("textDocument/didChange", {"textDocument": {"uri": uri(rel), "version": versions[rel]}, "contentChanges": [{"text": texts[rel]}]})
    return wait_diag(uri(rel), versions[rel], s) if wait else s

def typing(label, rel, where, n=A.edits):
    c0 = cpu(); xs = [edit(rel, where) for _ in range(n)]; c1 = cpu()
    R[label] = stats(xs); R[label]["cpu_ms_per_edit"] = round((c1 - c0) * 1000 / n, 1)

# body typing: end of document prose
typing("body_edit_1_open", A.doc, body_pos)
# frontmatter typing: inside a comment line appended to frontmatter (keeps YAML valid)
t = texts[A.doc]; fe = fm_end(t)
if fe:
    ins = t.rfind("\n---", 0, fe)
    texts[A.doc] = t[:ins] + "\n# c" + t[ins:]; versions[A.doc] += 1
    notify("textDocument/didChange", {"textDocument": {"uri": uri(A.doc), "version": versions[A.doc]}, "contentChanges": [{"text": texts[A.doc]}]})
    wait_diag(uri(A.doc), versions[A.doc], time.monotonic() - 0.001)
    cpos = ins + 4
    typing("frontmatter_comment_edit_1_open", A.doc, cpos)

pos0 = {"line": min(3, R["doc_lines"]), "character": 2}
def reqs(label, method, params, n=15):
    c0 = cpu(); xs = [request(method, params)[0] for _ in range(n)]; c1 = cpu()
    R[label] = stats(xs); R[label]["cpu_ms_per_req"] = round((c1 - c0) * 1000 / n, 1)
td = {"textDocument": {"uri": uri(A.doc)}}
reqs("hover_frontmatter", "textDocument/hover", {**td, "position": pos0})
reqs("hover_body", "textDocument/hover", {**td, "position": {"line": R["doc_lines"] - 2, "character": 3}})
reqs("completion_frontmatter", "textDocument/completion", {**td, "position": pos0})
reqs("semantic_tokens_full", "textDocument/semanticTokens/full", td)
reqs("document_symbol", "textDocument/documentSymbol", td)
reqs("document_link", "textDocument/documentLink", td)
reqs("folding_range", "textDocument/foldingRange", td)
reqs("code_action", "textDocument/codeAction", {**td, "range": {"start": pos0, "end": pos0}, "context": {"diagnostics": []}})

def cycle(label, n=30):
    """One keystroke followed by the requests an editor sends after it."""
    c0 = cpu(); xs = []
    for _ in range(n):
        s = time.monotonic(); edit(A.doc, body_pos)
        for m, p in [("textDocument/semanticTokens/full", td), ("textDocument/documentSymbol", td), ("textDocument/foldingRange", td),
                     ("textDocument/documentLink", td), ("textDocument/codeAction", {**td, "range": {"start": pos0, "end": pos0}, "context": {"diagnostics": []}})]:
            request(m, p)
        xs.append((time.monotonic() - s) * 1000)
    R[label] = stats(xs); R[label]["cpu_ms_per_cycle"] = round((cpu() - c0) * 1000 / n, 1)
cycle("edit_plus_5_requests_1_open")

# burst: 20 changes back-to-back, then time to the last version's diagnostics, and count publishes
u = uri(A.doc); before = len(diag.get(u, [])); c0 = cpu(); s = time.monotonic()
for _ in range(20): edit(A.doc, body_pos, wait=False)
lat = wait_diag(u, versions[A.doc], s); c1 = cpu(); quiet(1.0)
R["burst_20"] = {"to_last_diag_ms": round(lat or -1, 1), "publishes": len(diag.get(u, [])) - before, "cpu_ms": round((c1 - c0) * 1000, 1)}

# scaling with open documents
opened = 1
for k, rel in enumerate(A.extra, start=2):
    r = open_doc(rel); opened += 1
    R.setdefault("extra_open_to_diag_ms", []).append(round(r or -1, 1))
    if opened in (3, 5, 10, 20):
        quiet(1.0)
        before = sum(len(v) for v in diag.values())
        typing(f"body_edit_{opened}_open", A.doc, body_pos, n=20)
        R[f"body_edit_{opened}_open"]["publishes_per_edit"] = round((sum(len(v) for v in diag.values()) - before) / 20, 1)
        if opened == 20: cycle("edit_plus_5_requests_20_open", n=20)
        reqs(f"hover_body_{opened}_open", "textDocument/hover", {**td, "position": {"line": R["doc_lines"] - 2, "character": 3}}, n=10)

if A.watch:
    import subprocess as sp
    files=[l for l in sp.run(["git","ls-files","*.md"],cwd=root,capture_output=True,text=True).stdout.split("\n") if l][:2000]
    # single saved-file event, 10 times, each followed by one edit (context re-derivation shows in the edit)
    xs=[]; c0=cpu()
    for _ in range(10):
        notify("workspace/didChangeWatchedFiles", {"changes":[{"uri":uri(A.doc),"type":2}]})
        xs.append(edit(A.doc, body_pos))
    quiet(1.0); c0=cpu(); n0=sum(len(v) for v in diag.values())
    for _ in range(20):
        notify("workspace/didChangeWatchedFiles", {"changes":[{"uri":uri(A.extra[0] if A.extra else A.doc),"type":2}]})
    edit(A.doc, body_pos); quiet(1.0)
    R["saves_20"]={"cpu_ms_per_save":round((cpu()-c0)*1000/20,1),"publishes":sum(len(v) for v in diag.values())-n0}
    R["edit_after_watch_event"]=stats(xs); R["edit_after_watch_event"]["cpu_ms_per_cycle"]=round((cpu()-c0)*100,1)
    quiet(1.0)
    for n in (200, 2000):
        c0=cpu(); s0=time.monotonic()
        notify("workspace/didChangeWatchedFiles", {"changes":[{"uri":uri(f),"type":2} for f in files[:n]]})
        lat=edit(A.doc, body_pos); quiet(1.5)
        R[f"watch_burst_{n}"]={"edit_latency_ms":round(lat or -1,1),"cpu_ms":round((cpu()-c0)*1000)}
    # git-ish event: HEAD touched
    c0=cpu(); notify("workspace/didChangeWatchedFiles", {"changes":[{"uri":uri(".git/HEAD"),"type":2}]}); lat=edit(A.doc, body_pos); quiet(2.0)
    R["git_head_event"]={"edit_latency_ms":round(lat or -1,1),"cpu_ms":round((cpu()-c0)*1000)}
R["cpu_before_index_s"] = cpu(); R["rss_before_index"] = rss()

if not A.no_index:
    for label in ("workspace_symbol_cold", "workspace_symbol_warm"):
        c0 = cpu(); ms, _ = request("workspace/symbol", {"query": "index"}, timeout=600); R[label] = {"ms": round(ms, 1), "cpu_ms": round((cpu() - c0) * 1000)}
    for label in ("references_1", "references_2"):
        c0 = cpu(); ms, m = request("textDocument/references", {**td, "position": {"line": 0, "character": 0}, "context": {"includeDeclaration": True}}, timeout=600)
        R[label] = {"ms": round(ms, 1), "cpu_ms": round((cpu() - c0) * 1000), "n": len(m.get("result") or [])}
    typing("body_edit_after_index", A.doc, body_pos, n=20)
R["cpu_total_s"] = cpu(); R["rss_end"] = rss(); R["wall_s"] = round(time.monotonic() - T0, 1)
request("shutdown", None, timeout=30); notify("exit", None)
try: proc.wait(10)
except Exception: proc.kill()
json.dump(R, open(out / "result.json", "w"), indent=1)
print(json.dumps(R, indent=1))
