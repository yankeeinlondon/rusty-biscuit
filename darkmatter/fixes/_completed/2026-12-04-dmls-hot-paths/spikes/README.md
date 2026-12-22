# Spikes for 2026-12-04-dmls-hot-paths

Four spikes from the DMLS performance review `2026-12-04-dmls-perf`, run on
2026-12-04.

| File | Question |
| --- | --- |
| [S1-catalog-off-the-open-path.md](./S1-catalog-off-the-open-path.md) | Can opening a document stop preparing the whole user-event catalog? |
| [S2-one-pass-html-extraction.md](./S2-one-pass-html-extraction.md) | Can HTML reference extraction parse a document once, and with which parser? |
| [S3-heap-attribution.md](./S3-heap-attribution.md) | What holds the memory the review could not attribute? |
| [S4-borrow-in-def-at-path.md](./S4-borrow-in-def-at-path.md) | Does walking the schema by reference remove the per-entry clone cost? |

## How the spikes were run

- **Source.** A private copy of commit `a27d291b2` (the committed tree, without
  the uncommitted changes that were in the worktree that day), built in release
  mode. The worktree itself stopped compiling part-way through because another
  session was editing the library, so nothing was built there after the first
  baseline.
- **One binary, switchable fixes.** [prototype.patch](./prototype.patch) is the
  whole prototype. Each fix sits behind a runtime switch (`SPIKE_OFF=s1,s2,…`),
  so one `dmls` binary measured every fix alone and all together. With every
  switch off the binary measured the same as an unpatched build. The patch is
  evidence, not the implementation: the switches, the `spike_*` names, and the
  leaked statics must not be carried over.
- **Host.** AMD EPYC 9175F (16 cores, 64 GiB), Linux 7.0. Other sessions were
  building throughout (load average 4–13), so wall times carry a few percent of
  noise. Nothing was measured on macOS or Windows.
- **Scripts.** `measure/run.sh` drives the review's `latency-driver.py`;
  `measure/s3-driver.py` reads resident memory and the allocator's own totals at
  points of a session; `measure/spike_catalog.rs` and `measure/spike_refs.rs`
  are the two example programs the patch expects under `darkmatter/lib/examples/`.
- **Existing tests.** With the prototypes on, 714 selected `darkmatter` library
  unit tests (filter `reference | html | user_events | link`) and 325 selected
  DMLS unit tests (filter `schema | error_codes | frontmatter`) passed, the same
  as with them off. No L1 integration suite was run.

The three documents used throughout:

| Name | File | Size |
| --- | --- | --- |
| tiny | a 14-line document in a two-file Git repository | 14 lines |
| lifecycle | `prompts/_implement/implement-plan.md` | 22 KB, 150 frontmatter lines |
| large | `darkmatter/docs/lsp/indexing.md` | 89 KB, no schema |
