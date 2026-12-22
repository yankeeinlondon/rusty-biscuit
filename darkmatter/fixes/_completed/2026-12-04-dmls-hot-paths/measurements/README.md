# Release measurements, 2026-12-10

One short sample of the finished implementation, compared with the local
targets in the specification. Timings are evidence, not a gate: the
work-counter tests are what keeps these costs from coming back.

**Every target is met.**

| Measure | Target | Measured | Before the fix |
| --- | --- | --- | --- |
| First diagnostics, tiny workspace [1] | 120 ms | **65.8 ms** | 700 ms |
| Resident memory after the first document, tiny workspace [1] | 90 MB | **71 MB** | 232 MB |
| Keystroke, tiny workspace | 3.5 ms | **1.6 ms** | 4.7 ms |
| Cold index, this repository | 8 CPU-seconds | **4.60 CPU-seconds** (4.28 user, 0.32 system) | 153 CPU-seconds |
| Keystroke, large document | 30 ms | **18.7 ms** | 140 ms |
| Completion, lifecycle document | 6 ms | **3.3 ms** | 27 ms |
| Semantic tokens, lifecycle document | 6 ms | **2.6 ms** | 14 ms |

"Measured" is the median of two sessions (for a keystroke or request, of each
session's own median). "Before" is the specification's figure, not a new run.

[1] Two things differ from what the target assumed:

- The target was set with prepared schemas shared *between* event templates.
  Only 6 of the 158 templates repeat another's fields, so that sharing was not
  built. The targets are met without it.
- The "before" figure prepared the whole event catalog when a document opened.
  Another fix had already removed that when this one started, so part of the
  gain is not this fix's.

## The sessions

| Session | First diagnostics | Memory | Keystroke | Completion | Semantic tokens |
| --- | --- | --- | --- | --- | --- |
| tiny 1 | 65.3 ms | 71 MB | 1.6 ms | 1.1 ms | 0.6 ms |
| tiny 2 | 66.2 ms | 71 MB | 1.5 ms | 1.0 ms | 0.5 ms |
| lifecycle 1 | 178.0 ms | 111 MB | 16.6 ms | 3.2 ms | 2.5 ms |
| lifecycle 2 | 139.5 ms | 112 MB | 17.3 ms | 3.3 ms | 2.6 ms |
| large 1 | 172.8 ms | 112 MB | 18.8 ms | 2.0 ms | 2.5 ms |
| large 2 | 166.3 ms | 113 MB | 18.6 ms | 2.0 ms | 2.5 ms |

The cold index read and parsed 7,266 Markdown files in 0.80 s of elapsed time,
636 ms of it filling the store, with a peak memory of 94 MiB.

## What was measured

- **Host:** AMD EPYC 9175F, 16 logical cores, 128 GB; Debian 13, Linux 7.0.14,
  running natively, not under WSL (from `sniff`). No build or test of this session
  was running. The load average was still 7 to 11 (`raw/load.txt`), so other
  work on the machine may have slowed these figures.
- **Binary:** `cargo build --release --locked -p darkmatter-lsp --bin dmls`
  with rustc 1.98.1, SHA-256 `57e3804977c1…`. The tree is commit `f12f9669c`
  plus uncommitted changes to tests, docs, and skills; the shipped source is
  the commit's.
- **Isolation:** every session used its own empty cache directory, deleted
  afterwards. The index was not built in the sessions (`--no-index`).

| Document | File | Size |
| --- | --- | --- |
| tiny | [`tiny/a.md`](./tiny/a.md), in a two-file Git repository | 126 bytes, 14 lines |
| lifecycle | `prompts/_implement/implement-plan.md` | 23,305 bytes, 398 lines |
| large | `darkmatter/docs/lsp/indexing.md` | 90,672 bytes, 1,621 lines |

The tiny document is a **substitute**: the one the earlier review measured was
never committed. The large document has grown since the 89 KB in the
specification, by this fix's own documentation among other edits.

## Files

| File | What it holds |
| --- | --- |
| [`run.sh`](./run.sh) | the exact commands, for taking the sample again |
| `raw/<session>.json` | the driver's own figures (its `doc_bytes` counts characters) |
| `raw/<session>.stages.json` | the server's time per stage, from [`stage-times.py`](./stage-times.py); whole milliseconds, so 0 means under one |
| `raw/cold-index.json`, `raw/cold-index.cpu.txt` | the cold index's counts and times, and its CPU time |
| [`cold-index.rs`](./cold-index.rs) | the program that ran the cold index; not a permanent build target |

The server's logs are not kept, because they hold the text of every document.
