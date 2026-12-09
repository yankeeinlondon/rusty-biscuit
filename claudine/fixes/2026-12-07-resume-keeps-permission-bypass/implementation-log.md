---
spec: /home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/fixes/2026-12-07-resume-keeps-permission-bypass/spec.md
plan: claudine/fixes/2026-12-07-resume-keeps-permission-bypass/plan.md
implemented-by: claude/opus
started-phase: "1"
source_files_during_phase_1: []
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
packages: []
message-to-agent: |-
    Phase 1 recorded the baseline only and changed no source; see "## Phase 1" in this log for the exact argv and event traces to reverse.
    Facts worth knowing before Phase 2/3:
    - A frontmatter `timeout:` fires on the watchdog poll interval (default 5 s, `CLAUDINE_WATCHDOG_INTERVAL`), so a `timeout: 3s` fixture takes about 5 s. For fast L1 tests, shorten that interval or use an authored error instead of a timeout as the re-entry trigger.
    - The resumed Claude argv also drops `--model` and `--append-system-prompt-file` (not just the bypass), with or without `yolo`.
    - The Claude zero-exit overload already reaches `failure` as transient `agent/exited` with `detail.reason = agent_failure` and exit 1 without a handler. An assistant frame with `error` but no `message.content` is dropped by the early `return` in the Claude parser's assistant handler, before `error` is read.
    - The working tree still holds the uncommitted results of 2026-12-06-one-state-passing-rule; treat them as the starting tree.
---

# Implementation Log for 2026-12-07-resume-keeps-permission-bypass (4 phases)

## Phase 1

Phase 1 changes no source. It records the starting behavior that Phases 2–4
repair, so each later regression test can be compared with it.

### Starting tree

- `HEAD` is `cc41d265e` (Phase 6 close of `2026-12-06-one-state-passing-rule`).
  The working tree also holds that fix's uncommitted results (about 85
  modified or untracked paths under `claudine/`, `.claude/skills/`, and the
  fix's own review files). Per the plan's "Refreshed on 2026-12-08" note,
  that fix's result is the starting tree, so the probes ran against it as is.
- Binary: `cargo build -p claudine-cli --features test-fixtures --color=never`
  from the worktree root, giving `target/debug/claudine` (`claudine 0.1.0`).
- Installed provider CLIs on this host (recorded for Phase 4; not used by the
  probes): Claude Code `2.1.340`, `codex-cli 0.174.0`.

### How the probes ran

Each probe used an isolated scratch root under `/tmp/rkpb-probe/<probe>/`
with its own `HOME` (seeded `~/.claudine/config.yaml` and `~/.darkmatter.yaml`
as `{}`, the same seed `CliProcessFixture::seed_user_config` writes), a `bin/`
directory holding a `/bin/sh` `claude` stub, and the environment the L1 spawn
contract sets (`env -i`, `PATH=<bin>:/usr/bin:/bin`, `NO_COLOR=1`,
`PLAYA_DRY_RUN=1`, `CLAUDINE_RENDEZVOUS_REPORT=false`). The stub follows the
`launch_recorder` pattern from `claudine/cli/tests/common/launch_recorder.rs`
(used by `lifecycle_traces.rs`): it claims launch `n` with an atomic `mkdir`,
writes its argv and stdin, then runs per-launch behavior. Every launch emits
`{"type":"system","subtype":"init","session_id":"session-1","model":"claude-test"}`
first. The reproduction inputs were copied from `./reproduction/` into each
scratch `cwd`; only the copies were edited. No real provider was launched.

Observation: a frontmatter `timeout: 3s` fired at **5 s**
(`wall-clock budget exceeded after 5s`). The wall-clock rule is checked on the
watchdog's poll interval, `TimeoutConfig::interval`, which defaults to 5 s
(`claudine/cli/src/commands/wrap/exec/timeouts.rs`) and is read from
`CLAUDINE_WATCHDOG_INTERVAL`. Phase 3 tests that use a timeout as the re-entry
trigger should shorten that interval or use another trigger.

### Probe 1 — two-attempt argv (Defect 1)

Input: `resume.md` with `timeout: 30s` shortened to `3s`. Launch 0 emits init
then `exec sleep 60` (killed by the wall-clock budget); launch 1 emits init and
a success result, exit 0. Command: `claudine compose resume.md --yolo`.

| Launch | Recorded argv |
| --- | --- |
| 0 (fresh) | `--dangerously-skip-permissions --print --model haiku --append-system-prompt-file /tmp/.tmpXXXX --print --verbose --output-format stream-json` |
| 1 (resume) | `-r session-1 --print --verbose --output-format stream-json` |

Lost on resume: `--dangerously-skip-permissions`, `--model haiku`, and
`--append-system-prompt-file <file>`. Carried: only the
`carried_injections` allowlist in `claudine/cli/src/commands/wrap/resume.rs`
(`--json`, `--verbose`, `--print-logs`, `--approve`, `--no-approve`,
`--output-format`, `--format`, `--output-last-message`, `--log-level`,
`--mode`), which holds no permission flag. Events: `failure` fired with
`err.code = session/timed-out/wall-clock`, `err.disposition = transient`;
`resume` was admitted ("resuming session (attempt 2)"); the resumed launch
reported success; exit `0`.

Variants, same stub:

- `yolo: true` in frontmatter with no `--yolo` flag: identical argv to the
  table above (bypass applied on launch 0, dropped on launch 1), exit `0`.
- Ordinary permissions (`yolo: true` removed, no `--yolo`): launch 0 is
  `--print --model haiku --append-system-prompt-file <file> --print --verbose --output-format stream-json`,
  launch 1 is the same `-r session-1 --print --verbose --output-format stream-json`.
  So model and appended system prompt are dropped on resume regardless of
  permissions, and an ordinary launch does resume with ordinary permissions.

### Probe 2 — wall-clock timeout inside a sequence (Defect 3)

Input: `sequence.yaml` plus `task.md` with `timeout: 25s` shortened to `3s`;
every launch emits init then hangs. Command:
`claudine sequence sequence.yaml --yolo`. One launch (argv identical in shape
to Probe 1's launch 0). Output:

```text
ℹ task failure: code=session/timed-out/wall-clock disposition=transient
⤫ step 1/1 failed
■ Error: Agent Exited Unsuccessfully (agent/exited)
┃ The prompt `…/task.md` in step 1 (`agent-task`) ran, but the agent exited unsuccessfully.
┃ Its exit code was 1.
ℹ sequence failure: code=agent/exited disposition=correctable cause=
```

Exit `1`. The historical capture's `timeout.wall_clock` / `composition.failed`
are now `session/timed-out/wall-clock` / `agent/exited`; `err.cause.code` at
the sequence is empty, so the timeout occurrence is lost at the task boundary.

### Probe 3 — Claude terminal overload at exit 0 (Rule 10)

Input: a scratch `overload.md` (`agent: claude`, `yolo: true`) whose `failure`
handler logs `err.code`, `err.disposition`, and `err.detail` and then
`resume: "continue"`. Launch 0 emits init, then
`{"type":"assistant","error":"overloaded","message":{"content":[{"type":"text","text":"API Error: 529 {…overloaded_error…}"}]},"session_id":"session-1"}`
and a terminal `{"type":"result","subtype":"success","is_error":true,"result":"API Error: 529 {…}"}`,
and exits **0**. Launch 1 succeeds.

| Shape of launch 0 | `err.code` | `err.disposition` | `err.detail` |
| --- | --- | --- | --- |
| `assistant.error=overloaded` with content, plus `result.is_error=true` | `agent/exited` | `transient` | `reason: agent_failure` (plus `provider`, `model`, `session_id`, `exit_code: 0`, `provider_message`) |
| `result.is_error=true` with `API Error: 529 …` text only | `agent/exited` | `transient` | `{provider, model, session_id, exit_code: 0, provider_message: "API Error: 529 …", reason: agent_failure}` |
| `assistant.error=overloaded` with **no** content, plus bare `result.is_error=true` | `agent/exited` | `transient` | `{provider, model, session_id, exit_code: 0, reason: agent_failure}` |

In all three the semantic failure is already routed at exit 0, `failure` runs,
and `resume` relaunches with the same lossy argv as Probe 1 (`-r session-1
--print --verbose --output-format stream-json`). The overload is never
classified as `system/network/error-response` with
`reason: provider_overloaded`; it is the generic `agent/exited`. The
assistant frame without `message.content` is dropped before its `error` field
is read (the early `return` in the Claude parser's assistant handler), so only
the terminal result marks the failure.

Without a `failure` handler (`agent: claude`, no lifecycle), the same zero-exit
overload ends the run with one launch, `agent/exited` reported, and exit `1`.

### Baseline versus expected, for later phases

| Behavior | Baseline | Target |
| --- | --- | --- |
| Resumed Claude argv under bypass | no `--dangerously-skip-permissions`, no `--model`, no `--append-system-prompt-file` | permission, model, and (Rule 4) system-prompt settings replayed |
| Sequence `err.cause.code` after task timeout | empty | `session/timed-out/wall-clock`, outer code still `agent/exited` |
| Claude zero-exit overload | `agent/exited`, `reason: agent_failure`, transient | `system/network/error-response`, `reason: provider_overloaded`, transient |
| `resume` pacing | no `delay`/`backoff` | shared validated `delay`/`backoff` |

### Placement of later regression cases

Later regression cases go on the established L1 routes: the argv matrix at
the `build_harness_launch` boundary and `lifecycle_traces.rs`/`retry_resume.rs`
for Phase 3's launch work, the `launch_recorder`-style stub and the compiled
fake provider for sequence causes, and the `real` tier only for
`real_resume_permissions.rs` in Phase 4. Shipped prompts and sequences stay
outside the edit set.

### Requirement-to-test mapping

Phase 1 changes no behavior, so it adds no tests. The probes above are the
baseline each later regression test must reverse (see "Baseline versus
expected"). They ran from scratch copies under `/tmp/rkpb-probe/` and are not
checked in.

### Gates

- Scope check, run from the repository root after all edits:
  `git status --porcelain --untracked-files=all | awk '{print $NF}' | xargs python3 scripts/ci/affected_scope.py`
  gave `packages: [claudine, claudine-cli, darkmatter, test-toolkit]`,
  `change_class: package`. The working tree still holds the uncommitted
  results of `2026-12-06-one-state-passing-rule`, so the gates ran. Scoped to
  this phase's two files alone (`plan.md`, `implementation-log.md`), the
  calculator selects one `{darkmatter, ubuntu-latest, L1}` cell, because
  `darkmatter/lib/tests/l1/shipped_schema_corpus.rs` reads every
  `claudine/fixes` frontmatter.
- `just test --no-fail-fast` in `claudine/`: 17614 run, 17614 passed,
  16 skipped (665.7 s). No test was marked SLOW.
- `just lint` in `claudine/`: passed.
- `just test-slice 'test(/^shipped_schema_corpus::/)'` in `darkmatter/`:
  27 passed. This covers the darkmatter cell that reads this fix's frontmatter.
- Test brackets: with no source change, bracket 1 (changed symbols) and
  bracket 3 (dependents) are empty. Bracket 2 is the full claudine run above.
- Cross-OS: this phase adds no OS-specific code and does not change path
  handling, file access, or process spawning, so the cross-OS check is left
  to the final phase.
