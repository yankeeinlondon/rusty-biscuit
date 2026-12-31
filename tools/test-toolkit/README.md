# test-toolkit

Shared test lifecycle helpers for the Rusty Biscuit workspace.

## What it provides

This crate solves nine common pain points when writing tests in a Rust workspace:

1. **Tracing output in tests** — `trace_phase!` macro and `init_test_tracing()` to emit structured spans around setup/body/teardown phases.
2. **Safe environment variable mutation** — `EnvGuard` RAII guard that restores env vars after test completion, even when tests panic.
3. **Containing detached audio** — `LockedAudioSpool`, the one publication fixture for Playa's detached spool.
4. **Nextest integration** — Works out of the box with the workspace `.config/nextest.toml` for slow-test detection and JUnit reporting.
5. **Tests that never compile** — `test_layout`, the layout gate for a package that declares its test binaries explicitly (`autotests = false`).
6. **Proving the arguments a program received** — `argv_recorder`, the body of a native executable that records its argument vector. A consuming package declares one thin `[[bin]]` whose `main` returns `test_toolkit::argv_recorder::main()`; its tests copy that binary onto the child's `PATH`, point `ARGV_RECORDER_FILE` at a file, and read every run back with `read_argv_records`. Optional `ARGV_RECORDER_STDOUT` and `ARGV_RECORDER_STDERR` values emit stream probes after a successful record, so redirection tests can use the same native executable on every OS.
7. **Counting allocations** — `alloc_count`, a global allocator that counts allocations, bytes, and peak live bytes, for benches that make allocation claims.
8. **Launching "the user's editor"** — `fake_editor`, the body of a native fake text editor. A consuming package declares one thin `[[bin]]` whose `main` returns `test_toolkit::fake_editor::main()` and points `EDITOR` at it. Environment variables drive it: record its arguments (`FAKE_EDITOR_RECORD`, in the `argv_recorder` format), write or atomically replace the target (the last argument), delete it, exit with a code, print to either stream, read a stdin line, report which streams were terminals (`read_stdio_report`), spawn a sleeping child and record its PID (`read_pids`), ignore `SIGTERM` on Unix, pause on a marker file until the test removes it, or create a ready marker and hold until killed. A held or spawned process exits on its own after two minutes, so a failed test cannot leak it. The variables and their order are documented on the module.
9. **One YAML writer** — `serializer_guard`, the source guard that fails on a production call to a YAML backend's document serializer outside a package's reasoned allowlist.

## Usage

Add `test-toolkit` as a dev-dependency:

```toml
[dev-dependencies]
test-toolkit = { path = "../../tools/test-toolkit" }
```

## API

### `trace_phase!` macro

Wrap a code block in a named tracing span so you can see setup vs body vs teardown timing in test output.

```rust
use test_toolkit::{init_test_tracing, trace_phase};

#[test]
fn my_test() {
    init_test_tracing();

    let db = trace_phase!("setup", {
        Database::connect()
    });

    trace_phase!("body", {
        db.query("SELECT 1").unwrap();
    });

    trace_phase!("teardown", {
        db.close();
    });
}
```

Spans are created at `INFO` level. If you do not see output, call `init_test_tracing()` at the start of your test binary or set `RUST_LOG=info`.

### `EnvGuard` — safe environment variable mutation

Temporarily set or remove an environment variable. The original value is restored when the guard is dropped, even if the test panics.

**Safe constructors** (preferred for most tests):

```rust
use test_toolkit::EnvGuard;

#[test]
fn env_test() {
    let _guard = EnvGuard::set_safe("MY_API_KEY", "test-key");

    // variable is "test-key" here
    assert_eq!(std::env::var("MY_API_KEY").unwrap(), "test-key");

    // automatically restored to previous value (or removed if unset) at end of scope
}
```

**Unsafe constructors** (use with `#[serial_test::serial]`):

```rust
use test_toolkit::EnvGuard;

#[test]
#[serial_test::serial]
fn env_test() {
    let _guard = unsafe { EnvGuard::set("MY_API_KEY", "test-key") };
    // ...
}
```

The safe variants acquire an internal mutex, so they can be used without `#[serial_test::serial]` in most cases. For heavy concurrent test suites, `#[serial_test::serial]` is still recommended.

### `init_test_tracing()`

Configure a tracing subscriber at `INFO` level so `trace_phase!` spans are visible. Multiple calls in the same test binary are idempotent.

```rust
use test_toolkit::init_test_tracing;

#[test]
fn my_test() {
    init_test_tracing();
    // trace_phase! spans will now appear in output
}
```

### `LockedAudioSpool` — detached-audio publication fixture

A test that inspects a durable Playa audio record must not leave that record
runnable, or it becomes audible after the test ends. Holding `worker.lock`
stops the scheduler but not a publisher: `playa::detached` commits and replaces
records under `queue.lock`, so a cleanup scan without that lock can iterate past
a record another actor is committing.

`LockedAudioSpool` owns a private spool root (`0o700` on Unix), holds
`worker.lock` for its whole lifetime, and takes `queue.lock` around every scan
and removal.

```rust
let spool = test_toolkit::LockedAudioSpool::new(&root);
// ... publish and assert on the durable record ...
spool.clear_pending().expect("pending records removed under the queue lock");
```

`Drop` repeats the cleanup — including while a test is unwinding — as a single
`queue.lock` critical section that ends by releasing `worker.lock` and only then
releases `queue.lock`. That is the order `playa::detached::run_scheduler_with`
uses for its own final-empty handoff, and it is what stops a publisher from
committing a record, probing `worker.lock`, seeing the fixture as the worker
responsible for it, and leaving it runnable. A cleanup failure is reported on
stderr and keeps worker ownership rather than releasing it over a record it
could not remove; when the thread is not already unwinding it also panics.

Use it instead of a local worker-lock guard. `tests/audio_spool.rs` carries the
regressions: a publisher committing under `queue.lock` while the fixture-owning
scope unwinds, a publisher arriving after the final scan, and a cleanup failure
that must not hand the spool on. The publisher-after-the-scan case needs
`observe_handoff`, which runs a callback inside the destruction critical section
— the interval it proves is two adjacent unlock calls wide, so an outside thread
would report the wrong order only occasionally.

### `require_level!` and `Backend` — per-backend L2 enforcement

`require_level!` takes the level, an availability probe, and a description of
what the test needs. Pass a `Backend` rather than a bare string wherever the
requirement is one of the four real-terminal harnesses:

```rust
use test_toolkit::{Backend, Level, require_level};

#[test]
fn level2_renders_in_real_terminal() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
}
```

A `&str` still works and is the right choice for requirements with no backend
identity (`"PTY (/dev/ptmx)"`, `"WezTerm + cliclick"`), but such a test can
never be demanded by CI and contributes no execution evidence.

### `expect_level!` — mandatory tiers, where a skip is not an option

`require_level!`'s clean skip is the right default for L2/L3, where the harness
is genuinely optional. Level 1 is the mandatory suite and has no such contract:
a gate that skips there is indistinguishable from a pass, so an unprovisioned
runner reports green while proving nothing.

`expect_level!` takes the same arguments and behaves identically, except that an
unavailable harness **panics** — naming the missing requirement, so the
diagnostic the skip used to print survives as the failure message:

```rust
use test_toolkit::{Level, expect_level};

#[test]
fn pty_prompt_accepts_a_keystroke() {
    expect_level!(Level::L1, pty_available(), "PTY (/dev/ptmx)");
}
```

Keeping such a test off a platform is a compile-time exclusion (`#![cfg(unix)]`
at the top of the binary), never a runtime probe. An operator-selected
exclusion (`BISCUIT_TEST_LEVEL`, `RUN_LEVEL3`) still skips: that is a
deliberate range choice, not absent infrastructure.

`Backend::as_str()` returns the stable identifier — `tmux`, `wezterm`, `kitty`,
`apple-terminal` — shared verbatim with the CI planner's
`KNOWN_L2_BACKENDS` (`ci-planner/lib/src/tables.rs`) and the `l2-backends` arrays in each package's
`[package.metadata.ci.tests]`.
`Backend::label()` is the separate human-readable name used in diagnostics, so
rewording a skip message cannot break a CI policy file.

#### `BISCUIT_TEST_REQUIRED_BACKENDS`

`BISCUIT_TEST_LEVEL_REQUIRED=2` turns every L2 skip into a panic, which is
unusable on a headless runner that can host tmux but not a GUI emulator.
`BISCUIT_TEST_REQUIRED_BACKENDS` scopes the same force to named backends:

```bash
BISCUIT_TEST_REQUIRED_BACKENDS=tmux            # one
BISCUIT_TEST_REQUIRED_BACKENDS=tmux,wezterm    # several
```

- a listed backend that is unavailable → panic
- an unlisted backend that is unavailable → clean skip, as before
- entries are trimmed and lowercased, and matched **exactly**: `tmux2` and
  `wez` are errors, not near-misses
- an unknown or empty entry panics even when the harness is present, because a
  silently dropped requirement can never fail again
- unset or blank means no requirement; it composes with, and does not replace,
  `BISCUIT_TEST_LEVEL_REQUIRED`

#### `backend-proof` binary — execution evidence

An installed `tmux` plus zero tmux tests is not evidence. While
`BISCUIT_TEST_REQUIRED_BACKENDS` is set, every gate decision is appended to
`backend-executions.jsonl` in the staging directory (`$BISCUIT_JUNIT_STAGE_DIR`,
else `target/nextest/ci-reports` under the workspace root), one JSON object per
line:

```json
{"backend":"tmux","test":"level2_dirty_tree::level2_dirty_tree_renders_in_tmux","decision":"run"}
```

`decision` is `run`, `skip`, or `panic`. Each line is a single `O_APPEND` write,
so the concurrent test processes nextest spawns cannot interleave. Recording is
a no-op when no backend is required, so local development pays nothing.

`backend-proof` then asserts that each required backend produced at least one
`run`:

```bash
cargo run -p test-toolkit --features backend-proof --bin backend-proof -- reset
just test-l2 <area>
cargo run -p test-toolkit --features backend-proof --bin backend-proof -- verify
```

`reset` must precede the run, or stale evidence satisfies the check. Exit codes:
`0` proved (or nothing required), `1` a required backend executed no test, `2`
bad configuration or unreadable evidence. `--stage-dir` and `--required`
override the environment.

### `test_layout` — consolidated-test layout gate

A package whose integration tests are consolidated into one binary per
execution contract sets `autotests = false` and declares each `[[test]]` with
an explicit `path`. Cargo then compiles only what those roots reach, so a new
top-level `tests/*.rs`, an undeclared `tests/<x>/main.rs`, or a module no `mod`
reaches silently never runs. `layout_violations` walks the module graph from
the declared roots (a `cfg`-gated `mod` still counts as declared) and names
every unreached file. It also flags a missing `autotests = false` and a
`[[test]]` without an existing `path`. Call it from a test in the package's
Level 1 binary:

```rust
use test_toolkit::test_layout::{collect_test_sources, layout_violations};

#[test]
fn every_test_source_is_compiled_by_a_declared_target() {
    let crate_root = biscuit_test_harness::manifest_dir!();
    let manifest = std::fs::read_to_string(crate_root.join("Cargo.toml")).unwrap();
    let files = collect_test_sources(&crate_root).unwrap();
    let violations = layout_violations(&manifest, &files);
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}
```

Also assert that `files` holds a few known paths, so a scan that read nothing
cannot pass. `darkmatter/lib/tests/l1/test_layout.rs` is the reference use.

### `alloc_count` — allocation counts for benches

`CountingAllocator` wraps the system allocator and keeps process-wide totals,
so work done on other threads is counted. Only a final binary can declare a
global allocator, so a bench target that measures allocations declares it
itself. A library's normal build never declares it. The one exception is the
library's own unit-test binary, which is also a final binary, when a scenario
needs crate-private functions: Claudine's lib declares it there under
`cfg(all(test, feature = "work-counters"))`. Either way the declaration and
measurement look like this:

```rust
#[global_allocator]
static ALLOCATOR: test_toolkit::alloc_count::CountingAllocator =
    test_toolkit::alloc_count::CountingAllocator;

test_toolkit::alloc_count::reset_peak();
let before = test_toolkit::alloc_count::snapshot();
run_scenario();
let used = test_toolkit::alloc_count::snapshot().since(before);
println!("{} allocations, {} bytes, peak {} bytes", used.allocations, used.bytes_allocated, used.peak_live_bytes);
```

Keep allocation measurement in its own bench target: counting adds atomic
operations to every allocation, so Criterion timings run under the system
allocator. To prove that code does a fixed amount of work, use a package's
`work-counters` feature in an L1 test instead; allocation totals vary with the
toolchain and are not stable enough to assert exactly.

### `leak-sweep` binary — post-run orphan detector

A cross-platform (macOS / Windows / Linux) helper that runs a command, then
reports any **child process that outlived it**. It snapshots the live process
set before and after the run and flags new survivors whose executable or command
line points inside the workspace root.

This complements nextest's per-test `LEAK` status: `LEAK` only catches children
still holding a test's stdout/stderr pipes, whereas this sweep also catches
detached orphans that closed or redirected those handles. Attribution is by
workspace path (not parent PID), because orphan reparenting is OS-specific.

It is feature-gated so library consumers do not inherit `clap`/`sysinfo`:

```bash
# wrap any command
cargo run -p test-toolkit --features leak-sweep --bin leak-sweep -- cargo nextest run

# or, from the repo root, wrap the whole test run:
just test-leaks            # all areas
just test-leaks claudine   # specific areas
```

Exit codes: the wrapped command's status, or `99` when the command succeeded but
leaked processes were found. Pass `--warn-only` to report without failing,
`--root <path>` to override the attribution root, and `--settle-ms <n>` to tune
the grace period before the final snapshot.

### `serializer_guard` — one YAML writer

Production YAML documents go through `biscuit_file::to_yaml_string`. Each
package that depends on a YAML backend (`serde_yaml`, `serde_yaml_ng`, or
`biscuit-file` with its `yaml` feature) scans its own production source from
one Level 1 test, listing only the direct calls a contract keeps:

```rust
use test_toolkit::serializer_guard::{Allow, assert_package};

const ALLOWED: &[Allow] = &[Allow {
    file: "src/markdown/hash/mod.rs",
    symbol: "hash_frontmatter_map",
    reason: "strict frontmatter hash input: the backend bytes are hashed",
}];

#[test]
fn yaml_serializer_guard() {
    assert_package(&biscuit_test_harness::manifest_dir!().join("src"), ALLOWED);
}
```

A site is a path, called or passed as a function value, that resolves to a
backend's `to_string`, `to_writer`, or `Serializer`. Resolution follows the
crate's `use` declarations (module and leaf aliases, groups, globs, and
re-exports between its modules) and `biscuit_file::serde_yaml_ng`, so changing
the import cannot hide a call; a method call such as `value.to_string()` is
never a site. Only modules a production target compiles are scanned, and
anything gated on `test` or marked `#[test]` is skipped. A failure names the
file, line, enclosing symbol, and resolved call. An entry that matches no site
fails as stale, so the list cannot outlive the calls it names.

`tests/serializer_guard_coverage.rs` reads the workspace manifests and fails
when a member that reaches a YAML backend has no guard test.

## Running tests

Use `cargo test` for standard test execution, or `cargo nextest run` for parallel, profile-aware test execution:

```bash
# Standard test run
cargo test -p test-toolkit

# Nextest run (picks up .config/nextest.toml)
cargo nextest run -p test-toolkit
```

## Nextest configuration

The workspace `.config/nextest.toml` defines slow-test thresholds:

- **default profile**: Tests slower than `5s` are flagged as slow after 3 periods.
- **ci profile**: Tests slower than `10s` are flagged as slow after 2 periods, and JUnit XML is written to `test-results.xml`.

## Verification

To verify that nextest picks up the slow-timeout configuration, run the `nextest_config_verification` integration test and check that the 6-second test is flagged as slow:

```bash
cargo nextest run --profile default -p test-toolkit --test nextest_config_verification 2>&1 | grep -i slow
```

Or use the justfile recipe:

```bash
just verify-nextest-config
```
