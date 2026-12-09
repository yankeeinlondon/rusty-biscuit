# CLI Switches in Wrapped Execution

The Claudine _wrapper_ commands like `claudine claude`, `claudine opencode`, etc. all have a common set of CLI switches and inject a standard set of environment variables into the provider process.

## Environment Variables

The wrapper sanitizes the parent environment and injects the following variables before spawning the provider:

| Variable | Description |
|----------|-------------|
| `AGENT` | Provider name (e.g., `codex`, `claude`) |
| `YOLO` | `true` or `false` — whether the launch requested the provider's permission bypass (`--yolo`/`-y`, `CLAUDINE_YOLO`, or a composition document's effective `yolo: true`) |
| `INTERACTIVE` | `true` or `false` — whether the session is interactive |
| `CLAUDINE_INTERACTIVE` | `1` or `0` — the same fact, read by Claudine's own hook handler |
| `AGENT_CWD` | the absolute directory Claudine was launched from (the wrapper itself starts the provider at the repository root) |
| `MODEL` | the resolved model, when one is chosen |
| `OPERATION` | the value of `--operation`/`--op`, when given |
| `AGENT_PARAMS` | JSON array of provider-specific argv tokens |
| `CLAUDINE_SESSION_ID` | UUID for the current wrapped session |
| `CLAUDINE_PID` | Claudine's own process ID at wrapper startup |
| `PACKAGE_AREA` | Monorepo package area, when resolvable |
| `PACKAGE` | Monorepo package name, when resolvable |

`--yolo` (`-y`) maps to each provider's own bypass flag, mode, or environment setting, where the provider and session mode support one. It changes only what the provider asks before its agent uses a tool. It never approves a shell command Claudine runs for a composition document; those keep their own approval (see [Pre-Flight — YOLO and unattended runs](./pre-flight-checks.md#yolo-and-unattended-runs)).

### Home and Provider Overlay Variables

The wrapper never sets `HOME`, `USERPROFILE`, `HOMEDRIVE`, or `HOMEPATH`. The provider and everything it starts see the values the user launched Claudine with.

When a launch needs a provider overlay (`--repo`, Codex/Gemini `--mcp`, or Codex repository prompts), the wrapper also sets that provider's own selector, such as `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, or `GEMINI_CLI_HOME`, plus any state pin the provider needs (`CODEX_SQLITE_HOME`, `CLAUDE_SECURESTORAGE_CONFIG_DIR`). See [Repo Isolation](./repo-isolation.md).

### PID Distinction

- **`CLAUDINE_PID`** — Claudine's own process ID, available to the provider environment before spawn.
- **`agent_pid`** — The immediate child PID returned by the spawn operation. There is no `AGENT_PID` variable: the value is **not** injected into the provider environment, and is only available to Claudine-controlled contexts after a successful spawn, as the `agent_pid` field of log and report records (see [Traces and Logging](./traces-and-logging.md#pid-fields-in-jsonl-logs)).

A composition document's expressions read neither variable. They use `current.claudine_pid` (always the running Claudine process, whatever `CLAUDINE_PID` says) and `current.agent_pid` (the current attempt's provider, or `null` before it starts); see [Context Variables — Process IDs in `current`](./state-management/context-variables.md#process-ids-in-current).
