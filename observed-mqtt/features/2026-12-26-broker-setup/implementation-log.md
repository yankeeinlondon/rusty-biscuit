---
kind: log
spec: observed-mqtt/features/2026-12-26-broker-setup/spec.md
plan: observed-mqtt/features/2026-12-26-broker-setup/plan.md
implemented-by: claude/opus
started-phase: 1
source_files_during_phase_1:
    - Cargo.lock
    - biscuit-tui/lib/Cargo.toml
    - biscuit-tui/lib/src/components/mod.rs
    - biscuit-tui/lib/src/components/text_input.rs
    - biscuit-tui/lib/src/core/standalone/loop_driver.rs
    - biscuit-tui/lib/src/core/standalone/mod.rs
    - biscuit-tui/lib/src/prelude.rs
    - biscuit-tui/lib/tests/public_api_names.rs
    - observed-mqtt/cli/schemas/types.yaml
    - observed-mqtt/daemon/src/main.rs
    - observed-mqtt/daemon/tests/l1/check_command.rs
    - observed-mqtt/lib/Cargo.toml
    - observed-mqtt/lib/src/broker/mod.rs
    - observed-mqtt/lib/src/config.rs
    - observed-mqtt/lib/src/config_edit/document.rs
    - observed-mqtt/lib/src/config_edit/mod.rs
    - observed-mqtt/lib/src/config_edit/source.rs
    - observed-mqtt/lib/src/error.rs
    - observed-mqtt/lib/src/helper.rs
    - observed-mqtt/lib/src/ipc/unix.rs
    - observed-mqtt/lib/src/lib.rs
    - observed-mqtt/lib/src/private_dir.rs
    - observed-mqtt/lib/src/probe.rs
    - observed-mqtt/lib/src/profile.rs
    - observed-mqtt/lib/src/query/connections.rs
    - observed-mqtt/lib/src/secret.rs
    - observed-mqtt/lib/src/secrets.rs
    - observed-mqtt/lib/src/tls.rs
    - observed-mqtt/lib/tests/bin/fake_helper/main.rs
    - observed-mqtt/lib/tests/common/private_temp.rs
    - observed-mqtt/lib/tests/l1-engine/common.rs
    - observed-mqtt/lib/tests/l1-engine/lifecycle.rs
    - observed-mqtt/lib/tests/l1-engine/transports.rs
    - observed-mqtt/lib/tests/l1/config_editing.rs
    - observed-mqtt/lib/tests/l1/config_loading.rs
    - observed-mqtt/lib/tests/l1/main.rs
    - observed-mqtt/lib/tests/l1/probe_exchange.rs
    - observed-mqtt/lib/tests/l1/probe_messages.rs
    - observed-mqtt/lib/tests/l1/results.rs
docs_updated_during_phase_1:
    - biscuit-tui/docs/components/text_input.md
    - docs/dependencies.md
    - observed-mqtt/docs/configuration.md
    - observed-mqtt/docs/dependencies.md
    - observed-mqtt/docs/security.md
    - observed-mqtt/docs/troubleshooting.md
docs_created_during_phase_1: []
skills_files_updated_during_phase_1:
    - .claude/skills/biscuit-tui/SKILL.md
    - .claude/skills/observed-mqtt/SKILL.md
    - .claude/skills/os/macos.md
    - .claude/skills/os/windows.md
packages:
    - biscuit-tui
    - observed-mqtt
    - observed-mqtt-cli
    - observed-mqtt-daemon
decisions-for-review:
    - |-
        **A group that belongs to one user does not count as "other users".** The plan says to
        refuse files and directories that other users can write to. On many Linux systems every
        new file can be written by a group that has the same number as the user and only that
        user as a member. The editor accepts such a group.

        - Alternative: refuse any group access. Simpler and stricter, but setup would then fail on
          an ordinary Debian or Ubuntu account until the user changes the permissions.
        - Risk: if an administrator added another person to that group, that person can change the
          configuration. The password directory is not affected; it admits the owner alone.
        - To undo: one function in `private_dir.rs` and one paragraph of `configuration.md`.
    - |-
        **An unsafe location is refused, with no way to override it.** Following the plan, an edit
        stops when another account could rename a directory above the configuration. This happened
        in practice: on the Windows test machine a sandbox tool lets its own accounts change the
        temporary directory, so a configuration there cannot be edited.

        - Alternative: warn and continue. Friendlier, but a password could then be written to a
          place that another account controls.
        - To undo: the check of the parent directories in `private_dir.rs`, and its tests.
    - |-
        **Setup refuses to add a password when `secrets/.gitignore` exists without a `*` line.** The
        plan says to create that file before the first password, and not what to do when someone
        changed it. The error names the file and the missing line.

        - Alternative: add the line silently, which changes a file that the user edited on purpose.
        - Alternative: ignore it, which risks committing passwords.
        - To undo: one check in `secrets.rs`, one error reason, and one test.
    - |-
        **A masked text field returns an empty string from its ordinary `value()` method.** The plan
        asks for a separate function that returns the secret, which exists. For the ordinary
        method the choice was open.

        - Alternative: return the secret there too. Forms would need no change, but any code that
          prints or stores the value of a field would leak it, and the copy is never cleared from
          memory.
        - To undo: one line and one test, but callers could by then rely on it.
    - |-
        **`mqttd check` judges a password file only by its own permissions.** It warns when the
        permissions let other users read the file, even if a private directory above it makes that
        impossible. The result is a warning too many now and then, never one too few. The exit
        code stays 0.

        - Alternative: evaluate every parent directory. More exact, but much more code, and still
          not certain on network drives.
        - To undo: `others_can_read` in `private_dir.rs`.
    - |-
        **Paths are compared after the operating system resolved them, without the type that the
        plan names.** The plan asks for `PathIdentity::to_path_buf`, which does not exist. The
        resolved paths already have one spelling per place, so the extra type would add nothing.
        The next phase derives an identifier from these paths, so it is affected.

        - Alternative: add the missing method to `biscuit-file`. A change to another package for no
          difference in behavior.
        - To undo: the two accessors `EditSnapshot::target()` and `base()`.
message-to-agent: |-
    For the agent of Phase 2 (local protocol and dynamic sessions).

    - Read the configuration for a reload with `config_edit::LockedConfig::read(path)`. It works
      for read-only mounts, where no lock can be taken. `snapshot().config()`, `bytes()`,
      `target()` and `base()` give what you need. Build the identity digest from the length-
      delimited `target()` and `base()`; `PathIdentity::to_path_buf` from the plan does not exist.
    - Keep the lock while you apply a snapshot only if you must: other writers give up after five
      seconds with `mqtt.path.unsafe` (`Locked`).
    - `Profile.enabled` is loaded, edited and documented, but the engine still connects a disabled
      profile. `observed-mqtt/docs/configuration.md` marks this **Planned**; remove the marker.
    - An engine with zero profiles starts, answers and stops (`a_service_without_brokers_runs_and_answers`).
      `page_connections` had to be fixed for it, so look for other code that expects a first profile.
    - `[control]` still loads. When you remove it, `control_tokens` and its call in `Config::check_files` go too.
    - `Config` implements `PartialEq`; an edit that yields an equal one writes nothing.
    - Call `Saved.obsolete.discard()` only after the daemon confirmed the new settings.
    - `ErrorDetail::Path` and `ErrorDetail::Probe` are typed. New codes go into `error.rs`,
      `lib/tests/l1/results.rs`, `cli/schemas/types.yaml`, and the docs.
    - Tests that edit a configuration need `private_temp()`, not `tempfile::tempdir()`.
    - For macOS, `just cross-check --os macos` can hang on a dead connection; the `os` skill has the
      command that works. The WSL machine has little free disk space (13 GB at last look).
---

# Implementation Log for 2026-12-26-broker-setup (5 phases)

## Phase 1

Started from commit `22abb4c86`. The working tree already held unrelated edits
to `Cargo.lock`, `docs/kache-strategy.md`, and `scripts/*sweep*`; this phase
leaves them alone.

### Configuration editor

- `config_edit` (three files), `secrets.rs` and `tls.rs` are new; `config.rs`, `secret.rs`, and
  `private_dir.rs` were extended. `Config::load`, a save, and `mqttd check` use one decoder and
  one check of the credential files.
- `plaintext_url` records the address for which a login without encryption was accepted. It is
  optional for files written by hand.
- Faults are injected at three points inside `commit_with`: after the checks, after the new file
  is written under another name, and after the replacement.

### Masked input

- `BISCUIT_TUI_TRACE_KEYS` would have written every typed key to a log. Components now say whether
  they are sensitive, and the runner leaves their keys out.

### Trial contract

- `probe.rs` holds the messages, `helper.rs` finds and supervises the program. `mqttd probe` itself
  belongs to Phase 3. The tests use a small stand-in program, `observed-mqtt-fake-helper`, which
  is always built with the library's binaries and never installed.

### Defects found on the way

| Found by | Defect | Resolution |
| --- | --- | --- |
| New editor test | A file deleted during an edit was reported as unusable, not as stale | Compared before the permission checks |
| New editor test | The first broker added to `profiles = []` went below `[storage]` | Inserted where the list was |
| Probe matrix | serde_json appends a line and column to its messages, which hid the rule that was broken | Removed before classifying |
| Windows | The program that creates the lock file kept others from opening it, so they failed instead of waiting | Opened for sharing |
| Zero-profile test | `mqtt connections` failed with a cursor error without any profile (existed before) | Returns an empty page |
| macOS | `a_peer_that_is_not_the_expected_user_is_disconnected` asked who the peer of a closed connection was, which macOS cannot answer (existed before) | The test keeps the connection open |

### Departures from the plan

- `PathIdentity::to_path_buf` does not exist; the resolved paths are used directly.
- Rule 3 names a hard link for creating a new file on Unix. The editor uses `renameat2` or its
  equivalent without replacement, and a hard link only where that is not supported.

### Verification

| Scope | Result |
| --- | --- |
| `just test` in `observed-mqtt/`, Linux | 502 passed, 12 skipped (the container tests need an engine) |
| `just test-l2` in `observed-mqtt/` | 12 passed |
| `just test`, `just test-l2` in `biscuit-tui/` | 1025 and 19 passed |
| `just lint` in both areas, with `deps-check` | clean |
| Doc tests of `observed-mqtt` | 3 passed |
| `just check-tier-coverage observed-mqtt biscuit-tui` | nothing stranded. The run over all areas did not finish in 250 s and was not repeated |
| `cargo check --all-targets` of `claudine-cli` and `biscuit-icon-cli`, which use `biscuit-tui` | clean |
| Windows, `just cross-check` | 288 + 36 + 106 + 49 + 616 + 394 passed after three rounds for `observed-mqtt` |
| WSL2, `just cross-check` | 302 + 38 + 113 + 49 + 612 + 413 passed after two rounds |
| macOS, tests run directly in the synced clone | 1545 passed after two rounds |

The numbers per OS are in the order `observed-mqtt`, `-daemon`, `-cli`, `-mcp`, `biscuit-tui`,
`biscuit-tui-cli`. No test took five seconds or longer.

The last change to `ipc/unix.rs` (test only) ran on Linux and macOS, not again on WSL2. The change
to `private_dir.rs` for Windows is inside `cfg(windows)`.

`just cross-check --os macos` lost its connection twice without noticing, so the tests ran over a
connection with keep-alives. The WSL machine ran out of disk space; clearing the incremental build
cache of this worktree's own clone (13 GB) was enough.
