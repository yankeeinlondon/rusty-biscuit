---
scope: "Runtime and test performance of the Darkmatter library, the md CLI, and DMLS"
captured: "2026-12-04"
commit: "a27d291b2 plus the uncommitted changes in the feat/fix-sequence worktree"
host: "AMD EPYC 9175F (16 cores), 64 GB, Linux 7.0.14"
rustc: "1.98.1"
build: "release for runtime figures, the dev/test profile for test figures"
---

# Darkmatter Performance Review (2026-12-04)

## Summary

Composition itself is fast. Almost all of the time a user or a test waits for
is spent before or around it, in four places:

| # | Where | Cost today | Who pays |
| --- | --- | --- | --- |
| 1 | Every `md` command that opens a file walks the whole repository to detect its package structure | about 80 ms per command in this monorepo, against about 10 ms in a small repository | every `md` call, and every Claudine launch that goes through the same capture |
| 2 | `md compose` runs that walk twice | about 100 ms of a 171 ms trivial compose | every `md compose` |
| 3 | DMLS prepares all 153 user-event templates before its first diagnostics | 0.65 s of a 0.70 s cold start (release); 1.2 s in every test process | every editor session, and about 1,400 DMLS tests |
| 4 | The pre-compose reference check prepares each included child from scratch | 4.4 ms per `::file` in this monorepo, against 0.2 ms to actually compose it | documents with many inclusions |

For tests, the DMLS suite is 12% of the tests and 72% of the test time, and
item 3 is most of it. Fixing item 3 alone should remove roughly 1,700
CPU-seconds from a full local L1 run.

The recommended spikes are listed in [Spikes](#spikes). Spikes 1 to 4 are the
ones worth doing first.

## How this was measured

- **Host load.** Other sessions were building and testing on this host
  throughout (load average 21 to 38 on 16 cores). Wall-clock figures are
  therefore inflated and noisy. Each command figure below is the run with the
  lowest CPU time out of 11 (commands) or 2 to 3 (tests). Where a comparison
  matters, it is between settings measured minutes apart with the same method,
  so the ratios are more trustworthy than the absolute values.
- **Binaries.** `md` was built with `cargo build --release -p darkmatter-cli`
  from this worktree. `dmls` is the release binary already in `target/release`
  (built 18:30 the same day). Test figures use the test binaries from the
  17:59 build.
- **Three settings for `md`.** The same fixtures
  (`darkmatter/benchmarks/fixtures/`) were run in place inside this monorepo
  (22,350 tracked files, a linked worktree), copied into a new one-commit Git
  repository, and copied into a directory outside any repository.
- **Where time goes.** No sampling profiler is installed on this host (`perf`,
  `samply`, `strace`, `valgrind` are absent). Stacks were sampled by running
  the process under `gdb` and interrupting it at fixed intervals. Sample counts
  are small (12 to 22 per case), so they identify the dominant cost reliably
  but not a precise share.
- **Test durations.** From the JUnit report of the full Darkmatter L1 run that
  finished at 18:18 (19,674 tests, 0 failures, 617 s wall), plus the slow-test
  history in `target/slow-tests/runs.jsonl`. That run was made under the load
  described above; isolated per-test CPU times were measured separately to
  correct for it.

Not measured: macOS and Windows, the Criterion benches in `lib/benches/`, the
L2/L3/browser tiers, remote reads, CI durations, and a full L1 run on an idle
host.

## Runtime: the `md` CLI

### Command timings

Wall-clock milliseconds, release build:

| Command | This monorepo | Small repository | No repository |
| --- | ---: | ---: | ---: |
| `md --version` | 4 | 4 | 4 |
| `md hash` | 94 | 11 | 10 |
| `md get <file> title` | 89 | 12 | 13 |
| `md toc` (1,000 headings) | 103 | 22 | 16 |
| `md render` (basic) | 113 | 28 | 24 |
| `md render` (40 code blocks) | 106 | 30 | 23 |
| `md render --output html` (40 code blocks) | 147 | 44 | 40 |
| `md schema validate` | 105 | 35 | 28 |
| `md validate refs` | 184 | 22 | 15 |
| `md graph` (40 inclusions) | 210 | 60 | 37 |
| `md compose` (trivial) | 171 | 35 | 27 |
| `md compose` (schema + one inclusion) | 209 | 49 | 45 |
| `md compose` (interpolation heavy) | 197 | 43 | 38 |
| `md compose` (40 inclusions) | 425 | 101 | 95 |

Process start is not a problem: `md --version` takes 4 ms even though the
binary is 157 MB on disk. The work each command does on its document is also
small. The difference between the first column and the other two is the
subject of findings R1 to R3.

### R1. Every file command walks the whole repository

`md hash <file>` needs the repository root to resolve its argument. To get it,
the CLI captures the full repository context group, which includes monorepo
package detection, and that detection walks the entire tree looking for nested
workspace markers:

```text
darkmatter_cli::commands::hash::run_hash
  MdRequest::launch_context
    compose::context::request::discover_repository
      capture_runtime_context_for_groups(.., [ContextGroup::Repo], ..)
        ContextCapture::new
          sniff::filesystem::repo::types::detect_repo_structure
            sniff::filesystem::repo::nested::discover_nested_workspace_outcomes
              ignore::WalkParallel::visit
```

Every sample taken during `md hash` in this monorepo was inside that walk. It
costs about 80 ms of wall time and more CPU than that (113 ms user + sys for a
94 ms run), because the walk is parallel. In a one-commit repository the same
command takes 11 ms.

The cost grows with the size of the repository the document lives in, and it
is paid by commands that read nothing about packages (`hash`, `get`, `toc`,
`render`).

### R2. `md compose` discovers the repository twice

`md compose --perf` on the trivial fixture, release build, in this monorepo:

| Setup phase | Time |
| --- | ---: |
| resolve input | 50.1 ms |
| capture context | 48.1 ms |
| validate references | 15.5 ms |
| build options | 17.2 ms |
| **compose pipeline (all stages)** | **8.3 ms** |

"Resolve input" is the discovery in R1. "Capture context" is a second one:
`ComposeOptions::for_document` calls
`CurrentAuthority::establish_ambient_repository`
(`darkmatter/lib/src/markdown/compose/context/current.rs`), which discovers
again unless a discovery was handed to it. A hand-off already exists
(`adopt_ambient_repository`, whose doc comment says it exists "so the request
still discovers its repository once"), but the `md compose` path does not use
it for the launch context's discovery.

Outside a repository both phases together take 0.6 ms.

### R3. The reference check costs far more per inclusion than composing does

The 40-inclusion fixture includes one small child 40 times.

| | This monorepo | No repository |
| --- | ---: | ---: |
| validate references (before composing) | 177 ms | 56 ms |
| transclusion resolve (during composing) | 8.6 ms | 5.4 ms |

That is 4.4 ms per inclusion to check and 0.2 ms to compose. All 14 samples
taken during the check were in `reference::graph::build_node`, 13 of them in
`reference::graph::prepare_content`. Inside it, the time went to:

- compiling `$path` trigger patterns into regular expressions again for each
  node (`triggers::matcher::matches` → `glob::roots::prepare` →
  `globset::new_regex`), 4 of 14 samples;
- trigger discovery for each node (`triggers::discovery::scan_with_source`),
  3 of 14;
- `schema_validation::prepare_caller_projection`, 4 of 14.

The same child is prepared 40 times with nothing reused between copies, and
the per-node cost is higher in this monorepo because it has more trigger
files to match. `md validate refs` and `md graph` use the same graph build.

"Build options" tracks "validate references" within 2 ms in every run, so it
probably contains it. That should be confirmed before either number is used as
a budget.

### R4. Fixed start-up cost outside a repository (low priority)

With no repository, a trivial compose takes 27 ms, of which the pipeline is
about 2 ms. Samples of the remainder landed in one-time preparation: compiling
the schema envelope validators (`simplified_schema::envelope::admit_with`
behind a `OnceLock`, reaching `jsonschema` and `fancy_regex` compilation) and
compiling glob patterns (`biscuit_file::file_reference::glob::parse::compile`).
This is small in absolute terms and only matters once R1 to R3 are fixed.

## Runtime: DMLS

### R5. Cold start is spent preparing the user-event catalog

Time from process start to the first `publishDiagnostics` for one opened
document, release build:

| Workspace | First diagnostics | CPU | Peak memory |
| --- | ---: | ---: | ---: |
| Small repository | 0.70 s | 0.70 s | 239 MB |
| This monorepo | 0.81 to 0.84 s | 1.2 s | 266 MB |

`initialize` returns in 4 ms. All 22 samples taken across the following
0.66 s had this stack:

```text
dmls::overlay::select_host
  darkmatter::lifecycle::host_profile::builtin_error_codes
    darkmatter::user_events::catalog::embedded_catalog
      darkmatter::user_events::template::schema::compile   (per template)
        biscuit_file::yaml::write::to_yaml_string
        simplified_schema … parse_standalone / lower_document
```

`builtin_error_codes` (`darkmatter/lib/src/lifecycle/host_profile.rs`) needs
only the detail field names of each active classification. To get them it
calls `embedded_catalog()`, which fully prepares all 153 templates: each one's
facts schema is re-serialized to YAML, parsed as a standalone schema, and
lowered. The CLI already avoids this (`embedded_template_at` prepares only the
selected template and its ancestors); DMLS does not.

The 239 MB peak for one small document is also worth explaining. It was not
attributed in this review.

## Test performance

### Shape of the suite

The 18:18 full L1 run, per test binary (durations as recorded under load):

| Binary | Tests | Test-seconds | Median | Over 5 s |
| --- | ---: | ---: | ---: | ---: |
| `darkmatter` (unit) | 6,587 | 421 | 0.05 s | 1 |
| `darkmatter::l1` | 7,511 | 1,072 | 0.10 s | 0 |
| `darkmatter-cli` (unit) | 250 | 12 | 0.04 s | 0 |
| `darkmatter-cli::l1` | 2,864 | 937 | 0.20 s | 9 |
| `darkmatter-lsp` (unit) | 997 | 897 | 0.04 s | 8 |
| `darkmatter-lsp::l1` | 1,430 | 5,282 | 3.64 s | 242 |
| **Total** | **19,674** | **8,621** | | **260** |

DMLS is 2,427 tests (12%) and 6,179 test-seconds (72%). `darkmatter-lsp::l1`
alone is 7% of the tests and 61% of the time.

Run alone, so without the load:

| Test | CPU (user + sys) |
| --- | ---: |
| any binary, filter matching no test | 0.01 s |
| typical `darkmatter::l1` test | 0.03 to 0.07 s |
| typical `darkmatter-cli::l1` test | 0.03 to 0.2 s |
| `darkmatter-lsp::l1` `lsp_session::*` | 1.3 to 1.4 s |
| `darkmatter-lsp::l1` `claudine_schema_discovery::*`, `claudine_editor_parity::*` | 3.1 to 3.4 s |

Process start is negligible, so running each test in its own process is not
the problem in itself. The problem is one-time preparation that each process
repeats.

### T1. About 1,400 DMLS tests each prepare the whole user-event catalog

This is R5 seen from the test suite. In a test build the preparation takes
about 1.2 s (10 of 12 samples of an `lsp_session` test were inside
`embedded_catalog`). Counting the DMLS tests that took over 1 s in the run
gives 1,195 in `l1` and 241 unit tests, so roughly 1,436 tests pay it:
about 1,700 CPU-seconds per full run, or about 2 minutes of wall time on the
14 threads `test-threads = -2` gives this host.

The largest modules by total time are all on this floor:

| Module | Tests | Median under load |
| --- | ---: | ---: |
| `providers::frontmatter` (unit) | 162 | 3.4 s |
| `lsp_session` | 112 | 3.7 s |
| `schema_slots_editor` | 67 | 3.9 s |
| `diagnostics::frontmatter` (unit) | 53 | 3.2 s |
| `typed_load_data_editor` | 49 | 3.7 s |
| `referenced_targets` | 48 | 3.8 s |

### T2. Claudine-bundle DMLS tests also prepare the host registration

About 240 tests (`claudine_schema_discovery`, `claudine_editor_parity`,
`registered_error_codes`, `claudine_task_guards`, `current_member_diagnostics`,
and similar) take 3.1 to 3.4 s alone. Samples of one of them:

- 10 of 22 in `darkmatter::config::registration::profile_of` →
  `prepare_members`, including a second preparation under
  `simplified_schema::resolve::presentation::with_legacy_sharing`
  (`LoadedRegistrations::reprepared`, called from
  `darkmatter/dmls/src/overlay/hosts.rs`);
- 8 of 22 in the catalog preparation from T1.

So about 1.9 s per test is registration preparation, of which part is the
second pass. Whether a real editor session pays the same double preparation
on a Claudine document was not measured.

### T3. The suite has little headroom under load

Of the last 30 full local L1 runs in the slow-test history, 27 recorded no
test over the 5 s threshold. The 18:18 run recorded 260, every one of them a
test that takes 1.3 to 3.4 s alone. The slowest was 11.7 s against the 30 s
kill. The DMLS floor is what turns a busy host into slow-test noise, and on a
slower or more contended machine (a 4-core CI runner) the same tests are the
ones nearest the timeout.

### T4. A few CLI test families are heavy by design

`finding_identity_matrix` (22 tests, 0.7 to 1.1 s CPU each),
`supplied_section_recovery` (10 tests, 1.5 to 2.1 s), and
`compose_after_initialize` spawn `md` several times per test. Together they
are about 130 of the CLI's 937 test-seconds. This is a minor cost; they are
listed because they are the CLI's only entries in the slow-test history.

### T5. Build and link size (not measured as time)

- The six Darkmatter test binaries are 434 to 623 MB each (3.0 GB in total),
  and `md` is 498 MB in a dev build and 157 MB in release.
- `target/debug` in this worktree is 237 GB with 18,407 files in `deps/`.
- The release build of `darkmatter-cli` compiled 825 units. Its slowest units
  form one chain that Darkmatter must wait for:
  `schematic-definitions` (110 s) → `schematic-schema` (46 s) → `sniff` (27 s)
  → `simplified-schema` (20 s) → `darkmatter` (51 s). The first two are there
  only because Sniff depends on them. These durations were taken while another
  release build shared the host, so treat them as an ordering, not as absolute
  times.

The time from a one-line library edit to a running test was not measured,
because doing so would have taken the build lock from the other sessions in
this worktree. It is the main unmeasured part of test performance.

### T6. Nothing fails when these costs regress

The library has 18 Criterion benches, work counters, and `md compose --perf`.
CI compiles the benches but runs none of them for this area, and the benchmark fixtures live
inside this repository, so every CLI figure taken on them includes the R1
cost without showing it. The two largest runtime costs in this review
(a repository walk per command, a full catalog preparation per editor
session) are each a count that a deterministic test could pin: walks per
request, templates prepared per session.

## Spikes

Each spike states the question, the smallest experiment that answers it, and
the result that would justify a fix. Listed in recommended order.

### Spike 1: root-only repository discovery for file resolution (R1)

- **Question.** What does each `md` command, and the file-resolution context
  generally, actually read from the repository observation? If most paths need
  only the root (the nearest `.git`), can package detection be deferred until
  something reads `ctx.repo` package data or a package or package-area schema
  root?
- **Experiment.** Add a counter for nested-workspace walks, list the readers
  of the package structure, then prototype a root-only capture for
  `discover_repository` with package detection on demand. The document's own
  package can be found by walking up from the document, which needs no tree
  walk.
- **Worth fixing if** `md hash` and `md render` in this monorepo drop from
  about 90 to 110 ms to within 10 ms of the small-repository figures, with no
  change in resolved paths or schema roots across the entry-point parity
  matrix.
- **Also answer.** Whether Claudine's launch path pays the same walk. Another
  session is measuring Claudine separately; share the result.

### Spike 2: one discovery per compose request (R2)

- **Question.** Why does `ComposeOptions::for_document` not adopt the
  discovery `launch_context` already made, and is anything relying on the
  second one (for example a document outside the launch repository)?
- **Experiment.** Pass the launch discovery through
  `adopt_ambient_repository` when the document's anchor is in the same
  repository, and assert one walk per request with the counter from Spike 1.
- **Worth fixing if** "capture context" falls from about 48 ms to under 1 ms
  in this monorepo. This is independent of Spike 1 and smaller; if Spike 1
  lands first the saving shrinks but the double work is still wrong.

### Spike 3: reuse within the reference graph build (R3)

- **Question.** Which of these removes most of the 4.4 ms per inclusion:
  compiling each trigger's `$path` matcher once per registry, discovering
  triggers once per source directory per request, or preparing a child once
  per (file, caller state) instead of once per occurrence?
- **Experiment.** Add the three memos one at a time and record "validate
  references" for the 40-inclusion fixture in all three settings after each.
  Then check whether composition could reuse the children the check already
  prepared, since today the check does more work than the composition it
  guards.
- **Worth fixing if** the check for 40 inclusions drops below 30 ms in this
  monorepo (from 177 ms), and `md validate refs` and `md graph` improve with
  it.
- **Risk to examine.** Finding identity depends on per-occurrence records, so
  a memo must share preparation without merging occurrences.

### Spike 4: DMLS without full catalog preparation (R5, T1)

- **Question.** What is the cheapest correct source of "detail field names per
  active classification"?
- **Options to compare.**
  1. Read the detail declaration from each template's source without preparing
     its schema.
  2. Publish the names in the shipped artifact (`lib/generated/shipped.json`),
     next to the other prepared sections.
  3. Prepare templates on demand per classification, as the CLI does.
- **Experiment.** Prototype option 1 or 2, then measure DMLS first-diagnostics
  time with the same probe (start, `initialize`, `didOpen`, wait for
  `publishDiagnostics`) and rerun the full DMLS L1 suite.
- **Worth fixing if** release cold start drops from 0.70 s to under 0.15 s and
  an `lsp_session` test drops from 1.3 s to under 0.3 s CPU. Expected suite
  effect: about 1,700 CPU-seconds less per full L1 run.
- **Keep.** The full-catalog verifier must still judge every template; only
  the editor's metadata read should stop preparing them.

### Spike 5: host registration preparation in DMLS (T2)

- **Question.** Does a real DMLS session on a Claudine document prepare the
  registration twice (once to load, once in `reprepared` for the hover
  projection) before first diagnostics, and can the second view be derived
  lazily, on the first hover?
- **Experiment.** Run the cold-start probe on a Claudine document with the
  Claudine bundle registered and sample it. Separately, measure how much of
  the 1.9 s test cost is the second pass.
- **Worth fixing if** the second pass is more than about a third of the
  registration cost, or shows up before first diagnostics in a real session.
- **Follow-up for tests only.** If preparation stays expensive, evaluate
  optimizing the `darkmatter` crate's registration modules in the test
  profile, as the workspace already does for `simplified-schema` and
  `jsonschema`.

### Spike 6: DMLS memory (R5)

- **Question.** What holds 239 MB after opening one small document in a small
  repository?
- **Experiment.** Run the probe under a heap profiler (the
  `pipeline_work_alloc` bench already has a counting allocator that could be
  reused) and attribute peak live bytes. Repeat after Spike 4, since the
  prepared catalog is the first suspect.
- **Worth fixing if** a single owner accounts for more than about 50 MB.

### Spike 7: an idle-host baseline and thread sensitivity (T3)

- **Question.** What is the full L1 wall time on a quiet host today, and after
  Spike 4? How does it change with 4, 8, and 14 test threads?
- **Experiment.** Three full runs per thread count on an idle host, before and
  after. Record total wall time, total test-seconds, and the slowest test.
- **Why.** Every suite-level number in this review was taken under load. The
  ratios hold, but the absolute run time, which is what a developer feels, is
  not known. This also sets the baseline the other spikes are judged against.

### Spike 8: the edit-to-test loop (T5)

- **Question.** After a one-line change in `darkmatter/lib`, how long until
  one `darkmatter::l1` test runs, and how is that split between compiling the
  library, compiling the test crate, and linking a 600 MB binary?
- **Experiment.** `cargo build --timings` for `-p darkmatter --tests` after
  touching one library file, on a quiet host, three times. Then try, one at a
  time: `debug = 0` for the Darkmatter crates in the dev profile,
  `split-debuginfo`, and removing the `schematic-*` crates from Sniff's
  default dependency set.
- **Worth fixing if** any one change cuts the loop by more than 20%.
- **Out of scope for the spike.** Splitting the `darkmatter` crate. Decide
  that only if the numbers show the single 357,000-line crate is the
  bottleneck.

### Spike 9: deterministic performance guards (T6)

- **Question.** Can the costs above be pinned as counts in L1, so that they
  cannot return unnoticed?
- **Experiment.** Using the existing `work-counters` feature, write tests that
  assert: at most one repository walk per `md` request (zero for a request
  that reads no package data, once Spike 1 lands); no full catalog preparation
  in a DMLS session that opens a document; and a per-inclusion bound on
  trigger-matcher compilations in the reference check. Add a monorepo-sized
  generated tree (about 20,000 files) to the benchmark fixtures so the release
  CLI runner reports small-repository and large-repository figures separately.
- **Worth doing if** each guard is deterministic and fails on today's code.

### Spike 10: fixed start-up cost (R4), after the others

- **Question.** Of the roughly 25 ms a trivial compose spends outside the
  pipeline with no repository, how much is validator and pattern compilation
  that could come from the shipped artifact or be compiled lazily?
- **Experiment.** Sample a trivial compose outside a repository with a real
  profiler (see below) and rank the one-time initializers.
- **Worth fixing if** two or three initializers account for more than 15 ms.

## Tooling gap

This host has no sampling profiler, which is why the attributions here rest on
a dozen or two `gdb` interrupts per case. Installing `perf` (or `samply`) on
the Linux build host would make every spike above faster and its evidence
stronger, and the `profiling` Cargo profile already exists for it.
