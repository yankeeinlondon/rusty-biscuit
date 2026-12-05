---
created: 2026-12-04
scope: "claudine library and CLI: runtime performance and test performance"
commit: a27d291b2
working-tree: "feat/fix-sequence, with uncommitted changes"
host: "Linux, 16 cores, 64 GB"
---

# Claudine performance review

**Date:** 2026-12-04

**Scope:** the `claudine` library (`claudine/lib`) and CLI (`claudine/cli`):
how long commands take and how much memory they use, and how long the test
suite takes. Rendezvous, `claudine-gen`, and `claudine-contract` were not
reviewed.

## Summary

Three costs account for most of what is slow, and the first one is behind both
the slow commands and the slow tests.

1. **Every `compose`, `inline-compose`, and `sequence` process spends about
   0.3 s preparing Claudine's registered schema profile before it does
   anything else.** A `compose --dry-run` of a three-line document takes
   330 ms and 215 MB; composing the document itself takes under 1 ms. The
   profile is rebuilt from YAML text in every process, even though a
   precompiled artifact exists for part of it. ([R1](#r1-schema-profile-preparation-dominates-every-composition-command))
2. **The same preparation is most of the test suite.** The 6,213 CLI L1 tests
   spawn the debug binary, where the preparation costs about 0.4 s per spawn.
   They are 72% of the suite's 16,800 test-seconds. In-process library tests
   pay it once per test too, because nextest runs each test in its own
   process. ([T1](#t1-the-cli-tests-pay-the-schema-profile-once-per-spawn))
3. **The hook handler walks the repository on every tool call.**
   `claudine handle` runs twice per tool call. It costs 33 ms in a small
   repository and 200–275 ms of CPU in this one, almost all of it repository
   and Git detection whose result most events never read. ([R2](#r2-the-hook-handler-detects-the-whole-repository-on-every-event))

Smaller findings: a fixed 75 ms wait on every provider launch (R4), a
`sequence` fixed cost about twice `compose`'s (R3), `claudine errors` at
680 ms (R5), repeated work in real sequence runs (R6), per-event costs in the
streaming path (R7), and gaps in the performance tooling itself (R9).

Process start is not a problem: `claudine --version` takes 6 ms despite the
239 MB binary.

The [spikes](#recommended-spikes) section lists eight investigations, in
priority order. The first three are where the time is.

## How this was measured

- **Binaries.** A release build of the working tree made for this review
  (`cargo build --release -p claudine-cli`, 2026-12-04 18:37 UTC), and the
  debug binary the L1 tests spawn (`target/debug/claudine`, built 17:14 UTC).
- **Isolation.** Every command ran with a private `HOME` (config:
  `logging: true`, `protect.enabled: true`), `PLAYA_DRY_RUN=1`, and
  `CLAUDINE_RENDEZVOUS_REPORT=false`. Real runs used the test fixture
  `claudine-fake-goose` as the provider, which exits immediately.
- **Timing.** Wall time and CPU time (`wait4` resource usage) over 8–15 runs;
  the tables give the minimum. Peak memory is the maximum resident set size.
- **Host load.** Other sessions were building and testing on the host; load
  average was 20–35 for most of the session and about 3 at the end. The
  runtime tables were re-taken at low load and changed by under 5%. The test
  run (20 minutes) happened entirely under high load, so its absolute
  durations are inflated; the proportions are what to read.
- **Attribution.** The host has no `perf`, `strace`, or sampling profiler
  available to an unprivileged user. Phase timings come from two sources:
  Claudine's own `--perf` report, and gdb breakpoints that record a timestamp
  at function entry in the debug binary. Breakpoint timings carry a few
  milliseconds of overhead per hit and are marked as such.
- **Static review.** Three read-only reviews traced the hook handler, the
  streaming and sequence paths, and the test suite. Findings that rest on
  reading alone say so.

One caution on stability: the release binary from 2026-11-30 took 650 ms for
the same dry run that takes 330 ms today, and `claudine errors` went the other
way (28 ms to 680 ms). These paths are changing week to week, which is itself
an argument for the regression check in [R9](#r9-the-performance-tooling-has-gaps).

## Runtime

### Baseline

Release binary. "Small repo" is a Git repository with two files; "monorepo"
is this checkout.

| Command | Wall | CPU | Peak memory |
| --- | --- | --- | --- |
| `--version` | 6 ms | 8 ms | 27 MB |
| `compose --help` | 5 ms | 5 ms | 26 MB |
| shell completion of `compose` flags | 5 ms | 5 ms | 26 MB |
| `providers`, `hooks`, `skills`, `context` | 19–24 ms | 22–28 ms | 55–58 MB |
| `handle before_tool`, small repo | 33 ms | 32 ms | 63 MB |
| `handle before_tool`, monorepo | 74 ms | 203 ms | 73 MB |
| `goose "say hi"` (wrapper), small repo | 112 ms | 40 ms | 79 MB |
| `goose "say hi"` (wrapper), monorepo | 171 ms | 244 ms | 106 MB |
| `doctor` | 263 ms | 269 ms | 164 MB |
| `compose --dry-run`, 3-line document | 325 ms | 332 ms | 215 MB |
| `compose` (real run, fake provider) | 405 ms | 338 ms | 219 MB |
| `errors` | 683 ms | 685 ms | 226 MB |
| `sequence --dry-run`, 1 / 5 / 20 steps | 744 / 780 / 874 ms | 751 / 785 / 881 ms | 309 MB |
| `sequence` (real run), 1 / 5 / 20 steps | 870 / 1,253 / 2,699 ms | 802 / 886 / 1,201 ms | 352 MB |

Completion of file references (`@…`) was not measured: the request I sent
returned no candidates, so it may not have reached the file engine. The
existing `completion_perf` harness covers that path.

### R1. Schema profile preparation dominates every composition command

**What happens.** The first schema lookup in a process calls
`compiled_profile()` (`claudine/lib/src/composition/schema/bundle.rs:134`),
which verifies the compiled-in registration inventory and builds a
`RegisteredHostProfile` from it through Darkmatter's `load_embedded`
(`darkmatter/lib/src/config/registration.rs:1090`). Nothing else in a short
command comes close to its cost.

**Evidence.** Claudine's own report for a real `compose` of a three-line
document:

```text
Performance             408.9 ms  100%
├─ pre-dispatch           7.0 ms    2%
├─ prep phase           306.4 ms   75%
│  ├─ schema validation 297.6 ms   73%  HOT
│  └─ composition         0.6 ms   <1%
├─ agent execution       75.4 ms   18%
└─ unattributed          17.4 ms    4%
```

Breakpoint timestamps in the debug binary, for `compose --dry-run` (477 ms
total), show where inside the preparation the time goes:

| Phase | Time | Share |
| --- | --- | --- |
| Start, argument parsing | 7 ms | 1% |
| Config, root document load | 46 ms | 10% |
| Verify the embedded snapshot (`VerifiedSnapshot::from_embedded`) | 60 ms | 13% |
| Prepare four YAML kinds from text (`prepare_yaml_kind`, 31–46 ms each) | 143 ms | 30% |
| Load one trigger (`load_trigger`, one of seven is slow) | 55 ms | 12% |
| Resolve declared types (`declared_types`, four slow calls) | 60 ms | 13% |
| Namespace catalog, lifecycle check, remaining members | about 85 ms | 18% |
| The check itself: compose, preview, report | 20 ms | 4% |

So about 400 of 477 ms is the profile, and the work the user asked for is
20 ms.

**Why it is avoidable.** Claudine already ships a prepared artifact
(`claudine/lib/generated/shipped.json`, 1.1 MB) so that trigger payloads are
not resolved again. `load_embedded` takes a `prepared` callback for exactly
that. But the callback only serves trigger payloads. For each member the
loader still parses the YAML envelope (`member_kind`), resolves declared types
from text, and prepares every YAML kind from text
(`registration.rs`, in `prepare_members`), and the snapshot's digests are
verified against bytes that were compiled into the same binary.

**Drift.** The comment on `compiled_profile` says the preparation is "about
0.25 s of a debug `claudine compose --dry-run`". It measured about 0.40 s
today. I left the comment alone, since my figure comes from a loaded host and
breakpoint timing; the spike should replace it with a measured one.

**Memory.** Peak memory goes from 27 MB (`--version`) to 215 MB for a dry
run. I did not attribute it, but nothing else of that size is loaded, and
`sequence` adds another 95–135 MB.

**Suggestion.** Treat the compiled-in profile as build output, not as
something each process derives. In order of expected gain: serve YAML kinds,
declared types, and the namespace catalog from the artifact the way payloads
are served; skip digest verification for an inventory compiled into the
binary (a build-time check or the existing freshness test can vouch for it);
prepare members lazily, so a document that selects one trigger does not
compile the validators of the other six.

**Confidence.** High for the size of the cost (three independent
measurements agree). High for the per-phase split in order of magnitude;
each figure is within a few milliseconds. Medium for the memory attribution.

**Spike:** [S1](#recommended-spikes).

### R2. The hook handler detects the whole repository on every event

**What happens.** `claudine handle` is registered for twelve Claude Code hook
events on this host, including `PreToolUse` and `PostToolUse`, so it runs at
least twice per tool call. Before it reads the configuration, it calls
`detect_environment_fast(cwd)` (`claudine/cli/src/commands/handle.rs:144-149`),
which asks Sniff for a Git summary and the repository structure
(`claudine/lib/src/events/environment.rs:385-402`).

**Evidence.** The same event costs 32 ms of CPU in a two-file repository and
203–275 ms of CPU in this one. Wall time rises less (33 ms to 74–85 ms)
because the work is spread over threads. The direct wrapper shows the same
jump (40 ms to 244 ms of CPU), so every `claudine claude …` launch in a large
repository pays it too.

From reading the call chain (not separately timed):

- The structure request falls back to a parallel walk of the repository root
  for nested workspace markers
  (`sniff/lib/src/filesystem/repo/nested.rs:155-160`, `265-327`).
- The Git summary computes `is_dirty` with a `gix` status that enumerates
  untracked files (`sniff/lib/src/filesystem/git/status.rs:77-104`). It stops
  at the first change, so a clean tree gets the full scan.
- The result is read only by the JSONL log record, matcher expressions, and
  templates (`claudine/lib/src/dispatch/expression.rs:443`). A
  `before_tool` event with no configured action reads none of it beyond the
  log line.

**Suggestion.** Make the environment lazy: find the repository root cheaply,
and run structure detection and the dirty check only when a matcher,
template, or action for this event reads `repo.*` or `git.is_dirty`. Decide
whether the per-event log line needs `is_dirty` at all.

**Confidence.** High that the cost scales with the repository (measured).
Medium for the split between the marker walk and the status scan (read, not
timed).

**Spike:** [S2](#recommended-spikes).

### R2b. Fixed work in the hook handler that most events do not need

Even in a small repository, `handle` costs 26 ms more than `--version`. The
static review found these on the path, each verified by reading; none was
timed separately:

- **Protect compiles its whole catalog per process.** `ProtectService::new`
  runs whenever protect is enabled, before the event is known to be relevant
  (`claudine/lib/src/dispatch/loader.rs:158-162`). Each group compiles a
  `RegexSet` and then a separate `Regex` per pattern, about 82 patterns, for
  both the shell and MCP surfaces (`claudine/lib/src/protect/matcher.rs:29-41`).
- **The config schema is prepared from YAML per process**, once per scope
  (`claudine/lib/src/config/schema.rs:66-82`); a repository
  `.claudine/config.yaml` doubles it.
- **Darkmatter's configuration is loaded and not used.** `main.rs:606` loads
  it for every command but completions; I found no read of it under
  `claudine/lib/src/dispatch`.
- **Two tokio runtimes are built.** One current-thread runtime only to ask
  whether this process is an audio worker (`main.rs:358-361`), then a
  multi-thread runtime with one worker per core (`main.rs:472-474`). `handle`
  needs one blocking task and timers.
- **The full clap model is built and cloned** for every command
  (`main.rs:224-227`).

Logging itself is cheap (one append, no fsync), the rendezvous report is not
on the tool-call path (only four event kinds report, each capped at 250 ms),
and there is no wait on exit when no delivery is pending.

**Spike:** [S2](#recommended-spikes) covers both R2 and R2b.

### R3. `sequence` has twice the fixed cost of `compose`

**Evidence.** A one-step sequence dry run takes 744 ms against 325 ms for a
`compose` dry run of the same prompt, and uses 309 MB against 215 MB. Extra
steps are cheap in a dry run: about 7 ms each.

Breakpoint timestamps in the debug binary (five-step dry run, about 1.2 s;
more breakpoints, so more overhead than in R1) show the profile preparation,
then about 190 ms inside the first call of
`shipped::formal_sequence_kind()`
(`claudine/lib/src/composition/schema/shipped.rs:566`), then roughly 240 ms
across later schema-owner discoveries. `kinds_from_sources` (the fallback
that prepares kinds from text) was never entered, so this is not a stale
artifact.

The `--perf` report for a real 20-step sequence does not help: it attributes
244 ms to "environment setup" and leaves 553 ms (21%) "unattributed".

**Confidence.** High for the totals. Low for the attribution; I did not
establish what the second and third blocks are.

**Spike:** [S3](#recommended-spikes).

### R4. Every provider launch waits at least 75 ms

**What happens.** The Unix wait loop polls the child with `try_wait` and
sleeps 75 ms between polls
(`claudine/cli/src/commands/wrap/exec/termination/unix.rs:42`, `244-252`).
The poll exists so the same thread can print feedback for each Ctrl+C press.

**Evidence.** A fake provider that exits immediately reports
`agent execution 75.3 ms` in every `--perf` report, and each of 20 sequence
steps reports 88–92 ms, of which 75.3 ms is "agent". CPU per step is 21 ms,
so about 70 ms of each step is sleep.

**Why it matters.** For a real agent session this is noise: on average
37 ms on a run of seconds or minutes. It matters in two places: tests, where
every launch of a fake provider pays the full 75 ms, and sequences of many
short `shell`-like steps.

**Suggestion.** Block on the child and wake for presses, in place of a fixed
poll: a waiter thread that sends on a channel the feedback loop also listens
to, or `pidfd`/`SIGCHLD` on Unix. The Windows loop has the same constant
(`termination/windows.rs:552`).

**Confidence.** High.

**Spike:** [S5](#recommended-spikes).

### R5. `claudine errors` takes 680 ms

A command that lists the diagnostic code contract takes 683 ms and 226 MB.
The 2026-11-30 release binary did it in 28 ms. I did not trace the cause; the
size and memory match a full profile preparation plus something else, and the
generated lifecycle artifact (`globals.lifecycle.json`) now lists every code.

This is cheap to check and should be folded into the R1 spike: any command
that only prints compiled-in data should not prepare the profile.

**Confidence.** High for the measurement, none for the cause.

### R6. Real sequence runs repeat work the dry run already memoizes

These come from reading the code; none was measured. The dry run has memos
for source reads and schema preparation, but they are in force only under a
passive scope, so a real run does not get them.

- **No schema memo in real runs.** `site_schema_with_override` goes straight
  to `prepare_site_schema` unless `preparation_memo::in_force()`
  (`darkmatter/lib/src/markdown/schemas/mod.rs:1242-1244`), and the memo is
  entered only for the passive check
  (`claudine/lib/src/composition/passive_scope.rs:51`,
  `claudine/cli/src/commands/document_check/mod.rs:136`). Every step and
  every loop pass rediscovers triggers and prepares the effective schema
  again.
- **The root document is composed about twice per step.** Phase 1c probes
  every step and drops the result
  (`claudine/cli/src/commands/wrap/sequence/phase1c.rs:380-422`), then each
  turn reloads and recomposes (`sequence/iterate.rs:382`, `495`).
- **A prompt task's document is read and parsed about four times**: graph
  load, approval, validation, run (`sequence/task_run.rs:991`, `1142`).
- **Nested sequences re-walk their subtree at every start**
  (`claudine/lib/src/composition/sequence/task/sequence.rs:107-122`).

The measured per-step CPU (21 ms for a trivial prompt) says none of this is
large today for small documents. It scales with document size, schema size,
and nesting, so the cost shows up in the research fleets, not in my fixture.

**Confidence.** Medium: call chains were read; scaling is inferred.

**Spike:** [S3](#recommended-spikes).

### R7. Per-event costs in the streaming path

From reading; none measured. These run once per provider output event, so
they matter for long sessions with many small deltas.

- **The JSONL logger opens and closes the file for every event**, and
  resolves the log path and creates the directory each time
  (`claudine/lib/src/stream/reporting.rs:433-447`).
- **Each stdout line is parsed as JSON two or three times**: once to a
  `Value` for the signal hub
  (`claudine/cli/src/commands/wrap/exec/spawn/semantic.rs:454`), again into
  the typed event (`claudine/lib/src/stream/providers/claude.rs:852`), and a
  third time for unknown types (`:912`).
- **Tool-input deltas re-parse the whole accumulated buffer** on each delta
  (`claude.rs:796-797`): quadratic in the input size, capped at 1 MiB.
- **Hook dispatch and logging run under the shared sink lock**
  (`claudine/lib/src/stream/semantic.rs:303-307`), so the stdout reader and
  the stderr bridge wait behind them.
- **One write and flush per output frame**, with no coalescing under backlog
  (`claudine/cli/src/commands/wrap/output_worker.rs:86-88`).

Not found: per-line regex compilation, or an unbounded output queue (it is
capped at 4,096 frames or 8 MiB).

**Confidence.** Medium for each mechanism; no evidence yet that any of them is
visible to a user.

**Spike:** [S6](#recommended-spikes).

### R8. Binary size and build time

- The release binary is 239 MB and not stripped: 97 MB of code, 62 MB of
  read-only data, and 391,000 load-time relocations. The debug binary the
  tests spawn is 691 MB. Start-up is still 6 ms, so this costs disk, link
  time, and install time, not latency.
- The dependency tree of `claudine-cli` has 1,014 crates. A release build
  took 6 m 24 s wall (about 2.5 minutes of that waiting for another session's
  Cargo lock) and 1,924 CPU-seconds on the loaded host.
- The slowest units were not Claudine: `schematic-definitions` (113 s,
  reached through `biscuit-speaks` and `sniff`), `darkmatter` (75 s),
  `schematic-schema` (66 s), `merman-render` (59 s, through `darkmatter` →
  `biscuit-visualized`), `claudine` (57 s), `sniff` (50 s), `merman-core`
  (47 s), `simplified-schema` (44 s). `messenger` pulls `twilight-http` and
  `zbus`; `claudine-cli` depends on `darkmatter-cli` as a library.

There is no `[profile.release]` section in the workspace `Cargo.toml`, so
release builds use Cargo's defaults.

**Confidence.** High for the measurements; build times are inflated by load.

**Spike:** [S8](#recommended-spikes).

### R9. The performance tooling has gaps

- **`--perf` prints nothing for a dry run.** The dry run is dispatched before
  tracing and timing are set up, so the path where the profile preparation
  is most of the run has no report. `--debug trace` is silent there too.
- **`--perf` for `sequence` leaves the largest block unattributed** (553 ms of
  2.6 s) and does not show schema preparation at all, though `compose`'s
  report does.
- **`--plain` does not strip color from the `--perf` report.**
- **Four of seven bench files are empty.** `claude_parse.rs`,
  `opencode_parse.rs`, `pre_flight_checks.rs`, and `prompt_preparation.rs` in
  `claudine/lib/benches/` are zero bytes and not registered in
  `claudine/lib/Cargo.toml`.
- **No bench or work-counter test covers** the Claude stream parser, the
  output worker and JSONL logger, Phase 1c probes, schema preparation per
  step in a real run, or anything in `claudine/cli`.
- **`claudine/docs/topics/performance-testing.md` has drifted.** It describes
  "a single Criterion benchmark suite"; there are three registered suites.
- **Nothing records end-to-end command latency over time.** The profile
  preparation grew from the 0.25 s its comment records to 0.40 s without any
  check noticing, and `errors` went from 28 ms to 680 ms in four days.

**Suggestion.** A small recorded baseline of the table at the top of this
section (a dozen commands, CPU time and peak memory, hermetic home), run
locally on demand and compared against the last record, would have caught
both. CPU time and memory are stable enough under load to compare; wall time
is not.

**Spike:** [S7](#recommended-spikes).

### Status of the 2026-08-01-faster-compose plan

None of the plan's checkboxes is ticked. Against the current code:

| Item | Status |
| --- | --- |
| One source-byte read per document | Built for the dry run only (`read_local_source` memo under a passive scope) |
| Reuse the collector graph from `compose_preflight` | Built in Darkmatter (`with_preflight_graph`), not called anywhere in Claudine |
| One MDAST parse per body version | Not built (`darkmatter/lib/src/markdown/reference/local.rs:20-26`) |
| Compose session in Darkmatter | Not built |
| Sniff structure tier | Partly built: a structure-only request exists; `detect_area` still runs full detection |

The measurements here change that plan's priority. Composition is under 1 ms
for a small document and schema preparation is 300 ms, so its work on
duplicate reads and parses will not be visible until R1 is fixed. Its Sniff
items are the same subject as R2.

## Tests

### Baseline

One full `just test` in `claudine/` (run `08c0308d`, 2026-12-04 18:08–18:28
UTC, host load 20–35): 16,645 tests, 0 failures, 1,200 s wall, 16,800
test-seconds, so about 14 tests ran at a time.

| Binary | Tests | Test-seconds | Median | p90 | At or over 5 s |
| --- | --- | --- | --- | --- | --- |
| `claudine-cli::l1` (spawns the binary) | 6,213 | 12,094 | 1.62 s | 3.82 s | 276 |
| `claudine` (library unit tests) | 6,385 | 2,409 | 0.05 s | 1.59 s | 6 |
| `claudine::l1` (library integration) | 1,529 | 2,040 | 0.74 s | 3.37 s | 39 |
| `claudine-cli::bin/claudine` (CLI unit tests) | 2,183 | 202 | 0.04 s | 0.12 s | 0 |
| `claudine-gen`, `claudine-contract`, `claudine-catalog-types` | 335 | 55 | | | 0 |

321 tests ran at or over the 5 s limit in this run, two of them over 10 s.
Under the repository's rule (an L1 test over 5 s is failing; between 5 and
10 s on a loaded host it must be re-measured alone) those need re-measuring
on a quiet host before they count against the suite. The JUnit file this
table came from has since been overwritten by another run.

In CI, over the last 25 successful runs: the `claudine-cli` L1 cell averaged
1,172 s on Linux (maximum 2,495 s) and 947–1,220 s on macOS; the `claudine`
L1 cell averaged 708 s on Linux (maximum 1,435 s) and 467 s on macOS. Each
figure rests on three to five runs.

### T1. The CLI tests pay the schema profile once per spawn

The debug binary takes 490 ms of CPU for a `compose --dry-run`, of which
about 400 ms is the profile preparation in R1. A test that spawns `claudine`
on a document once therefore costs at least half a second of CPU before its
own subject runs, and about a second at 14-way parallelism on a loaded host.
The suite's median of 1.62 s is one to two such spawns.

The `dry_run_*` modules alone are 2,299 tests and 6,244 of the 12,094 CLI
test-seconds (52%). The ten most expensive CLI modules:

| Module | Tests | Test-seconds | Mean |
| --- | --- | --- | --- |
| `dry_run_task_turn_writes` | 240 | 806 | 3.4 s |
| `dry_run_body_mode` | 129 | 681 | 5.3 s |
| `dry_run_initialized_files` | 148 | 534 | 3.6 s |
| `sequence_shell_templates` | 319 | 515 | 1.6 s |
| `dry_run_launch_values` | 233 | 460 | 2.0 s |
| `dry_run_body_sections` | 86 | 420 | 4.9 s |
| `dry_run_check` | 151 | 390 | 2.6 s |
| `dry_run_schema_key_occurrences` | 189 | 362 | 1.9 s |
| `current_pid` | 92 | 317 | 3.5 s |
| `dry_run_group_scope` | 50 | 311 | 6.2 s |

The workspace already optimizes the schema crates in the test profile
(`Cargo.toml`, `[profile.test.package.*]` for `jsonschema`,
`simplified-schema`, `serde_json`, and others) for this reason. That lowered
the cost per spawn; it did not remove the work.

**What follows.** Fixing R1 is the largest available improvement to the test
suite, and it needs no test to change. If the profile cost fell from 400 ms
to 50 ms in the debug binary, a single-spawn test would drop from about
490 ms to about 140 ms of CPU. I would not promise a suite-level figure
before measuring it; that is what the spike is for.

**Confidence.** High that the profile is most of a spawn, and that spawns
are most of each test ([T4](#t4-spawns-per-test-explain-the-module-means)).

**Spike:** [S1](#recommended-spikes), then [S4](#recommended-spikes).

### T2. Library tests pay it once per test process

The library's unit tests have a median of 50 ms, but 683 of them take 1–2 s
and 382 take 2–5 s. Those two bands hold 1,965 of the binary's 2,409
test-seconds:

| Module | Tests in the 1–5 s band | Test-seconds |
| --- | --- | --- |
| `composition::sequence::preflight` | 418 | 810 |
| `composition::sequence::task` | 223 | 502 |
| `composition::schema::tests` | 123 | 176 |
| `doctor::registration::tests` | 65 | 137 |
| `composition::prepare::tests` | 64 | 95 |
| `doctor::config::tests` | 63 | 92 |

Nextest runs every test in its own process, so a process-wide `OnceLock`
such as `compiled_profile()` is initialized again by every test that reaches
it. The distribution is what that looks like: in `composition::sequence::task`
there are 50 tests under 0.5 s, none between 0.5 and 1 s, and 224 at 1 s or
more.

I checked this directly. Of 120 randomly chosen `composition::` unit tests,
each run alone on a quiet host, 67 used under 0.1 s of CPU and 53 used 0.3 s
or more; the slow group's median was 0.87 s of CPU and about 250 MB. The
slowest one, traced with breakpoints, enters `compiled_profile()` 72 ms after
its first schema call and exits at 736 ms. A library test that prepares a
document costs more than a CLI spawn that does the same (0.87 s against
0.49 s), because the test binary runs `claudine` and `darkmatter` themselves
unoptimized; only their schema dependencies are optimized in the test
profile.

In `claudine::l1`, the slowest modules are the ones that prepare schemas on
purpose: `claudine_schemas_embedded` (423 tests, 568 s),
`claudine_schemas_matrix` (330, 302 s), `claudine_schemas` (69, 174 s, up to
9.2 s), `shipped_artifacts` (95, 139 s), `container_schema_recursion`
(26, 108 s, mean 4.2 s), `installed_registration` (41, 111 s, up to 9.7 s),
and `registration_inventory` (12 tests, 66 s, two over 10 s). The 5–10 s
tests there do several things in one test: `registration_inventory` writes
the whole bundle to a temporary home and loads it from text
(`claudine/lib/tests/l1/registration_inventory.rs:41-76`), then builds a new
`DarkmatterSchemas` per case; the `*_cancelled_rejects_forbidden_actions`
tests in `claudine_schemas.rs` run ten judgments in a loop (`:2324-2349`).

**Confidence.** High for the distribution and for the per-test cost. High
that the slow tests reach the profile preparation; the share of each test it
accounts for was bounded (at most 660 of 736 ms), not measured.

**Spike:** [S1](#recommended-spikes), then [S4](#recommended-spikes).

### T3. The provider wait floor is paid by every test that launches a provider

Each launch of a fake provider costs 75 ms of sleep (R4). I did not count
launches across the suite; `sequence_shell_templates`, `current_pid`,
`sequence_task_providers`, and the loop and budget tests launch several per
test.

**Spike:** [S5](#recommended-spikes).

### T4. Spawns per test explain the module means

From reading the test sources (nothing was run):

| Module | `claudine` processes per test | Mean |
| --- | --- | --- |
| `sequence_shell_templates` | 1 real run, shell only | 1.6 s |
| `dry_run_schema_key_occurrences` | 1 dry run (2 for 13 tests) | 1.9 s |
| `dry_run_launch_values` | 2, both usually refuse early | 2.0 s |
| `dry_run_task_turn_writes` | 2: a dry run and a real run | 3.4 s |
| `current_pid` | 1 real run with a fake provider | 3.5 s |
| `dry_run_initialized_files` | 2: a dry run and a real run | 3.6 s |
| `dry_run_body_sections` | 2–3 | 4.9 s |
| `dry_run_body_mode` | 2 (3 for 5 tests) | 5.3 s |
| `dry_run_group_scope` | 2; the real run launches parallel legs | 6.2 s |

- **A single dry-run spawn cost 1.3–1.7 s in this run**: the 0.49 s process,
  stretched about three times by host load and 14-way parallelism.
- **Pairing a dry run with its real run is the common shape.** A search of
  module doc comments finds 27 modules that do it: 1,891 tests and 5,183
  test-seconds, 43% of the CLI suite. The search is a heuristic.
- **A real run that launches a fake provider costs 2–4.5 s**, more than the
  spawn count predicts. The 75 ms wait floor (R4) is part of it but not all;
  the rest is unexplained.
- **No test in these modules loops a matrix inside one test.** Rows are
  stamped out one per `#[test]`, so merging assertions would save little:
  each test feeds a different document.
- **Fixture setup is negligible.** `CliProcessFixture::named`
  (`claudine/cli/tests/common/mod.rs:322-350`) creates three directories and
  writes one small file; fake binaries are hard-linked; `git init` is opt-in
  and none of the ten most expensive modules use it.
- **The dry-run check cannot be called in process from `tests/l1`.**
  `claudine-cli` is a binary-only crate, and the check lives in
  `claudine/cli/src/commands/document_check/`. The CLI's own unit tests,
  which run in process, average 0.09 s.

Some behavior is exercised at both levels. Three cases worth a look, none of
which I compared case by case:

- `claudine_schemas_embedded` (324 matrix tests, 291 s) and
  `claudine_schemas_matrix` (330, 302 s) run the same table against the
  embedded and the installed bundle. That parity is deliberate.
- The library's `shell_template_program_approval` tests (106, 149 s) and the
  CLI's `sequence_shell_templates` (319, 515 s) appear to cover the same
  behavior.
- The library's `check_tree` tests (83, 179 s) drive `check_sequence_tree`,
  the walk the CLI `dry_run_*` modules exercise through the binary.

The repository's rules narrow the options: a test may not replace the
shipped schemas with reduced ones to go faster, removing cases is not a fix,
and a `slow_` prefix is not a fix. Lowering the CPU each process spends and
serving precompiled artifacts are the sanctioned routes, which is R1 again.

**Confidence.** High for spawn counts and fixture cost. Medium for the
overlap between levels.

**Spike:** [S4](#recommended-spikes).

## Recommended spikes

Each spike answers one question with a measurement or a prototype, and is
small enough to finish before deciding on a fix. They are in priority order.

| # | Question | Method | Done when |
| --- | --- | --- | --- |
| S1 | How much of the 300 ms profile preparation can be removed, and by which change? | Time each phase of `profile_with` in release (verification, YAML kinds, declared types, catalog, trigger load). As a cheap first variant, try `opt-level` for `darkmatter` and `claudine` in the test profile and record what a library test and a debug spawn cost. Then prototype three changes separately: serve kinds, types, and catalog from the shipped artifact; skip digest verification for the compiled-in inventory; prepare members lazily. Record CPU and peak memory for `compose --dry-run`, `sequence --dry-run`, and `errors` after each. | A table of saved milliseconds and megabytes per change, and a recommendation. Target to test: a trivial `compose --dry-run` under 80 ms and under 80 MB in release. |
| S2 | What does a `before_tool` hook need, and what does each unneeded piece cost? | Use the existing spans (`handle_env_detect`, `dispatch_load_config`, `dispatch_compile_runtime`) to split the 33 ms and the 200 ms. Prototype a lazy environment that runs structure detection and the dirty check only when something reads them. Separately time protect compilation and the config schema preparation. | Per-piece timings in a small repository and in this one, and a prototype showing `handle` CPU in this repository. Target to test: under 20 ms. |
| S3 | Why does `sequence` cost 420 ms more than `compose` before its first step, and what repeats per step in a real run? | Add timers around `formal_sequence_kind`, owner preparation, and each `discover_schema_owner` call. Run a real 20-step sequence with work counters and read `EffectivePreparation`, trigger discovery, and source-read counts per step. Repeat with a prompt of realistic size (a research fleet row). | The fixed cost attributed to named phases, and per-step counts compared with the dry run's. |
| S4 | After S1, what is left in the slow tests? | Re-run `just test` in `claudine/` on a quiet host with the S1 prototype and compare per-module test-seconds with the tables in this review. Then answer three things: why a real run with a fake provider costs 2–4.5 s; what one schema judgment on a fresh `DarkmatterSchemas` costs (the 8–10 s library tests); and whether moving `document_check` behind a library entry point, so `dry_run_*` cases can run in process, is worth its design cost. | A before and after table, the real-run premium attributed, and a yes or no on the in-process route with the seconds it would save. |
| S5 | Can the wait loop block in place of polling without losing press feedback or the escalation ladder? | Prototype a waiter thread plus channel on Unix (and the equivalent on Windows), run the signal-handling and PTY tests, and count provider launches in the L1 suite to size the gain. | The prototype passes the existing signal tests on Linux and macOS, and the per-launch floor is measured. |
| S6 | Do the per-event streaming costs show up on a real session? | Record one long Claude stream (thousands of deltas, a large tool input). Replay it through the parser and sink with and without: a held log file handle, one JSON parse per line, and parse-at-block-stop for tool input. Fill `claude_parse.rs` with that bench. | CPU per event before and after each change, and a decision on which are worth doing. |
| S7 | What is the smallest check that would have caught the R1 growth and the `errors` regression? | Script the baseline table (hermetic home, CPU time, peak memory, a dozen commands) as a `just` recipe that writes a record and compares it with the previous one. Decide where it runs; it does not need CI. | A recipe that reproduces this review's baseline table in under a minute, and a threshold that flags a 25% change. |
| S8 | Which dependencies can leave the default `claudine-cli` build? | Run `just benchmark-compile`, then measure cold build time and binary size with each of these removed or feature-gated: `messenger` providers (`twilight-http`, `zbus`), the Mermaid stack reached through `darkmatter`, `schematic-definitions` reached through `biscuit-speaks`, and the `darkmatter-cli` dependency. Try `strip = "symbols"` for release. | Build seconds and megabytes saved per removal, with what each one would cost in features. |

S1 comes first because it pays three times: commands, tests, and CI. S4
depends on it. S2 is independent and can run in parallel. S5 is the smallest.

## What this review did not cover

- **Windows and macOS.** Everything was measured on Linux. Process creation
  and file-system walks cost more on Windows, so R1 and R2 are likely worse
  there; the 2026-11-30 note in `.config/nextest.toml` records a 4.4 s
  first-exec signature check for the debug binary on macOS.
- **Real providers.** All real runs used a fake provider. Time to first
  token, steering, and the Codex and Pi protocol paths were not exercised.
- **Interactive paths.** The config TUI, the dashboard, and file-reference
  completion were not measured.
- **Compile time of the test binaries.** Only a release build of the CLI was
  timed.
- **Rendezvous.** The daemon and its report path were out of scope; the
  report was disabled in every measurement.
