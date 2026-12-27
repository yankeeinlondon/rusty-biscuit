# biscuit-test-harness

Shared **real-terminal test harness** for the rusty-biscuit monorepo.

It lets a `cargo test` run spawn the workspace's CLI binaries (`bt`,
`question`, …) inside a *real* terminal emulator or multiplexer, drive
them with synthetic input, and capture the rendered pane text — so
glyph-width, SGR, OSC8, scroll-handling, and graphics-protocol
regressions become observable in assertions.

It is a `publish = false` workspace member, consumed as a
`[dev-dependencies]` entry by CLI test suites (e.g. `biscuit-terminal-cli`,
`biscuit-tui-cli`, `darkmatter-cli`).

## Testing vocabulary

The monorepo names tests by the resource they need: Level 1 (none), Level 2
(a real terminal), Level 3 (OS key events), plus browser, real, and slow
tiers (see the `rust-testing` skill). This crate covers Levels 2 and 3. Tiers
are separate from fidelity: the F1/F2/F3 rungs (Synthetic, Witnessed, Native)
say what a passing test proves. For the terminal boundary, Level 1 is F1,
Level 2 is F2, and Level 3 is F3.

| Level | What it is | Needs this crate? |
|-------|------------|-------------------|
| **Level 1** | PTY-based tests. The test generates input bytes; the binary parses them. No real terminal involved. Use `expectrl` directly. | No |
| **Level 2** | Run-in-real-terminal with IPC. The binary renders through a real terminal's display path; input is injected as bytes via the terminal's own CLI. | **Yes** — the `TerminalHarness` implementations. |
| **Level 3** | OS-level keyboard injection. Real `CGEvent` / X11 XTEST / `SendInput` key presses, so the *terminal's input encoder* fires. | **Yes** — one injector module per platform: [`cliclick`](src/cliclick.rs) (macOS), [`xdotool`](src/xdotool.rs) (Linux/X11), [`win_input`](src/win_input.rs) (Windows), plus [`xvfb`](src/xvfb.rs) (Linux, a private display that never touches the user's desktop). |

**Why Level 2/3 exist:** a Level 1 test can never catch a bug in the
*terminal's* encoder or display path, because the test itself produces
the bytes the binary parses — the terminal is never exercised. A
requirement of the form "when the user presses X, behaviour Y happens"
is only truly verified at Level 3 (real key injection), because Level 2
still injects input as bytes. Level 2 does verify what the program renders
and that it decodes a known byte sequence (for example kitty bytes piped
through the terminal's CLI), which is enough when the requirement is about
bytes arriving rather than about the key press itself.

## Quick start

```rust
use biscuit_test_harness::{TerminalHarness, skip_with_reason};
use biscuit_test_harness::wezterm::WezTermHarness;

#[test]
fn level2_prose_emits_sgr() {
    // Skip-clean: never fail when the required tooling is absent.
    if !WezTermHarness::available() {
        skip_with_reason("WezTerm CLI (set WEZTERM_UNIX_SOCKET)");
        return;
    }

    // `new()` defaults to SpawnVisibility::Background — the window
    // never grabs focus or appears on the active desktop.
    let mut harness = WezTermHarness::new();
    harness.spawn_shell().expect("spawn_shell");

    // Shell-model: drive the binary by typing a command line.
    harness
        .send_command_with_env(
            "bt prose --force-color \"<red>x</red>\"",
            &[("FORCE_COLOR", "1")],
        )
        .expect("send_command_with_env");

    let frame = harness.capture().expect("capture");
    assert!(frame.raw.contains("\x1b[31m"));   // SGR-bearing capture
    assert!(frame.plain.contains('x'));        // escapes stripped
}
```

## Locating the binary under test — `bin_exe!`

Any test that spawns a workspace binary should take its path from
[`bin_exe!`](src/bin_exe.rs) rather than `env!("CARGO_BIN_EXE_<name>")`:

```rust
use biscuit_test_harness::bin_exe;

let output = Command::new(bin_exe!("so-you-say")).arg("--help").output()?;
```

The `env!` form bakes in an absolute path under the *build* host's target
directory. **Every** hosted CI cell now executes a `cargo nextest archive` built
by another job and extracted into a temp directory — not just the `wsl2-ubuntu`
leg — so every spawn through `env!` fails there with `NotFound`. `bin_exe!`
reads nextest's run-time republication of the path first and keeps the
compile-time value as the fallback.

## The `TerminalHarness` trait

Every backend implements one **shell-model-first** contract:

| Method | Purpose |
|--------|---------|
| `spawn_shell()` | Open a fresh login shell in a new pane/window, wait for its prompt. Prepends the cargo target dir to `PATH` and forces color env vars. |
| `send_text(&[u8])` | Write **raw bytes** to the pane's stdin (escape sequences, kitty keyboard-protocol bytes, …). |
| `send_command_with_env(cmd, env)` | Type one command line with scoped `KEY=value` prefixes. Portable, single-quote-escaped. *(provided)* |
| `capture()` | Capture the pane's current rendered text as a [`CapturedFrame`]. |
| `settle()` | Sleep long enough for a redraw (default 200 ms). *(provided)* |
| `spawn_program(prog, args)` | Escape hatch: launch a binary directly, no shell. Defaults to `Unsupported`. *(provided)* |

### `spawn_shell` vs `spawn_program`

- **`spawn_shell` (recommended).** Spawns a POSIX shell (`bash`/`sh` —
  see `detect_shell`), augments `PATH`, forces color, waits for the
  prompt. Drive the binary with `send_text(b"bt …\n")` or
  `send_command_with_env`.
- **`spawn_program` (escape hatch).** Launches a program directly — no
  shell, no `PATH` augmentation, no prompt-readiness wait, no
  color-forcing. Only WezTerm, Kitty, and tmux override it; callers
  supply absolute paths and handle their own settling.

#### The pane's shell reads login files, not interactive ones

**Every** backend spawns two shells: an outer `-l` login shell that runs
the host's *profile* files (where `PATH` is assembled), which then
`exec`s an interactive shell with its **rc files suppressed**
(`bash --norc -i`, `zsh -f -i`, `unset ENV` for POSIX `sh`). On Windows
bash also gets `--noediting`: under ConPTY, readline redraws the line for
every typed character, which made a 317-character line take 5.8 s to type
instead of 0.16 s.

The interactive rc file is where Atuin, starship, fzf, and zoxide
install themselves, and a prompt-replacement or first-run picker there
reaches into the pane the harness is driving: an Atuin first-run prompt
swallowed the command line sent by
`level2_initialize_proxy_block_auto_detects_osc8_in_wezterm` until its
exit marker timed out. Consequences for test authors:

- The pane's `PATH` comes from the **login profile only**. A host that
  edits `PATH` in `~/.bashrc` will not see those entries in the pane.
  Pass an absolute path or an explicit `PATH` env pair for anything
  outside `/etc/profile`'s reach.
- The prompt is the shell's stock `PS1` (`bash-5.3$`, `host%`), not the
  developer's theme. Never grep a captured frame for a literal that the
  stock prompt contains.
- The *outer* shell still runs the login profile, so an rc file that a
  profile sources unconditionally still executes there — it just runs in
  a non-interactive shell that is replaced a moment later. Anything an
  rc file guards behind `$-` containing `i` (which is how prompt hooks
  and pickers guard themselves) never reaches the pane.
  `level2_tmux_pane_shell_skips_the_interactive_rc` holds this line.
- Terminal.app would put a third shell in front of both: a window made
  with `do script` first starts the profile's login shell, rc files
  included (1.5–2.5 s on a development Mac), and only then types the
  command into it. The harness avoids it by opening a transient
  `.terminal` settings file whose `CommandString` runs the invocation as
  the window's shell, so the profile's shell never starts.

The invocation is built once — `login_shell_script`, `login_shell_argv`,
and `login_shell_command_line` in `lib.rs` — so no backend can drift from
the policy. Backends differ only in how the words reach the pane: an argv
for WezTerm, Kitty, and tmux (which needs `-e` for environment, because a
variable set on the `tmux` *client* does not reach a session created
against an already-running server), a shell command line for Terminal.app.

### Sending input — pick the right channel

| Channel | Use it for |
|---------|-----------|
| `send_command_with_env(cmd, env)` | The normal case: run a command, optionally with env vars scoped to just that command. |
| `send_command_settled(&mut harness, cmd, env)` | The same line, when the test then reads the output: returns the settled frame once the pane has shown the line and the prompt is back, instead of sleeping a fixed `settle()` interval first. |
| `send_text(&[u8])` | Raw escape sequences / kitty keyboard-protocol bytes — anything that must reach the pane's stdin un-interpreted. |
| `TmuxHarness::send_key("C-space")` | Symbolic chord names routed through tmux's key-translation layer. Needed for chords containing bytes (NUL) that `Command::arg` rejects. tmux-only. |
| `KittyHarness::send_key("ctrl+c")` | A key press encoded by kitty's own key encoder for the program's current keyboard mode, as a physical press is once it reaches kitty. Never raises or focuses the window, so it works on an unfocused `KittyInstance`. The OS input layer is not involved: an OS-level event posted to an unfocused kitty (`CGEventPostToPid`) is dropped, so this is the closest a no-focus test gets to a keypress. |

### Capturing — `CapturedFrame`

`capture()` returns a `CapturedFrame { raw, plain }`:

- `raw` — pane text **including** ANSI/SGR/OSC sequences (when the
  backend can return them).
- `plain` — `raw` with escape sequences stripped via `strip_ansi`.

Assert styling/links on `raw`; assert visible text on `plain`.

## Default L2 backend: prefer `TmuxHarness`

**Pick `TmuxHarness` first.** It is fully headless, requires only `tmux`
on `$PATH`, and runs on any CI runner without a GUI. It covers the
common Level-2 capability surface (plain text, SGR, OSC8) and is the
only backend immune to the "which terminal am I running inside" gotcha
described below.

Reach for `WezTermHarness` or `KittyHarness` **only** when you need a
capability tmux cannot deliver: graphics protocols, inline images,
truecolor display nuances, Kitty keyboard-protocol bytes, or a
`pane_size()`/`pane_cols()` geometry query against a real emulator.
Tests that require those capabilities should document the dependency
inline. Use `AppleTerminalHarness` exclusively for graceful-degradation
checks on a deliberately low-capability terminal.

### The harness's own tmux server

Every harness session lives on a private tmux server,
`tmux -L biscuit-test-harness -f /dev/null`, never on the developer's
default one. It reads no `tmux.conf`, so a developer's host runs the same
tmux defaults CI does. A configuration that loads a plugin manager cost
2.1 s per server start (18 ms with none), and each test whose session was
the last one paid it again. A test that runs its own `tmux` command against
a harness session must build it with `tmux::tmux_command()`; a bare
`tmux display-message -t <session>` asks the default server, which has
no such session.

### WezTerm clients take turns

Every `WezTermHarness` operation is one short-lived `wezterm cli` process,
and the WezTerm GUI serves all of them on its main thread. While a client is
connected, the GUI also pushes it the render changes of every pane that is
producing output. Many clients at once therefore cost far more than the same
clients one after another: 16 parallel tests' clients took 13–40 s each, and
a `wezterm cli list` from outside the tests stalled with them. Tests then
failed with `WezTerm not available` or a 15 s spawn timeout. One at a time,
a client answers in 10–50 ms.

So the harness limits itself, across every process and worktree on the host:

- **Two clients per mux at a time, first come first served.** Before
  running a client, a process takes one of two lock files in the temporary
  directory, named after `WEZTERM_UNIX_SOCKET`. Two, not one, because about
  8 ms of a 12 ms client is process startup, which does not touch the mux.
  Waiters line up as timestamped files in a `-queue` directory beside the
  locks, and only the two oldest may take a lock: in random order the
  occasional 1–2 s wait pushed whichever test drew it past 5 s. Each waiter
  holds an OS lock on its own entry while it waits; an entry whose lock
  another process can take belongs to a process that died (a crash, a
  nextest timeout kill), and is removed. The OS drops a dead process's locks
  on every platform, so no pid or age check is involved.
- **No developer config.** Every client runs as `wezterm --skip-config`.
  The GUI exports `WEZTERM_CONFIG_FILE` into its panes, so without the flag a
  suite started from WezTerm evaluated the developer's whole `wezterm.lua` on
  every `spawn`.
- **One `list` probe per test.** `WezTermHarness::available()` reuses an
  answer from the same socket for 2 s, which covers a test's gate followed
  by `shared_or_spawn()`.
- **One stale-pane sweep per 30 s.** See *Defensive cleanup*.

A test that runs `wezterm cli` itself bypasses all of this; go through the
harness instead.

## Harness variants — when to use which

All four implement `TerminalHarness`. Choose by the capability you need
to verify and the tooling available on the host.

| Harness | Headless? | Capability profile | Best for | Cannot verify |
|---------|-----------|--------------------|----------|---------------|
| **`TmuxHarness`** | ✅ fully headless | Multiplexer; portable | Default Level-2 choice. Chords via `send_key`. Runs anywhere `tmux` is installed. | Kitty keyboard-protocol bytes (tmux strips them); graphics protocols; truecolor display nuances. |
| **`WezTermHarness`** | ⚠️ needs a running WezTerm | Full: SGR, OSC8, images, truecolor | SGR/OSC8/image/diagram rendering against a high-capability emulator. `pane_size()` geometry. | Anything when WezTerm isn't the host terminal (see *Environment prerequisites*). |
| **`KittyHarness`** | ⚠️ needs a running Kitty, or a private `KittyInstance` (macOS) | Full: SGR, OSC8, Kitty graphics protocol | Kitty graphics-protocol image tests; SGR/OSC8 cross-checks. `pane_cols()` geometry. `KittyInstance`: fixed window size and window screenshots. | Anything when not run inside / pointed at a Kitty session and no `KittyInstance` can launch. |
| **`AppleTerminalHarness`** | ❌ macOS GUI app | **Low**: no images, no OSC8, single underline only | Verifying `Prose` *graceful degradation* on a low-capability terminal. | Byte-level negative assertions — capture is plain-text only (`raw == plain`). |

Rules of thumb:

- **Verifying rendering works on a capable terminal?** Prefer
  `TmuxHarness` (most portable); reach for `WezTermHarness` /
  `KittyHarness` when you need images, true OSC8, or graphics-protocol
  bytes.
- **Verifying a feature *degrades* on a weak terminal?** Use
  `AppleTerminalHarness` with `.preserve_capabilities(true)` so `bt`
  runs its real detection instead of the force-color "everything
  supported" path.
- **Verifying chords / key handling?** `TmuxHarness::send_key` for
  portable chords; Level 3 (`cliclick` / `xdotool` / `win_input`) for
  true OS key injection.

### `SpawnVisibility` — background vs foreground

`WezTermHarness` and `KittyHarness` accept a `SpawnVisibility`. The
**default is `Background`** so a Level-2 run never interrupts a
developer working on the same machine.

| Visibility | WezTerm | Kitty | When to use |
|------------|---------|-------|-------------|
| `Background` *(default)* | Spawns into a dedicated workspace (`biscuit-bg`) — created but not on the active workspace. | Passes `--keep-focus` to `kitty @ launch` — the new window never steals focus. | Almost always. Any test that only sends bytes via the terminal's CLI. |
| `Foreground` | No workspace override; window appears on the active desktop. | No `--keep-focus`; standard launch. | **Only** Level-3 tests — OS keyboard injection can only target a window that is actually focused. Pair with `WezTermHarness::focus_spawned_pane()`. |

Select a non-default visibility with the builder:

```rust
use biscuit_test_harness::SpawnVisibility;
let harness = WezTermHarness::new().with_spawn_visibility(SpawnVisibility::Foreground);
```

`TmuxHarness` has no `SpawnVisibility` — tmux sessions are detached, so
visibility is irrelevant. `AppleTerminalHarness` always spawns behind
the developer's frontmost app (it opens the window with `open -g` and
restores focus if the spawn displaced it).

## Sharing a harness across tests — `SharedHarness<T>`

Spawning a real terminal costs 2–3 s. Test binaries that hold many
`#[serial]` tests against the same backend should share a single
harness via [`shared::SharedHarness`]. The helper wraps the
`Mutex<Option<T>>` + `libc::atexit` cleanup pattern so the harness's
`Drop` impl runs at process exit (Rust does not run `Drop` on `static`
values, which would otherwise leak the pane).

```rust,ignore
use biscuit_test_harness::shared::SharedHarness;
use biscuit_test_harness::wezterm::WezTermHarness;

static SHARED: SharedHarness<WezTermHarness> = SharedHarness::new();

fn run_in_pane() {
    let mut guard = SHARED.get_or_init(|| {
        let mut h = WezTermHarness::new();
        h.spawn_shell().expect("spawn_shell");
        h
    });
    let harness = guard.as_mut().expect("harness present");
    // ... drive the harness ...
}
```

## Defensive cleanup

The harness defensively removes stale resources before opening new
real-terminal sessions. WezTerm panes, tmux sessions, and Terminal.app
windows are tagged with the creating process id; later runs close only
tagged resources whose process is no longer alive, so active concurrent
test runs are left alone.

`cleanup_stale_terminal_harness_resources()` is available for explicit
suite setup or local maintenance. Backend spawns also call their own
cleanup path once per process; for WezTerm, only when no process has swept
the same mux in the last 30 s, because the sweep's `wezterm cli list` is the
heaviest client call. Untagged WezTerm panes come from harness versions that
predate tagging, and from a `spawn` client that timed out after the GUI had
already created the pane, so the harness never learned its id. The WezTerm
cleanup sweeps untagged panes in the
`biscuit-bg` workspace when that workspace grows past a conservative
limit, or when `BISCUIT_TEST_HARNESS_SWEEP_LEGACY_WEZTERM=1` is set.

### Apple Terminal: known gaps and invariants

Terminal.app is GUI-automated via `osascript` and is the most fragile
backend. Several issues bite anyone editing `apple_terminal.rs`:

1. **Window identity (title-independent registry).** Spawned windows get a
   custom title (`biscuit-test-terminal-<owner pid>-<pid>-<n>`), but it is not
   load-bearing:
   an interactive shell prompt can overwrite the window title, and identity
   must survive that. Every owned spawn records its window id in
   `${TMPDIR}/biscuit-test-terminal-registry.jsonl`; the reaper closes
   registry windows whose owner process is dead, regardless of title. The
   registry is pruned after each reaper run, and mutations that can race with
   a rewrite use a sidecar lock.
2. **The idle-shell predicate must match the real login shell.** The reaper
   guards every close with `looks_like_harness_window` (idle, default 80×24,
   empty/"Terminal"/harness-tag title, only login-shell processes). Two bugs
   made it match **nothing**, so leaked windows piled up unbounded: (a) it
   built its process allowlist from `detect_shell()` (which prefers `bash`)
   while Terminal windows actually run the user's login shell (`-zsh`); (b)
   `item 1 of (every window …)` + `processes of t` produces a reference chain
   that fails `as text` coercion with AppleScript error `-1700` on *every*
   window. The predicate now accepts any common login shell and uses a direct
   `first window whose id …` reference with a materialized process list.
3. **`do script` reuses the idle front window.** `do script "cmd"` with no
   target nondeterministically runs in the frontmost idle window instead of
   creating a new one. A self-spawning test (`level2_apple_terminal_harness_lifecycle`)
   could thereby capture and close the *shared* test window. **Fixed**:
   `spawn_shell` no longer uses `do script` to create a window. It opens a
   `.terminal` settings file named after the window tag with `open -g`, which
   always makes a new window, and finds that window by its settings-set name.
   The lifecycle test still skips when a shared broker window is present.
4. **`close` cannot destroy a window — it leaves an invisible husk.** On
   current macOS, `close … saving no` does not remove a Terminal.app window;
   it leaves a `visible false`, zero-tab **husk** that no further `close`
   removes (even the Drop path's polling-close just times out against it).
   Husks accumulate ~1 per spawn/kill cycle and eventually slow every
   full-window scan. The only reliable recovery is to **quit** the app — see
   the self-healing cleanup below.

Two **invariants** any spawn change must preserve: spawning must **never
steal foreground focus** (no `activate` / `System Events keystroke`), and
the harness must **never close a window it did not create** (identify the
spawned window by its own settings-set name, never by `id of front window`).

Every harness AppleScript runs through one long-lived `osascript` helper per
process (`osa_helper`), because each fresh `osascript` spends about 100 ms
loading Terminal.app's scripting dictionary; a call through the helper takes
10–20 ms. The helper exits when the test process does.

The spawn's settings file has two consequences to keep in mind:

- **It briefly adds a settings set.** Opening the file imports it into
  Terminal's profile list under the window tag. The spawn deletes it as
  soon as the window exists (the window falls back to the default
  settings), and the stale-window cleanup deletes any set whose owning
  process died first. No existing profile, and never the default, changes.
- **The command must name the shell.** Terminal counts a tab as idle only
  while its process carries the command's name, so the settings file runs
  `/bin/bash <launcher>`, not the launcher itself. A tab that reports
  `busy` raises a "terminate running processes?" sheet on close, which
  Terminal's own scripting cannot dismiss, and the reaper skips it.

#### Self-healing cleanup (sweep + quit-relaunch)

Mirroring the WezTerm sweep, cleanup self-heals when leaks pile up — no env
var required:

- **Sweep.** When the open-window count exceeds `LEGACY_WINDOW_LIMIT` (or
  `BISCUIT_TEST_HARNESS_SWEEP_LEGACY_APPLE=1` is set), every window is tested
  against the strict `looks_like_harness_window` predicate and matches are
  closed. This catches leaks the registry cannot see (macOS-restored windows
  with new ids, pre-registry leaks, leaks recorded under a different
  `$TMPDIR`).
- **Quit-relaunch (husk recovery).** Because `close` cannot remove invisible
  husks, when the window list has degenerated into **only** disposable
  windows — invisible husks plus idle harness-signature windows — past the
  same limit, cleanup quits Terminal.app (the one thing that clears husks)
  and lets it relaunch clean on the next spawn. It **refuses to quit** if any
  window looks like real work (visible, non-default, titled, or running a
  command), so a developer's window is never lost.

`LEGACY_WINDOW_LIMIT` is conservative because Terminal.app has no workspace
isolation (unlike WezTerm's quarantined `biscuit-bg` workspace); the narrow
predicate is what keeps the sweep and quit safe on a machine where someone
uses Terminal.app interactively.

#### macOS window-restoration mitigation

macOS "Reopen windows when reopening an app" can restore closed Terminal
windows on the next launch with **new** window ids and fresh login shells,
re-leaking them. To stop restoration globally:

```bash
defaults write com.apple.Terminal NSQuitAlwaysKeepsWindows -bool false
```

The harness does **not** mutate the developer's defaults. See
`.claude/skills/rust-testing/apple-terminal-harness-pitfalls.md`.

## Environment prerequisites

`available()` gates every harness. It returns `false` cleanly when the
required tooling is missing — the test then skips rather than fails.

| Harness | `available()` requires |
|---------|------------------------|
| `TmuxHarness` | `tmux` on `$PATH`. **Nothing else** — fully self-contained. |
| `WezTermHarness` | `wezterm` on `$PATH`, `WEZTERM_UNIX_SOCKET` set, **and** `wezterm cli list` answering within 5 s. A later answer (a busy or hung GUI) counts as available only when `BISCUIT_TEST_REQUIRED_BACKENDS` lists `wezterm`, where "unavailable" would fail the test anyway. |
| `KittyHarness` | `kitty` on `$PATH` **and** `KITTY_LISTEN_ON` set. |
| `KittyInstance::can_launch()` | macOS, with `kitty`, `open`, and `screencapture` on `$PATH`, in the logged-in GUI (`Aqua`) session; `false` over SSH. |
| `AppleTerminalHarness` | macOS, `CI != 1`, and `osascript` can address Terminal.app. |
| `cliclick` (Level 3, macOS) | `cliclick` on `$PATH`. Gate *additionally* on `cliclick::accessibility_trusted()` — cliclick can be installed yet have every event dropped by the WindowServer when the runner lacks macOS Accessibility trust. |
| `xdotool` (Level 3, Linux) | Linux, `xdotool` on `$PATH`, **and** `DISPLAY` set. Wayland has no reachable XTEST equivalent, so a Wayland session reports unavailable and skips. |
| `win_input` (Level 3, Windows) | Windows and a working `powershell`. |
| `XvfbKitty::can_launch()` (Level 3, Linux) | `Xvfb` and `kitty` on `$PATH` (Debian/Ubuntu packages `xvfb`, `kitty`). No `DISPLAY`, window manager, or `xdotool` needed. |

### The "which terminal am I running inside" gotcha

`WEZTERM_UNIX_SOCKET` and `KITTY_LISTEN_ON` are exported **automatically
only to processes launched inside that terminal**. This is symmetric:

- Run `cargo test` from a **WezTerm** window → WezTerm tests run, Kitty
  tests skip.
- Run it from a **Kitty** window (with remote control enabled) → Kitty
  tests run, WezTerm tests skip.

A skipped Kitty/WezTerm test is therefore usually *not* a defect — it
means that terminal wasn't the host. `TmuxHarness` is the only harness
immune to this, which is why it's the most portable Level-2 choice.

### Exercising the *other* terminal — cold-start recipes

To run a harness for a terminal you are **not** currently inside, launch
that terminal yourself with an explicit control socket, then export the
matching env var before `cargo test`.

**WezTerm** (its mux server persists independently of any GUI window):

```bash
export WEZTERM_UNIX_SOCKET="$(ls "$HOME/.local/share/wezterm/gui-sock-"* | head -1)"
cargo test -p biscuit-terminal-cli --features terminal-tests --test level2 level2_prose_styling::
```

**Kitty** (no daemon — you must start an instance with remote control):

```bash
# `--start-as=minimized` keeps the bootstrap window out of the way.
kitty -o allow_remote_control=yes --listen-on unix:/tmp/kitty-l2 --start-as=minimized &
sleep 2
KITTY_LISTEN_ON=unix:/tmp/kitty-l2 cargo test -p biscuit-terminal-cli --features terminal-tests --test level2 level2_prose_styling::
```

Once the instance exists, the harness's `SpawnVisibility::Background`
(`--keep-focus`) handles the *per-test* windows — the bootstrap step
above only brings the terminal itself into existence.

### A private Kitty per test (`KittyInstance`, macOS)

A test that needs a known window size, or proof of what Kitty actually
*drew*, can start its own Kitty instead of using the host's:

```rust
use biscuit_test_harness::kitty::KittyInstance;

require_level!(Level::L2, KittyInstance::can_launch(), Backend::Kitty);
let kitty = KittyInstance::launch(100, 32)?; // columns x lines, exact
let mut pane = kitty.harness();              // rc-suppressed login shell
// ... send_text / capture / capture_extent("all") ...
kitty.screenshot(&png_path)?;                // `screencapture -l`, no focus
```

- It is started with `open -g -n -a kitty --config NONE -o
  allow_remote_control=socket-only --listen-on unix:/tmp/biscuit-kitty-<pid>-…`
  and never takes focus. Its window is **visible but unfocused**: a
  `--start-as=hidden` window is never drawn, so its screenshot is black.
- `--config NONE`: black background, no padding, no host `kitty.conf`. The
  screenshot's pixels are Kitty's device pixels (the grid is `columns x
  cell width`, centered between 1 px side borders and flush with the bottom
  one). A pane shell can learn the cell size with `CSI 16 t`.
- `open` passes the test's environment to the pane, including the host
  terminal's `TERM_PROGRAM`; unset it where a program detects its terminal.
- `Drop` quits the instance (`confirm_os_window_close=0`, so no "Quit
  kitty?" window); the next launch quits any instance whose test process died.
- `get-text` returns a soft-wrapped line whole (`--add-wrap-markers` does not
  split it), so split long lines at the window width to get screen rows.
- `screencapture` needs the Screen Recording permission for the terminal
  running the tests; without it the capture has no window contents. Check it
  with `biscuit_test_harness::screen_capture_permitted()` and fold it into
  the `require_level!` availability of any test that asserts pixels, so the
  host skips visibly (or fails under `BISCUIT_TEST_REQUIRED_BACKENDS=kitty`)
  instead of passing on text alone.
- Kitty does not render a window that another window covers (it saves energy
  on occluded macOS windows), and `screencapture -l` then returns an empty
  window even with the permission granted. A later instance can cover an
  earlier one, so launch and screenshot one before the next. Tell an empty capture
  (nothing drawn anywhere, not even text Kitty holds) from a wrong one: the
  first proves nothing and must be a visible skip or failure, never a pass;
  the second is a failure. `worktree/cli/tests/level2_graph_in_kitty.rs`
  (`graph_drawn_or_skip!`) shows both.

## Level 3 — OS keyboard injection

Unlike `send_text` (which writes bytes straight to the pane's stdin and
bypasses the terminal's input encoder), a Level-3 injector emits OS-level
key presses that the *terminal itself* must encode and forward — the only
way to verify "what bytes does the terminal emit when the user presses
Ctrl+C?". There is one module per platform; each exposes its own
`available()` and skips cleanly off its platform.

| Module | Platform | Mechanism |
|--------|----------|-----------|
| [`cliclick`](src/cliclick.rs) | macOS | The `cliclick` Homebrew utility (`CGEventCreateKeyboardEvent`), plus `osascript` / System Events for the cases cliclick cannot express. |
| [`xdotool`](src/xdotool.rs) | Linux / X11 | `xdotool key` via the X11 **XTEST** extension — the same server input pipeline a physical keyboard uses. |
| [`win_input`](src/win_input.rs) | Windows | A PowerShell driver over `SendKeys.SendWait` (`keybd_event`/`SendInput`). |
| [`xvfb`](src/xvfb.rs) | Linux | XTEST through the `x11rb` crate, on a private `Xvfb` display with its own kitty window. Never touches the user's desktop. |

`cliclick`, `xdotool`, and `win_input` press keys on the user's own
desktop, so the target window must be raised and focused there. `xvfb`
does the same on a display nothing shows, which is the only way here to
press a real key without taking the user's focus.

### `cliclick` (macOS)

Free functions: `available`, `accessibility_trusted`, `key_down`,
`key_up`, `press`, `hold_modifier`, `type_text`, `move_to`, `click_at`,
`click_then_keys`, `click_then_text`, `click_then_move`,
`click_then_press`, `click_then_ctrl_chord`, `click_then_alt_chord`,
`system_events_key_down` / `_up`, `activate_app`,
`activate_process_window`, `process_id_for_window`.

`available()` only proves the binary is on `$PATH`. Fold
`accessibility_trusted()` into the gate as well: without macOS
Accessibility trust the WindowServer silently drops every injected event,
which would red-fail as though the *product* were broken.

Modified chords (`click_then_ctrl_chord`, `click_then_alt_chord`) route
through System Events rather than cliclick — cliclick cannot carry a
modifier flag on the same event as a letter, so the flag races the letter
and the terminal intermittently receives the unmodified character.

### `xdotool` (Linux / X11)

Free functions: `available`, `window_id_for_title`, `activate_window`,
`chord`, `focus_then_ctrl_chord`.

`available()` requires the binary **and** a live `DISPLAY`; Wayland
sessions report unavailable and skip.

`--window` is deliberately never passed: it switches `xdotool` from XTEST
to `XSendEvent`, whose events carry the `send_event` flag that terminals
ignore as untrusted input. That would inject nothing and then fail as
though the product were broken. Focus the window first, inject globally.

### `xvfb` (Linux, private display)

Types: `XvfbDisplay` (`start`, `name`), `XvfbKitty` (`can_launch`,
`launch`, `harness`, `press_ctrl`, `press_shift`, `press_key`,
`press_escape`), and `Key` (`Space`, `Enter`, `Escape`, `Down`).

```rust
use biscuit_test_harness::xvfb::{Key, XvfbKitty};

let kitty = XvfbKitty::launch(160, 50)?;   // own Xvfb, own kitty window
let mut pane = kitty.harness();            // a KittyHarness: type, capture
pane.send_command_with_env("sleep 60", &[])?;
kitty.press_ctrl('c')?;                    // XTEST Ctrl+C on that display
kitty.press_shift('a')?;                   // XTEST Shift+A, which types `A`
kitty.press_key(Key::Down)?;               // XTEST Down
kitty.press_escape()?;                     // XTEST Escape
```

`launch` starts `Xvfb -displayfd` (a free display number, local socket
only) and kitty with `--config NONE` and a private remote-control
socket. Each press moves X input focus to kitty *on the private
display* with `SetInputFocus`, confirms it with `GetInputFocus`, then
sends XTEST press and release events. No window manager runs there, and
none is needed. The events enter the X server where a physical keyboard's
do, so kitty encodes the key itself. Both processes are started with
`PR_SET_PDEATHSIG`, so a test killed before `Drop` leaves nothing behind.

Nothing on the user's desktop changes, so these tests can run unattended.
macOS and Windows have no equivalent: macOS routes key events only to the
key window of the one login session, and Windows `SendInput` reaches only
the input desktop, which is the one the user sees.

### `win_input` (Windows)

Free functions: `available`, `focus_then_ctrl_chord`.

`GenerateConsoleCtrlEvent` is *not* Level 3 — it posts a console-control
notification downstream of both the keyboard and the terminal's encoder.
It remains useful as the lower-level diagnostic that isolates the signal
path when a Level-3 test fails.

`focus_then_ctrl_chord` taps ALT immediately before `SetForegroundWindow`
because Windows refuses foreground activation from a process that does
not already own it; without the tap, activation is silently downgraded to
a flashing taskbar button and the chord lands in the user's real window.

### Level-3 practices

- The spawned window must be **focused** — use
  `SpawnVisibility::Foreground` and `focus_spawned_pane()`. `xvfb` is the
  exception: it focuses its own window on its own display.
- Window selection is by **unique** title match on all three platforms.
  Zero or several matches is an error rather than a first-match guess:
  injecting Ctrl+C into the wrong window looks identical to a broken
  product.
- Focus is a shared global resource. Gate every Level-3 test with
  `require_level!(Level::L3, …)`, which skips unless `RUN_LEVEL3=1`; `just
  test-l3` sets it. Run the tier one test at a time (`just test-l3` passes
  `-j 1` to nextest) so parallel windows don't steal focus mid-injection.
- **Bare-modifier press** events are structurally unreliable on macOS via
  `cliclick`. *Chord* injection (`Ctrl+R`) works reliably; bare modifiers
  need a Level-2 raw-kitty-bytes test instead.

## Utilities

Re-exported from the crate root:

| Item | Purpose |
|------|---------|
| `CapturedFrame` | `raw` + `plain` capture result. |
| `SpawnVisibility` | `Background` (default) / `Foreground`. |
| `strip_ansi(&str)` | Remove CSI/OSC/SGR/charset-designation escapes (ECMA-48 §5.4 aware). |
| `skip_with_reason(&str)` | Print `skipping: requires <X>` to stderr; returns `true`. |
| `shell_quote(&str)` / `shell_path(&Path)` | One single-quoted pane-shell word. `shell_path` also spells a Windows path with `/`, which Cygwin bash needs to run it as a command. |
| `cleanup_stale_terminal_harness_resources()` | Best-effort cleanup for tagged stale WezTerm, tmux, and Terminal.app resources. |
| `detect_shell()` | Pick a POSIX shell (`bash` → `sh` → `$SHELL`). |
| `cargo_bin_dir(name)` | Locate the directory of a built cargo binary, for `PATH` augmentation. |
| `apply_color_forcing_env(&mut Command)` | Set `FORCE_COLOR`/`CLICOLOR_FORCE`/`TERM`/`COLORTERM`, clear `NO_COLOR`. |
| `wait_for_prompt(&mut harness)` | Poll `capture()` until a shell prompt (`$`/`#`/`%`) appears (5 s cap). |
| `capture_settled(&mut harness)` | Poll `capture()` until two consecutive frames match and end at a prompt (20 s cap). Call it only once the command is known to have reached the pane. |
| `run_to_sentinel(&mut harness, cmd, env, sentinel, timeout)` | Run `cmd`, print `sentinel` on its own row, and return a settled capture showing it. Completion is read from a temp file the line touches, not by polling captures, so parallel tests do not queue behind each other's terminal clients. |
| `CLEAR_SCREEN` | A command that clears screen and scrollback with the `printf` builtin; prefix it to a command (`{CLEAR_SCREEN}; md …`) instead of running `clear` as a round trip of its own. |
| `send_command_settled(&mut harness, cmd, env)` | Type a command as `send_command_with_env` does, wait until the frame changes, then `capture_settled`. |
| `run_with_timeout` / `run_with_stdin_timeout` | Run a `Command` with a wall-clock timeout and pipe-deadlock-safe draining. |
| `SPAWN_TIMEOUT`, `SEND_TIMEOUT`, `CAPTURE_TIMEOUT`, `QUERY_TIMEOUT`, `CLEANUP_TIMEOUT` | Default timeout constants. |

## Skip-clean contract

Every Level-2/3 test **must** check `available()` first and early-return
via `skip_with_reason` when it returns `false`. No `#[ignore]` markers.
On GitHub-hosted CI runners — which lack WezTerm and Kitty, and offer no
focusable window for a Level-3 injector to target — the tests print
`skipping: requires <X>` and exit `ok`, keeping CI green
while still acting as a local regression net. (Level-2 tests are not a
PR gate; that would need a self-hosted runner with the emulators
installed.)

## Concurrency

Real-terminal tests share global OS resources (focus, terminal window
lists). Serialize them with `serial_test` — e.g.
`#[serial(level2_terminal)]` — so two harnesses don't race on window
indices or focus. `AppleTerminalHarness` in particular **requires**
serialization: Terminal.app exposes a single global AppleScript state.
