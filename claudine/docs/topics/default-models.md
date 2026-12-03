---
kind: canonical-documentation
---
# Provider default models

Use `claudine compose prompt.md --dry-run` to see the model Claudine
predicts for a prompt. Add `--json` to read the provider, model and source
from the report's `models` array. Claudine reads native configuration
passively at Tier 6, after the explicit inputs and environment values in
[Model resolution](./composition.md#model-resolution). The lookup starts
no provider process and makes no network requests.

## Candidate order

Rows list candidates from highest to lowest priority. Claudine uses the
first candidate that supplies a nonempty model string, apart from Pi's
field-by-field lookup. `~` means the home captured for the invocation.
**Project** means the repository root, falling back to the working
directory. **Walk** means search from the working directory toward the
repository root, including that root, for at most 32 directories. With an
unknown or unrelated root, only the working directory is checked. **XDG**
means `$XDG_CONFIG_HOME` or `~/.config` on all four environments.

| Provider | Format and model key | Search order and redirects |
| --- | --- | --- |
| Claude Code | JSON. `env.ANTHROPIC_MODEL`, then `model` within each file | System `managed-settings.json` → project `.claude/settings.local.json` → project `.claude/settings.json` → `settings.json` in `$CLAUDE_CONFIG_DIR` or `~/.claude`. |
| Codex | TOML, `model` | Walk `.codex/config.toml` → `config.toml` in `$CODEX_HOME` or `~/.codex` → system `config.toml` where available. Native Codex requires project trust to use project config. Claudine predicts from the project file regardless of trust. |
| Gemini CLI | JSON, `model.name` | System `settings.json` (override with `GEMINI_CLI_SYSTEM_SETTINGS_PATH`) → project `.gemini/settings.json` → `$GEMINI_CLI_HOME/.gemini/settings.json` or `~/.gemini/settings.json` → system `system-defaults.json` (override with `GEMINI_CLI_SYSTEM_DEFAULTS_PATH`). |
| Goose | YAML, `GOOSE_MODEL` | If `GOOSE_PATH_ROOT` is usable, read only `$GOOSE_PATH_ROOT/config/config.yaml`. Otherwise try XDG `goose/config.yaml` → legacy user path → `GOOSE_ADDITIONAL_CONFIG_FILES` from last entry to first → system paths. The list uses `:` on Unix and `;` on Windows. Empty entries are skipped. |
| Kimi Code | TOML or legacy JSON, `default_model` | A usable `KIMI_CODE_HOME` selects only its `config.toml`. Otherwise try `~/.kimi-code/config.toml`. While `KIMI_CODE_HOME` is unset, also try `config.toml` then `config.json` in `$KIMI_SHARE_DIR` or `~/.kimi`. |
| OpenCode | JSONC or JSON, `model` | System → strict JSON in `OPENCODE_CONFIG_CONTENT` → `OPENCODE_CONFIG_DIR` → walk each directory, then its `.opencode/` → file named by `OPENCODE_CONFIG` → XDG `opencode/`. Each directory checks `opencode.jsonc` before `opencode.json`. XDG also checks `config.json` last. |
| Qwen Code | JSON, `model.name` | System `settings.json` (override with `QWEN_CODE_SYSTEM_SETTINGS_PATH`) → project `.qwen/settings.json` → `settings.json` in `$QWEN_HOME` or `~/.qwen` → system `system-defaults.json` (override with `QWEN_CODE_SYSTEM_DEFAULTS_PATH`). |
| Kilo Code | JSONC or JSON, `model` | System → strict JSON in `KILO_CONFIG_CONTENT` → `KILO_CONFIG_DIR` → walk each directory, its `.kilo/`, then its `.kilocode/` → file named by `KILO_CONFIG` → XDG `kilo/`. System and project check `kilo.jsonc`, `kilo.json`, `opencode.jsonc`, `opencode.json` in order. The override directory and XDG check the OpenCode pair first. XDG checks `config.json` last. A truthy `KILO_DISABLE_PROJECT_CONFIG` omits the walk. |
| Pi | JSON, `defaultModel` and `defaultProvider` | Project `.pi/settings.json` → `settings.json` in `$PI_CODING_AGENT_DIR` or `~/.pi/agent`. Each key comes from the highest layer that supplies it. With both keys the result is `provider/model`. A provider alone supplies no model. Launches using Pi's `--no-approve` omit the project file. |
| Antigravity | JSON, `model` | `~/.gemini/antigravity-cli/settings.json`. |

For example, this OpenCode user file makes `openai/gpt-5` the Tier 6
choice when the preceding candidates supply no model.

```json
{"model": "openai/gpt-5"}
```

Explicit OpenCode and Kilo file overrides are read as JSONC when the
extension is `.jsonc` and as strict JSON otherwise. For Kilo's project
switch, blank values and `0`, `false`, `no` and `off` leave project
config enabled.

## Platform-specific paths

Use these paths for the system and legacy entries above. WSL2 uses the
Linux paths and path list separator. For rows without a system or legacy
entry, the home, project and environment rules above apply on every OS.

| Provider | macOS | Linux and WSL2 | Native Windows |
| --- | --- | --- | --- |
| Claude Code | `/Library/Application Support/ClaudeCode/` | `/etc/claude-code/` | `%ProgramData%/ClaudeCode/` |
| Codex | `/etc/codex/` | `/etc/codex/` | — |
| Gemini CLI | `/Library/Application Support/GeminiCli/` | `/etc/gemini-cli/` | `%ProgramData%/gemini-cli/` |
| Goose legacy | `~/Library/Application Support/Block/goose/config/config.yaml` | — | `%APPDATA%/Block/goose/config/config.yaml` |
| Goose system | `/etc/goose/config.yaml` | `/etc/goose/config.yaml` | `%ProgramData%/goose/config.yaml`, then `%ProgramData%/Block/goose/config/config.yaml` |
| OpenCode | `/Library/Application Support/opencode/` | `/etc/opencode/` | `%ProgramData%/opencode/` |
| Qwen Code | `/Library/Application Support/QwenCode/` | `/etc/qwen-code/` | `%ProgramData%/qwen-code/` |
| Kilo Code | `/Library/Application Support/kilo/` | `/etc/kilo/` | `%ProgramData%/kilo/` |

Environment path values must be absolute for the current OS. A blank or
relative override produces an informational finding and leaves ordinary
fallbacks available. An invalid `KIMI_CODE_HOME` leaves only the
current-generation home file eligible. Windows matches environment names
case-insensitively, preferring the exact spelling and then lexical key
order. A Windows system path based on an unavailable `ProgramData` is
skipped.

## Missing or unreadable configuration

Claudine examines regular files and accepts up to 1 MiB per file or
configuration environment variable, including whitespace. A missing file, absent model, empty
model string, or optional null model does not supply a choice. A malformed,
oversized or unreadable candidate produces `config.provider_default_unreadable`
once per provider and exact path or environment variable during an
invocation. The search continues to lower-priority candidates. For
example, a broken `OPENCODE_CONFIG_CONTENT` does not prevent the lookup
from using a valid project `opencode.jsonc`.

When no tier supplies a model, Claudine displays `default` and lets the
provider choose. Non-interactive OpenCode requires a model and reports
`composition.model_required` if no choice or native model flag is
available. The [forwarding rules](./composition.md#model-resolution)
determine when Claudine passes a Tier 6 choice to the child.
