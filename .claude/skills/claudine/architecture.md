# Claudine Architecture

Deep technical documentation for Claudine's event model, provider adapters, dispatch pipeline, stream parsing, composition, and configuration system.

## Contents

- [Library module structure](#library-module-structure)
- [Event support matrix](#event-support-matrix)
- [Key types](#key-types)
- [Provider adapters](#provider-adapters)
- [Dispatch pipeline](#dispatch-pipeline)
- [Stream parsing](#stream-parsing)
- [Composition](#composition)
- [Configuration schema](#configuration-schema)
- [Skill linking](#skill-linking)
- [Rendezvous package-area family](#rendezvous-package-area-family)

Use the heading search if a subsection name has changed; the sections above are
the stable subsystem routes rather than an exhaustive list of every nested
heading.

## Library Module Structure

```
claudine/lib/src/
├── actions/      → Hook action types and response model
├── badges/       → Styled terminal badge constants (YOLO, Non-Interactive, Interactive, etc.)
├── child_environment.rs → Immutable process-entry launch directory and the sole `AGENT_CWD` contribution seam for std/Tokio children and complete environment maps
├── composition/  → Markdown frontmatter composition (inline and chained prompt pipelines)
│   ├── coordinator/ → Active-document ownership: the typed DocumentTransition, the two-stage proxy handoff, and the four state layers (coordinator/{transition,handoff,commit,invocation,document,active}.rs)
│   ├── lifecycle/ → Lifecycle config/types, parsing, validation, actions, context, control, execution, and the pure transition core shared by composition preflight and the harness loop
│   ├── looping/   → Loop configuration, action DSL, condition evaluation, and execution orchestration (looping/{engine,types,seed,config,dsl,actions,expression}.rs — engine holds only execution/routing/gate logic; types holds the option/context/output/result value types; seed holds loop-seed construction)
│   ├── prepare/   → The canonical preparation service (prepare/service.rs) and the entry-reason stage matrix as data (prepare/entry.rs); prepare.rs holds the two sanctioned composers prepare_direct/prepare_inline
│   ├── schema/    → Schema-aware preparation, error translation, problem classification, and status reporting; `bundle.rs::claudine_hosts()` loads the compiled `claudine/registration/` inventory as the registered `claudine` host (the lowest trigger layer; schema-root triggers layer above) and decides Claudine-control ownership (see topics/schemas.md)
│   ├── inventory.rs, inventory/walk.rs → The compiled registration inventory: `build.rs` walks `claudine/registration/` with `walk.rs` and embeds it sorted by path; `members()`/`member()`/`bundle_sources()`/`LIFECYCLE_ARTIFACT`
│   ├── registration.rs, registration/{published,legacy}.rs → Publishing the fixed tree under `~/.claudine/registrations/darkmatter/` (lock, members then manifest last, no-op when current) as format 3 (`RegistrationInventory::claudine()`) or format 4 (`claudine_lists()`, generated `list-rendering` on the `kind: sequence` member); setup and doctor keep the installed format, and `claudine_lists()` is what `claudine registrations` lists and publishes; `legacy.rs` removes the retired `~/.claudine/darkmatter-host*` files after setup re-registers
│   ├── closure.rs → The inline artifact reconciler: reads the agent-written document back, restores the three closure-owned nodes textually, judges the body under Darkmatter's non-strict Simple hash, stamps, writes once atomically, and owns baseline rollback
│   └── completion.rs → The one completion verdict for both modes: pure evaluate_completion + the complete_active_document orchestration entry point
├── config/       → Agent detection, hook registration, atomic writes, backups
├── diagnostics/  → Typed facets, discovery, effective selection, and snapshots
├── dispatch/     → Event processing pipeline
│   ├── logging.rs        → Event metadata preparation and JSONL logging
│   ├── protect_bridge.rs → Protect observations mapped into hook responses
│   └── wrapper_flags.rs  → Wrapper environment flags and repository root extraction
├── events/       → Normalized event model and types (16 events, 10 providers)
├── harness/      → Shell audit, timeouts, attempt classification, and recovery infrastructure
├── hook_adapters/ → Native hook request/response adapters (ProviderAdapter trait) — parse provider hook payloads; distinct from stream/providers (stdout NDJSON parsers)
├── interrupt.rs  → Process-scoped user-interrupt state
├── invocation_context.rs → Immutable launch baseline (`HomeBaseline`, raw-`OsString` `EnvBaseline`) every attempt and provider transition plans from; each `InvocationContext` is a view of one document (`enter_document(DocumentEnvironment)`, `capture_document()`; `document_environment.rs` holds `DocumentEnvironment`/`EnvironmentSource`)
├── linking/      → Cross-provider skill synchronization (4 resource types) with portability classification
├── mcp/          → MCP catalog, defaults, import/export, session, and injection
├── messaging/    → Outbound messaging route resolution and delivery
├── model_catalog/ → Expected model offerings, aliases, validation, and drift
├── opencode_config.rs → OpenCode configuration parsing and projection
├── permissions/  → Provider-agnostic PolicyEngine for permission queries and mutation planning
│   └── providers/common.rs → Format-agnostic helpers shared across provider backends (first_source_id, one_shot_plan constructor)
├── protect/      → Regex deny catalog for commands, paths, and MCP responses
├── provider/     → Generated metadata registry plus hand-written provider behavior
├── provider_overlay/ → `OverlayPlanner` → `OverlayPlan` (reasons, verdicts, source root, per-launch storage, provider-owned `OverlaySelector`, state pins, `OverlayLease`) or a pre-spawn `OverlayRefusal`
├── render/       → Functional render components (FinalMessage, AgentPrompt/SystemPrompt, EventRenderer + DISPATCH table, MetricsReport, StreamRenderable/AssistantStream); consume data + policy (DisplayPolicy), never `match provider`
├── reporting/    → JSONL-to-SQLite reporting index, sync, and typed queries
├── runaway/      → Content-guard detection and configuration
├── signals/      → Generated and bespoke normalized signal catalog and hub
├── stream/       → Eight structured-stream parser implementations serving nine provider identities (Kilo reuses OpenCode's; Goose has no native parser) + summary/reporting
│   ├── logs/opencode/bridge/   → Stderr bridge: ingest dispatch, session tracking, stall guard, signals, formatting
│   ├── logs/opencode/classify/ → Error classification: asset, LLM, session, text utilities
│   └── logs/opencode/state.rs  → Shared stderr state and summary merge
├── system_prompt/ → Launch-context discovery and system-prompt resolution
└── error.rs      → ClaudineError enum
```

The per-provider modules under `lib/src/provider/<slug>/` split into two halves: `data.rs` is **generated** by `claudine-gen` (crate `claudine/gen`, sharing vocab enums with the leaf `claudine/catalog-types` crate) from roster + facts + research + overrides (regenerate with `claudine providers generate`; drift-checked in CI by the gen crate's drift test / `claudine-gen check`, which also verify the committed `docs/providers/catalog.json` superset), while `behavior.rs` is hand-written. Never edit a `data.rs` by hand — change the owning input file and regenerate.

**Dispatch drift guard (Phase I).** Decentralized `match Provider` / `matches!` / `==` / `!=` dispatch is prevented from regrowing by one site-level guard in `claudine-cli/tests/l1/dispatch_inventory.rs`, covering **both** `lib/src` and `cli/src` (it retired the lib crate's earlier regex `no_unauthorized_match_provider_in_lib` guard). Every conditional, non-exempt dispatch site must be grandfathered in `GUARD_ALLOWLIST` with a tag + reason (the current sites are all `keep` — genuinely behavioral wire/stderr-bridge quirks and Claude's canonical linking role); a new one fails until migrated to a `ProviderInfo` field/trait or consciously listed. The live count is the allowlist length printed by the guard; the committed census is `docs/providers/dispatch-inventory.json`.

**Child-process environment guard.** `child_environment` captures one absolute
process-entry launch directory. Ordinary invocations ignore inherited
`AGENT_CWD`; `claudine handle` retains an absolute wrapper-supplied value and
rejects a relative one. Production code builds every std/Tokio child through
`child_environment::command`, `tokio_command`, or `command_with_environment`
(the provider seam, which replaces the inherited environment with the complete
sanitized map); each contributes the snapshot before returning. Enforcement is
compiler-resolved, not a source scan: `std::process::Command::new`,
`tokio::process::Command::new`, and both `env_clear` methods are
`disallowed-methods` in `lib/clippy.toml` and `cli/clippy.toml`, allowed by
default via each crate's `[lints.clippy]` and denied at the crate root under
`cfg(not(test))`, so tests keep the plain constructors while an ungoverned
production spawn fails `just lint`.

**Provider overlays never move the home.** `--repo`, Codex/Gemini `--mcp`,
and Codex repository prompts redirect only the provider, through a
provider-owned selector (`CODEX_HOME`, `CLAUDE_CONFIG_DIR`, `GEMINI_CLI_HOME`,
…) recorded in generated `overlay_selector`/`overlay_capabilities` metadata.
`HOME`, `USERPROFILE`, `HOMEDRIVE`, and `HOMEPATH` reach the child exactly as
captured, so nested `git`/`gpg`/`gh` keep the user's identity. An `Unsupported`
verdict or a build failure is a typed pre-spawn error
(`agent/unsupported` / `agent/launch-failed`); there is no
fallback launch. The CLI materializes the plan in
`wrap/provider_overlay.rs` (links on Unix, recursive copies on native Windows,
live state never mirrored) into a fresh per-launch root under
`~/.claudine/overlays/<slug>/` (or `<CLAUDINE_OVERLAY_DIR>/<slug>/` when that is absolute,
read from the launch baseline), owned by an `OverlayLease` the plan holds: the
root is removed when the last plan clone drops — after the lease's guarded
`WriteBack` copies changed top-level mirrored files (rotated tokens) back over
sources that did not change meanwhile; injected MCP config
(`record_claudine_write`), materializations, excluded and new entries never
qualify — and a root whose sibling `.lock` exists and is free is swept by the
next launch without write-back. A write-back that fails, including an overlay
metadata (other than `NotFound`), source-read, or fingerprint error
(`WriteBackOutcome::failed`), makes `OverlayLease::release` return
`OverlayRelease::Retained`: the root is kept and protected by renaming its lock
file to `<root>.retained` under the held lock (fallbacks: remove the lock file,
then create the marker; a lockless or marked root is never swept), and the
marker plus a stderr notice name the recoverable copy's path, never its
contents. The filesystem calls go through the crate-private `OverlayIo` seam so
unit tests inject each failure on every OS. Legacy `~/.claudine/<agent-offset>`
storage is never touched. Every debug spawn re-checks the home variables
in `exec/spawn/setup.rs::debug_assert_child_env`. Proxy, retry, and resume
rebuilds restore the baseline's selector values before applying the target's
plan. See `claudine/docs/topics/repo-isolation.md`.

## Event Support Matrix

| Event | Claude | Codex | Gemini | Goose | Kimi | OpenCode | Qwen | Kilo | Pi | Antigravity |
|-------|:------:|:-----:|:------:|:-----:|:----:|:--------:|:----:|:----:|:--:|:-----------:|
| session_start | ✓ | ○ | ✓ | - | - | ✓ | - | ✓ | ○ | - |
| session_end | ✓ | - | ✓ | - | - | ✓ | - | ✓ | - | - |
| before_prompt | ✓ | ○ | ✓ | - | ○ | ✓ | - | ✓ | - | - |
| before_tool | ✓ | ○ | ✓ | - | ○ | ✓ | - | ✓ | ○ | ✓ |
| after_tool | ✓ | ○ | ✓ | - | ○ | ✓ | - | ✓ | ○ | ✓ |
| tool_error | ✓ | ○ | - | - | ○ | - | - | - | - | - |
| permission_request | ✓ | - | - | - | ○ | ✓ | - | ✓ | - | - |
| human_in_the_loop | ✓ | - | - | - | - | - | - | ✓ | - | - |
| turn_complete | ✓ | ✓ | ✓ | ○ | ○ | ✓ | ○ | ✓ | ○ | ✓ |
| turn_error | - | ○ | - | ○ | ○ | ✓ | ○ | ✓ | ○ | - |
| subagent_start | ✓ | - | - | ○ | ○ | - | - | - | - | - |
| subagent_stop | ✓ | - | - | ○ | ○ | - | - | - | - | - |
| before_model | - | - | ✓ | - | - | ✓ | - | ✓ | - | ✓ |
| after_model | - | ○ | ✓ | ○ | ○ | ✓ | ○ | ✓ | ○ | ✓ |
| before_compact | ✓ | - | ✓ | - | ○ | ✓ | - | ✓ | ○ | - |
| notification | ✓ | ○ | ✓ | ○ | ○ | ✓ | ○ | ✓ | - | - |

**Legend:** ✓ = Hook support (config file), ○ = NonHook (wrapper/proxy/stream-parse required), - = Not supported. The authoritative source is each provider's generated `lib/src/provider/<slug>/data.rs` `event_mapping` (or `claudine hooks --support`), where `○` further splits into StreamParse / WireProxy / Wrapper / Acp (🅐).

## Key Types

### AgenticEvent Enum

16-variant enum with snake_case serde, descriptions, payload schemas, return schemas, and abbreviations:

```rust
pub enum AgenticEvent {
    SessionStart, SessionEnd,
    BeforePrompt,
    BeforeTool, AfterTool, ToolError,
    PermissionRequest, HumanInTheLoop,
    TurnComplete, TurnError,
    SubagentStart, SubagentStop,
    BeforeModel, AfterModel,
    BeforeCompact,
    Notification,
}
```

### Provider Enum

10-variant enum (Claude, Codex, Gemini, Goose, KimiCode, OpenCode, QwenCode, Kilo, Pi, Antigravity) with slug, docs URL, event support queries, and native event name mappings:

- `EventSupportLevel` — `Hook` | `NonHook` | `NotSupported` per provider-event pair

### HookAction Enum

6-variant tagged enum:

```rust
pub enum HookAction {
    Speak { message: String },
    Log { target: LogTarget },
    Report { handler: Option<ReportHandler> },
    SoundEffect { name: String, volume: f32, speed: f32 },
    FireAndForget { command: String, args: Option<Vec<String>> },
    Call { command: String, args: Option<Vec<String>>, timeout: Option<u64>, mapper: Option<Mapper> },
}

pub enum LogTarget {
    File { path: PathBuf },     // with daily rotation
    Server { url: Url },        // HTTP POST with timeout
}
```

### HookResponse / HookDecision

- `HookResponse` — Unified response a hook can return (decision, reason, updated input, additional context)
- `HookDecision` — 4-variant enum: `Allow`, `Deny`, `Ask`, `Continue`

### EventMeta

Normalized event metadata: provider, event, tool name, error, prompt, session ID, timestamps, environment context.

### EnvironmentContext

Auto-detected OS, hardware, git, and repo context (via `sniff`).

### Composition Session Interactivity

Composition commands resolve whether a session runs interactive via `SharedComposeArgs::resolve_session_interactivity`, which combines CLI flags with the authored `interactive` frontmatter property parsed into `EffectiveSelectionHints::interactive` by `parse_interactive_hint`:

1. `--no-interactive` → non-interactive (`SessionInteractivitySource::NoInteractiveFlag`)
2. `-i` / `--interactive` → interactive (`SessionInteractivitySource::InteractiveFlag`)
3. `interactive: true` / `false` frontmatter → that value (`SessionInteractivitySource::Frontmatter`)
4. Otherwise → non-interactive (`SessionInteractivitySource::Default`)

`--interactive` and `--no-interactive` are mutually exclusive at the clap level. The resolved value and its source are stored on `CompositionExecutionRequest` (`session_interactive` and `session_interactive_source`) so downstream diagnostics can attribute the mode. `claudine sequence` rejects `interactive: true` frontmatter because a sequence is serial automation; use the explicit `--interactive` flag when an interactive sequence step is required.

## Provider Adapters

Each provider exposes adapter behavior through its catalog entry. The `adapter_for(provider)` factory returns the appropriate `ProviderAdapter`; Kilo deliberately shares OpenCode's wire-compatible implementation. Each adapter normalizes the provider's native JSON payload into `(AgenticEvent, EventMeta)` and can format `HookResponse` back into provider-native response payloads.

| Adapter | Parses | Status |
|---------|--------|--------|
| `claude` | `hook_event_name` field from settings.json hooks | Implemented |
| `codex` | JSONL stream fields + notify hook | Implemented |
| `gemini` | Settings.json hook events | Implemented |
| `opencode` | Plugin-based event names | Implemented |
| `goose` | Stream-json + env var (type/event field) | Implemented (non-blocking) |
| `kimicode` | Wire mode JSON-RPC (event_name/method field) | Implemented (blocking: tool, permission) |
| `qwen` | Stream-json output (event_name/type field) | Implemented (blocking: permission) |
| `kilo` | OpenCode-shaped events through the shared OpenCode adapter | Implemented |
| `pi` | Pi extension hook payloads | Implemented |
| `antigravity` | Camel-case agy hook payloads with event inference from fields | Implemented |

### Claude Code

Hooks receive JSON on stdin, return JSON with control fields:

```json
// Input
{
  "hook_event_name": "PreToolUse",
  "tool_name": "Bash",
  "tool_input": { "command": "npm test" }
}

// Output (optional)
{
  "hookSpecificOutput": {
    "permissionDecision": "allow|deny|ask",
    "updatedInput": { "command": "modified" }
  }
}
```

Exit codes: `0` = success, `2` = block action

**Stdin auto-detection**: provider is detected from JSON payload structure (`hook_event_name` → Claude, `type` + `thread_id` → Codex, etc.) so hooks don't need `--provider`.

### Codex CLI

Uses JSONL stream (`codex exec --json`) plus `notify` hook for turn_complete:

```json
{"type": "thread.started", "thread_id": "abc123"}
{"type": "item.completed", "item": {...}}
{"type": "turn.completed", "usage": {...}}
```

### Gemini CLI

Similar to Claude but with differences:
- Hooks have `name` field (Claudine uses `claudine-<event>`)
- Timeouts in milliseconds

### Goose

Events via stream-json output and `GOOSE_STATUS_HOOK` env var (NonHook):

```json
{"type": "complete", ...}
{"type": "message", ...}
{"type": "notification", ...}
```

### Kimi Code

Wire mode JSON-RPC proxy (NonHook, blocking for tool and permission events):

```json
{"method": "TurnBegin", "params": {...}}
{"method": "ToolCall", "params": {...}}
{"method": "TurnEnd", "params": {...}}
```

### OpenCode

Plugin-based hooks via `opencode.json`:

```typescript
export default (async ({ client, project }) => {
  return {
    event: async ({ event }) => {
      if (event.type === "session.created") {
        execFile("claudine", ["handle", "session_start"], {...})
      }
    }
  }
}) satisfies Plugin
```

### Qwen Code

Events via stream-json output (NonHook, blocking for permission):

```json
{"type": "result", ...}
{"type": "assistant", ...}
{"type": "system", ...}
```

## Dispatch Pipeline

The core event processing pipeline runs in 6 steps:

1. **Select adapter** — `adapter_for(provider)`
2. **Parse event** — adapter normalizes raw JSON into `(AgenticEvent, EventMeta)`
3. **Load config** — merges user (`~/.claudine/config.yaml`) and repo (`.claudine/config.yaml`) configs, precompiling matcher and mapper regexes
4. **Look up binding** — finds `RuntimeEventBinding` for the canonical event (provider-agnostic), checks enabled and non-empty actions
5. **Check matcher** — precompiled regex match against event metadata (filters actions)
6. **Execute actions** — runs each action via `runner::execute_actions()`, collecting blocking responses from `Call` actions

### Dispatch Sub-modules

- `logging` — Event metadata preparation, compact tool-detail rendering, and daily JSONL event logging
- `protect_bridge` — Protect observation evaluation and blocked-decision translation into hook responses
- `wrapper_flags` — Wrapper environment flag and runtime repository-root extraction
- `loader` — Config file discovery, loading, merge logic, runtime compilation (matchers + mappers), and config save/validation
- `template` — `{{placeholder}}` Handlebars-style interpolation engine with 28 variables across 5 categories (legacy `{placeholder}` single-brace syntax is deprecated with warnings)
- `matcher` — Regex-based event filtering against tool name, notification type, or error
- `runner` — Executes actions (TTS via biscuit-speaks, logging, shell commands, sound effects via playa, report formatting), evaluating per-action `when` conditions via the composite lookup

### Expression Lookup Architecture

All dispatch surfaces that evaluate expressions against an `EventMeta` share the same base adapter:

```text
                      ┌─────────────────────────────────────────────┐
                      │ EventMetaExpressionLookup                   │
                      │ (single source of truth for event paths)    │
                      └─────────────────────────────────────────────┘
                                    ▲
              ┌─────────────────────┴─────────────────────┐
              │                                           │
     templates (template.rs)                    matchers (matcher.rs)

                      ┌─────────────────────────────────────────────┐
                      │ EventMetaConditionLookup                    │
                      │ - composite EvaluationLookup                │
                      │ - ctx.* → Darkmatter ctx capture            │
                      │ - everything else → delegates to            │
                      │   EventMetaExpressionLookup                 │
                      └─────────────────────────────────────────────┘
                                    ▲
                                    │
                      Hook `when` (runner.rs::evaluate_when)
                      → parse(expr) + evaluate(parsed, &lookup)
```

`EventMetaExpressionLookup` resolves the hook-only `hook` root (bare `hook` is the normalized payload without `env`; `hook.<path>` reads one field with no fallback to the unprefixed paths), `env.NAME`, `extra.<path>`, `tool_input.<path>`, `tool_response.<path>`, `os.*`, `hardware.*`, `git.*`, `project.*`, and top-level event fields. `EventMetaConditionLookup` layers `ctx.*` (e.g. `ctx.today`) on top for hook `when` evaluation, reading the environment of the dispatching process's `RequestSnapshot` (carried on `CanonicalRuntimeConfig`, so `compile_canonical_runtime`, `DispatchRuntimeContext::load_for_env`, and the `dispatch*` entry points take one). Its read-side file functions resolve through a context Darkmatter's builder makes at the hook's directory, on first use. Hook-template `env.NAME` still reads the hook process's environment when the event fires. The old JSON-serialize-and-flatten path was removed by feature `2026-05-02-flattened-bridge`.

### Config Merge Strategy

User config (`ClaudineConfig`) is the full source of truth; repo config (`RepoOverrideConfig`) is an optional overlay where every field is `Option`-like. Per-event `actions` replace user-level actions per canonical event (a repo entry for `BeforeTool` fully replaces the user's `BeforeTool` actions; events not present in the repo config fall through to user). `canonical_provider` overrides when set. `active_messenger` is `Option<String>`: absent or `null` inherits the user's `messenger.active_config`, a name selects one of the user's routes, and there is no disable state (`config/merge.rs`). Every repository override reads absent and `null` alike as unset (`config/wire.rs::{null_as_default, null_entries_unset}`), and the schema refuses an empty one (`(not-empty)`). Global toggles (`logging`, `protect`, `preferred_agent`, etc.) live only in the user config.

## Configuration Schema

```rust
// User scope: ~/.claudine/config.yaml
pub struct ClaudineConfig {
    pub tts: TtsValue,
    pub messenger: Option<ClaudineMessengerConfig>,
    pub logging: bool,
    pub protect: ProtectConfig,
    /// Canonical-event → actions (provider-agnostic).
    pub actions: HashMap<AgenticEvent, Vec<HookAction>>,
    pub preferred_agent: Provider,
    pub canonical_provider: Option<Provider>,
    pub default_sounds: DefaultSounds,
}

// Repo scope: <repo>/.claudine/config.yaml (all fields optional)
pub struct RepoOverrideConfig {
    pub canonical_provider: Option<Provider>,
    pub actions: HashMap<AgenticEvent, Vec<HookAction>>,
    pub active_messenger: Option<String>, // absent or null inherits
    // ...other optional overrides
}
```

### Config Management

- `detect_agents()` — returns detected providers with their configurators
- `discover_agents_full()` — all 10 providers with install/registration status (`AgentInfo`)
- `get_configurator(provider)` — returns the configurator for a specific provider
- `AgentConfigurator` trait — `register()`, `deregister()`, `is_registered()`, `registered_events()`, `create_minimal_config()`, `supports_config_registration()`, `registerable_events()`, `is_cli_installed()`

Configurators handle each provider's config format:
- **Claude/Gemini**: JSON `settings.json` with hooks array
- **Codex**: TOML `config.toml` with notify section (format-preserving via `toml_edit`)
- **OpenCode**: JSON `opencode.json` with plugins
- **Goose/KimiCode/Qwen**: Wrapper-only (no config-based registration)

Atomic file writes (`config::atomic`) prevent corruption during concurrent access. Config backup utilities (`config::backup`) preserve originals before modification.

## Template Interpolation

28 variables in 5 categories. Template regex is lazy-compiled via `LazyLock<Regex>`.

### Event Fields

| Placeholder | Field |
|-------------|-------|
| `{{provider}}` | `meta.provider` |
| `{{event}}` | `meta.event` |
| `{{session_id}}` | `meta.session_id` |
| `{{cwd}}` | `meta.cwd` |
| `{{tool_name}}` | `meta.tool_name` |
| `{{error}}` | `meta.error` |
| `{{prompt}}` | `meta.prompt` |
| `{{timestamp}}` | `meta.timestamp` |
| `{{agent_type}}` | `meta.agent_type` |
| `{{notification_type}}` | `meta.notification_type` |

### Context Fields (auto-detected at runtime)

| Namespace | Placeholders |
|-----------|--------------|
| `os.*` | `{{os.name}}`, `{{os.type}}`, `{{os.version}}`, `{{os.hostname}}` |
| `hardware.*` | `{{hardware.arch}}`, `{{hardware.cpu}}`, `{{hardware.cores}}` |
| `git.*` | `{{git.branch}}`, `{{git.is_dirty}}`, `{{git.head_sha}}`, `{{git.head_message}}`, `{{git.remote}}`, `{{git.hosting}}`, `{{git.repo_name}}`, `{{git.repo_org}}` |
| `project.*` | `{{project.language}}`, `{{project.is_monorepo}}`, `{{project.monorepo_standard}}`, `{{project.monorepo_orchestrators}}`, `{{project.monorepo_tool}}` (deprecated alias) |

Shell environment variables are also supported via `{{env.VAR_NAME}}` with optional defaults: `{{env.MY_VAR || "fallback"}}`. The legacy single-pipe `|` form is no longer supported.

Unknown placeholders are left as-is. `None` values render as empty strings.

## Stream Parsing

Provider-native structured stream parsing for wrapped non-interactive sessions. Each provider's structured output (stream-json, JSONL, or NDJSON) is parsed live, extracting clean assistant text for stdout and metadata for stderr summaries and JSONL reporting.

### Section Model

All non-interactive runs follow a **9-section model** for rendered output, ensuring consistent spacing and structure across providers:
1. **Execution line** — header line withbadges. _stderr._
2. **ENV variables** — sanitized environment details. _stderr._
3. **System Prompt** — effective system prompt. _stderr._
4. **Agent Prompt** — user's startup prompt. _stderr._
5. **Session ID / Model** — provider-specific session metadata. _stderr._
6. **Thinking Prose** — dim-italic `BlockQuote` for reasoning feedback. _stderr._
7. **Tool / Info Events** — canonical `ToolCallDisplay` and status lines. _stderr._
8. **Final STDOUT** — reconstructed assistant response text. _stdout._
9. **Final Metadata** — timing, usage, cost, and summary line. _stderr._

Spacing is enforced at the sink level, with at most one blank line between any two sections.

### Markdown rendering boundary (triage)

The prose-bearing sections (System Prompt, **Agent Prompt**, Thinking Prose) render Markdown through `render::prompt::render_markdown_for_terminal` (the `AgentPrompt`/`SystemPrompt` components under `lib/src/render/prompt/`, which absorbed the former `prompt_reporting` module), which is **pure delegation** to darkmatter's `Markdown::as_terminal` — it only sets `max_width` and collapses blank lines. claudine owns **no** word-wrap, hanging-indent, or inline-style (code/bold/link) logic; all of that lives in darkmatter's fold + biscuit-terminal's render tree (`render_tree/render.rs`).

So when rendered prompt output shows wrong wrapping, spurious newlines, lines bleeding past the width, or mis-styled inline spans, the defect is in **darkmatter / biscuit-terminal**, not claudine. Reproduce at that layer (`md.as_terminal` with a fixed `max_width`) rather than through the claudine CLI. Known gotcha: a CommonMark *tight* list item carries its content as a flat run of inline siblings (`[Text, InlineCode, Text]`) with no wrapping `Paragraph`, and the terminal renderer must coalesce that run before wrapping — the wrap is per-list-item, not per-inline-node.

### Provider Parsers (8 implementations, 9 provider identities)

| Parser | Format | Summary source |
|--------|--------|----------------|
| `claude` | stream-json | `result` event with duration, usage, cost, turns |
| `codex` | JSONL (`exec --json`) | `turn.completed` usage + `--output-last-message` file for text |
| `gemini` | stream-json | `result.stats` with token counts |
| `kimi` | stream-json | Latest `StatusUpdate` snapshot (no aggregate result) |
| `opencode` / `kilo` | NDJSON (`json`) | Accumulated per-step usage/cost; one implementation stamps the selected provider identity and vocabulary |
| `qwen` | stream-json | Final result/usage event |
| `pi` | NDJSON (`--mode json`) | `message_end` usage/cost accumulated through the terminal `agent_end` event |
| `antigravity` | One buffered JSON envelope (`--output-format json`) | `usage`, duration, turn count, response, and conversation id from the terminal envelope |

Goose exposes no native structured stream protocol, so it is the only compiled
provider identity without a dedicated parser path.

The live semantic sink treats both `ToolCall` and `ToolResult` as final-response
boundaries, but records a tool name only from `ToolCall`. This accommodates
providers that expose either half of the lifecycle without double-counting
tools. OpenCode's completion-only `tool_use` envelope is normalized to one
paired `ToolCall` followed immediately by `ToolResult`; Kilo inherits that
wire-compatible behavior.

### Infrastructure

- `providers/common` — shared parser skeleton the per-provider parsers delegate to: `base_extra`/`base_extra_parts` payload bases, `emit_provider_extension` + `emit_malformed_warning` fallbacks, `finish_summary` (stamps `provider` + derived badges onto a `..Default::default()`-built summary), and the `ErrorKeywords` classifier shape + `classify_error_by_keywords` cascade. The ordered tables live in generated `providers/vocabulary.rs`, projected from the schema-validated `docs/research/providers/agent-errors/<slug>.md` frontmatter; evidence stays in research while bucket/item order survives as the runtime precedence contract. Immutable `docs/research/providers/agent-errors/_seeds/<slug>.yaml` baselines preserve pre-graduation row identity for deterministic removal/re-kind/reorder checks. `providers/vocabulary_tests.rs` locks accepted research additions, precedence, exact numeric codes, and representative near misses. Provider files keep thin delegating methods plus their genuinely provider-specific typed dispatch.
- `parser` — `StreamParser` trait and `StreamEventSink` callback interface for coarse event handling (session start, turn lifecycle, tool events)
- `summary` — `StreamExecutionSummary` struct: provider-agnostic metadata (session ID, model, tokens, cost, duration, tool calls, rate limits, context usage)
- `token_usage` — `NormalizedTokenUsage` with input/output/total/cache_read fields
- `stderr` — Verbosity-aware stderr formatting (start summary, completion summary, compact line for `--quiet`)
- `reporting` — Converts `StreamExecutionSummary` to `EventMeta` for synthetic JSONL summary events

### Execution Modes (in CLI `wrap/exec.rs`)

- `run_child_stream()` — live parsing with assistant text piped to terminal
- `run_child_stream_capture()` — parsing with captured text for composition flows

## Composition

Markdown frontmatter-based composition pipelines for delivering prompts to provider sessions:

- **Inline composition** (`--frontmatter-prompt`): reads frontmatter `prompt` field as input; the agent edits the document itself, then the closure repairs, restores, encodes, hashes, and writes it once (see Agent text is data below)
- **Chained composition** (`--compose`): composes full document as prompt without file mutation

`prepare_direct` and `prepare_inline` export the composed body through
Darkmatter's `render_tree::embedded::without_embedded_metadata` before storing
the provider prompt. Keep Markdown fallbacks and portable links; internal
component metadata belongs to Darkmatter's terminal/browser document folds,
not provider delivery or a dry-run preview.

The CLI executor under `cli/src/commands/wrap/composition/` keeps stable entry
points and public re-exports in `mod.rs`. `pipeline.rs` owns one
`CompositionAttempt` across ordered selection/launch, environment/MCP,
argv/system-prompt, lifecycle-runtime, initialize-routing, and provider-handoff
phases. Each phase returns `CompositionPhaseResult`, so completed early
outcomes, blocked lifecycle routing, preparation failures, and normal
progression stay explicit without flattening attempt state into the entry
module. A composition `--dry-run` never reaches it: `main.rs::dispatch` sends
it to the passive check (`commands/document_check/`).

Other concerns remain split by responsibility:

- `selection.rs` — favorite-provider and model-override configuration loading
- `launch.rs` — launch-workspace selection and `--repo` detection enforcement
- `preflight.rs` — blocked/finalize lifecycle routing before provider launch
- `runner.rs` — the named per-iteration `run_composition_body` runner and its
  `CompositionRunCtx`
- `prep_context.rs`, `target.rs`, and `timeouts.rs` — shared discovery
  context, execution-target resolution (`decide_target`, shared with the dry
  run's provider check), and timeout resolution

Composition execution headers are shared output helpers in
`cli/src/output/mod.rs`; they do not live in the executor pipeline.

### File-resolution contexts

The `claudine` binary calls `RequestSnapshot::from_process()` once, in
`dispatch` (`cli/src/request.rs`), anchored at the launch directory (a hook's
wrapper-supplied `AGENT_CWD` for `handle`). Routes read it through
`crate::request::snapshot()`; no route reads the process directory, HOME, or
environment to resolve a reference or seed `ctx.*`. `InvocationContext::capture`,
`capture_at`, and `capture_for_wrapper` take the snapshot, and completion's
`ScopeContext` takes its directory and home.

The snapshot's environment is the launched document's. Every later document (a
sequence step, a concurrent group leg, a `proxy` target) captures its
own map once, before its `initialize`, through
`InvocationContext::capture_document()`, which reads the `EnvironmentSource`
the CLI installed (`request::document_environment_source()`, pinning `PWD` to
the launch value) and returns `enter_document(map)`: a view whose request map,
launch `FileResolutionContext` map (and the `VAULT`-selected tree root), and
child baseline all come from that map, while home, launch CWD, repository and
host evidence, caches, and the launch `@` scope stay shared. Without an
installed source the library re-enters the launch map; it never reads the
process. Every consumer of the document (`env.*`, `ctx` environment values,
lazy `current`, file references, `SCHEMAS_DIR`, model selection, loop settings,
shell approval, and shell children through the view's `DocumentShellRunner`
and Darkmatter's `ComposeOptions::with_shell_child_environment`) reads that
view. Sequence tasks re-resolve preflight-approved `shell:` and lifecycle command
text under their own map and refuse changed text
(`CompositionError::SequenceShellApprovalChanged`,
`sequence/preflight/reapproval.rs`). See `docs/topics/composition.md`
("One Environment per Document").

Every `FileResolutionContext` comes from Darkmatter's builder or derives from a
built one:

- `invocation_context::build_file_resolution_context` registers Claudine's
  prompt conventions on the snapshot (`composition::with_prompt_magic_roots`
  returns a `RequestSnapshot`) and calls
  `build_resolution_context_with_catalog` with the invocation's own repository
  observation, so a request discovers each repository once. The launch context,
  `derive_source` (a fresh build at the source directory, keeping the launch
  `@` scope), `derive_request_context_for_source`,
  `capture_file_resolution_context(&snapshot)`, and completion's
  `scopes::file_resolution_context` all use it
  (`composition::build_prompt_resolution_context` is the public entry).
- Harness, proxy, sequence-reference, and system-prompt resolution derive
  (`for_source`, `for_cwd`, `for_trusted_external_cwd`) from the request's
  context; their old ambient forms are gone.

A context is required wherever one is held: `PrepareOptions::new(context)`,
`CallerInputLayers::new(context)`, `SequenceSourceOptions::new(context)`,
`StackExecutionContext::file_resolution_context`, `LoopExpressionLookup::new`,
`SourceExpressionLookup::new`, and `MaterializedHarnessPrompt`. Composes run on
a `ComposeRequest` from `composition::compose_request(options, context)`, which
adds the run's `ctx` environment layer (`AGENT`, `MODEL`, `YOLO`) to the
context's environment so Darkmatter's alignment keeps them.
`lib/tests/l1/context_construction_guard.rs` and
`cli/tests/l1/context_construction_guard.rs` hold the rule (one `from_process`,
in `request.rs`; no construction; no `Option` context; every ambient read
allowlisted with its reason), and `cli/tests/l1/entry_point_parity.rs` runs
the process subset of Darkmatter's parity matrix (one reference form per
context input) through `claudine compose --dry-run` (documents, the
prompt argument, and a `target=<value>` schema value) and through
`claudine __complete` (the committed prompt argument, whose `$schema`
suggestions name the file it resolved). A failed schema `file` value, a
tolerated reference warning, and an unresolved prompt argument
(`CompositionError::resolution_failure`) render a `failure: <class>` row, as in
`md`. Its `external_*` tests use the shared `CrossRepositoryFixture`: a prompt
in another repository takes `&`, `^`, and bare root lookups from its own
repository and `@` from the launch tree, in composition and in completion
(`CommittedPrompt::resolve` derives such a prompt with
`composition::derive_request_context_for_source`, composition's policy).

### Lifecycle grammar

Every stack (the seven events and the `loop:` block's loose verbs or `gate:` list) parses into `Vec<LifecycleNode>`
(`lifecycle/actions.rs`): `Action(LifecycleAction)` or
`Conditional(LifecycleConditional { when, then, otherwise, path })`, at most
five `when` levels deep. `LifecycleConfig` holds only `stacks`. A dictionary
bundle expands at parse time in canonical order (`set`; `stdout`, `stderr`,
`info`, `warn`, `success`, `message`, `notify`, `effect`, `say`/`speak`;
`shell`; other verbs by ASCII name; the one directive), so the executor never
iterates a map. Each node carries its authored `LifecyclePath`
(`source_map.rs`, e.g. `failure[0].else[1].shell.command`), which every
diagnostic's `property` and `ActionLocation` render; there is no synthetic
index. `validate.rs::walk_stack` is the one recursive walker (both branches)
for nested-span, `err`-availability, retired-loop-read, and shell-collection
checks, and DMLS's `nested_span.rs` mirrors its path spelling.

- **Moved slice.** `parse`, `action_shape`, `actions`, `validate`,
  `signatures`, `source_map`, and `shell_template` live in
  `darkmatter/lib/src/lifecycle/` and name no Claudine runtime type
  (`lib/tests/l1/lifecycle_lift_ready_guard.rs` reads them there); the caller
  injects the effect catalog through `LifecycleParseOptions`. Claudine's
  public `parse_lifecycle_config` wrapper lives in `lifecycle/mod.rs`, supplies
  `audio.rs::is_known_effect` and `UnknownVerbPolicy::Reject`, and maps
  `LifecycleError` to `CompositionError`.
- **Removed grammar.** `stack`, the `action` aggregator or discriminator map,
  the speech-ordering flag, communication `message`/`sound`/`route` parameters, and
  `_loop_*` reads are `CompositionError::RemovedGrammar { path, removed,
  replacement }`, checked before any other shape error; loop-root
  `action`/`actions` stay iteration controls.
- **Execution.** Darkmatter's `lifecycle/executor.rs::execute_nodes` runs
  nodes serially (Claudine's `lifecycle/executor.rs` is the `LifecycleHost`
  adapter: bindings, `set` commits, loop `break`, `prep`, shell policy,
  failure classification), evaluates a
  reached guard once, runs only the selected body, and the first directive
  ends the whole event. `edit` is Darkmatter's (`dispatch_edit`); Claudine
  only lends it `lifecycle/editor.rs::EDITOR_SERVICE` through
  `LifecycleHost::editor`, a `ProcessEditorService` built per edit whose
  output is always `EditorOutput::Terminal` (Claudine's stdout carries no
  structured result of its own, so eligibility follows only the probe).
  Parallel group members enter `deny_terminal_in_this_thread()` in
  `sequence/task/group.rs`, so only GUI editors run there. Failures map to
  `CompositionError::LifecycleEditFailed` (`lifecycle/failed`,
  which needs a corpus entry in `cli/tests/l1/error_guards.rs`); a
  `side_effect:` task refuses `edit`. No Claudine timeout bounds a lifecycle
  stack, so only an interrupt or a sibling's failure cancels an open editor.
  Audio is published in list position (no
  `audio_phases`). Darkmatter's `run_guard.rs::LifecycleRunGuard::emit_signal`
  (the drop safety net) emits only root, unguarded, literal communication.
- **Run guard and runtime.** `LifecycleRunGuard` (the one terminal slot,
  `finalize` once, the shell lock until `start`, proxy and iteration resets),
  the catch protocol, `decide_lifecycle_transition`, `ContainerRunner`, and
  control admission (`control.rs`) are Darkmatter's
  (`darkmatter::lifecycle::{run_guard, runtime, control}`). Claudine's
  `LifecycleRunGuard<'a>` is an alias over `ClaudineRunHost` (the runtime
  context, emitter, one `ClaudineLifecycleEffects` per run, `ClaudineDiagnostics`,
  `TerminalLifecycleScope`, and `classify_run_failure`), constructed with
  `LifecycleRunGuardExt::new`; `LifecycleCatchProtocolExt::new` classifies with
  `ClaudineDiagnostics`. `StackExecutionContext` is the guard's
  `GuardedEventStack`. `resolve_proxy_target` and `IterationSummarySignals`
  stay in Claudine. The guard keeps its accounting in
  `run_guard::RunAccounting`, which Darkmatter's request/reply
  `lifecycle::run::Run` shares; no Claudine driver uses `Run` yet.
- **Shell modes.** A `shell` command or `set` `$( … )` with a placeholder
  carries a `shell_template::LifecycleShellTemplate` (stamped by
  `preflight::resolve_lifecycle_shell_commands`, which delegates to
  Darkmatter's `lifecycle::preflight::LifecycleShellSites`); the lifecycle audit settles
  it to resolved bytes or template, or leaves it refusing. Template mode fills
  from the live state, checks the filled chain, and dispatches through
  `ShellRunner::run_structured` (`structured_shell.rs`); a host that approves a
  container stack elsewhere builds one with
  `LifecycleShellTemplate::approved`.
- **`with` overlays.** `proxy` and `retry` share `WithOverlay` and
  Darkmatter's `executor.rs::resolve_with_overlay`; errors are the `LifecycleWith*` family
  (`LifecycleWithUnsupported` elsewhere). A retry overlay travels as
  `StackControl::Retry.overlay` into `HarnessPromptState.pending_retry_overlay`
  and applies to one transition (see [cli-commands.md](cli-commands.md)).

### Agent text is data

Anything a run *produces* (agent output, expression results, file reads) is
data: it is never scanned again for `{{ … }}` or `$( … )`. Only text a person
wrote (the document, `--set`/`key=value`, interactive answers) is a template.
Claudine enforces this at two boundaries:

- **In memory — `LayeredOverrides`** (`runtime_state.rs`). Runtime values stay
  raw and typed (`seq.outputs`, loop action results, lifecycle `set:`,
  task `with`, group `variables`, the step overlay, a handoff's `with:`
  inputs and inherited state (the `CallerInputLayers` from
  `build_child_inputs`), and a one-read `retry.with`
  (`PrepareOptions::retry_overlay`, a `RetryOverlay`)). A loop iteration's
  values are not an override: they are the host-declared `loop` global
  (`ComposeOptions::with_host_globals`). `LayeredOverrides::apply_to` is the only
  call to Darkmatter's `with_override_layers`, splitting keys into an authored
  and a data layer. `cli/tests/l1/override_boundary_guard.rs` fails on any
  other override hand-off and on any `literal_token` reference in the runtime
  modules (`sequence/`, `looping/`, `runtime_state.rs`).
- **On disk — literal tokens** (`composition/closure/persist.rs`). The inline
  closure runs repair → `restore_properties_text` → encode → decoded
  `FrontmatterDelta` → hash → one `atomic_write`.
  - `repair_agent_frontmatter` quotes an agent-added/changed single-line plain
    top-level scalar YAML would misread (`: `, ` #`, trailing `:`, leading
    reserved `%`/`@`/backtick); a value opening a structured form (quoted,
    block, flow, anchor/alias/tag, comment, `- `/`? `/`: `) is never quoted, and
    a malformed one is rejected on its own line (`malformed_structure`);
    unparseable YAML and duplicate keys (owned keys included) fail
    as `CompositionError::InlineAgentFrontmatterRejected`
    (`output/invalid-value`, line, `agent_edit`) and roll back.
  - `encode_agent_values` replaces each agent-owned string leaf holding `{{`
    or `$(` (the N9 gate; keys never) with `encode_yaml_scalar`, located by
    `darkmatter::markdown::hash::locate_frontmatter_leaves`. Ownership compares
    raw parsed values, so a token rewritten as its text re-encodes to the same
    token. **Lists compare by index**: an agent inserting at the front of an
    authored list owns every shifted item, so a shifted `{{ … }}` item is
    encoded. Unlocatable leaves (anchor, alias, tag, `<<`, plain flow item,
    nested sequence) are refused, never encoded wholesale. A `|`/`|+` block
    ending the frontmatter is stored as compose reads it (trimmed).
  - `persisted_data` applies the same gate to the lifecycle
    `set_`/`merge_`/`append_`/`prepend_frontmatter` writes
    (Darkmatter's `executor.rs::dispatch_side_effect` through
    `LifecycleHost::persisted_data`, also the sequence
    `side_effect:` path); the in-memory mirror stays raw.
  - Readers use `stored_text` / `opens_stored_token`: schema validation and
    status (`schema/mod.rs`, `classify.rs`; `pre_validate_layered_for_mode`
    judges data keys, never defers them; only the sequence JIT uses it),
    sequence sources, pre-flight shell bytes, and `file_detail.rs`.
  - `DEFAULT_GUARDRAILS` (`guardrails.rs`) carries the plain-scalar `#` rule;
    the prior shipped text migrates via `HISTORICAL_SHIPPED_GUARDRAILS`.

In the lifecycle executor, `evaluate_operand` interpolates an authored literal
once and returns any other expression's result as data; the old
`reject_surviving_spans` guard is gone. DM2 (Darkmatter subtree compose) fails
a malformed span, an unknown function, or a read of an unavailable global, and
an absent document property is `null`. An authored operand never reaches DM2
with a malformed span: `action_shape.rs::action_value_to_expr` parses every
span, whole-value or inside mixed text, when the stack parses (both branches,
nothing evaluated), so it is a `LifecycleActionInvalidLongForm` naming the
operand path. Which globals a scope may read comes
from `lifecycle/bindings.rs` (`binding_view`/`runtime_bindings`), handed to
Darkmatter as a `BindingView`; `group` outside an established group is an
unavailable global (`claudine.outside-group`). `loop` is declared the same way:
an iteration's `{count, is_first, is_last, last_output, last_exit_code}` inside
a loop, `claudine.outside-loop` outside one, and execution-dependent for a loop
document prepared before its first iteration. The five retired `_loop_*` names
are declared unavailable (`claudine.removed-loop-name`) so a read that only a
later render introduces still maps to `CompositionError::RemovedGrammar`
(`path: "render"`), including during preflight discovery.
Known limits: Darkmatter's `expression` format validator is
string-only, so decoded data with `{{` in an expression-typed field passes
lexically; the public `pre_validate_schema[_for_mode]` treats every override
as authored.

### Sequences

`lib/src/composition/sequence/` owns normalized tasks, recursive preflight,
and primitive execution; `cli/src/commands/wrap/sequence/` owns orchestration.

- `sequence/{model,normalize,reserved,source,grammar,data,expr}.rs` handles
  step rows, unique step IDs, and `<file-ref> [-> offset] [::op(args)]` sources.
  Data files load through `biscuit_file` and resolve with the request-scoped
  `FileReference::resolve_in_context`. A task chooses one executable, including
  inline or referenced `sequence:` containers.
- `composition::document_class` classifies authored Markdown and data
  before caller inputs. Every inline and referenced call takes its
  inputs from `child_inputs::build_child_inputs`
  (`sequence/caller_values.rs::Sender` is the sequence scope's side):
  setters, `with`, inherited state and origin-preserving fallbacks. Only
  the sender's schemas and the baseline isolate a key.
- `provider/default_model/` plans, reads and caches passive native config
  lookup through the invocation. It supplies model provenance to
  preflight and launch. Final overlay materialization controls Tier 6
  argv forwarding.
- `sequence/preflight/` recursively loads inline tasks, task/group/catalog
  files, nested sequences, and referenced prompt lifecycle stacks. Ancestry
  includes a selected catalog entry, allowing different entries in one catalog.
  `PreparedShellSite` records authored text, typed template, position, and
  property. Known first-task values may use exact bytes or shape approval;
  later placeholders and container terminal-event placeholders require shape
  approval. Late roots are `seq`, `loop`, and `group`. The graph's audited
  root lifecycle is installed on the root guard; rereads settle only against
  original approval membership. A walk decodes and scans the document's
  frontmatter (with its `sequence:` list) once into a shared seed
  (`Loader::step_seed`, a Darkmatter `SharedFrontmatter`); each step's view
  is the seed plus its `seq` overlay, its late keys come from
  `overlay_derived` (overlay-only scan, whole-view fallback when the overlay
  shadows or adds a late key), and a `with` hint is classified over its read
  closure (`providers::classify_reads`); a ternary shell `set` value's
  branches read the step view itself (`record_resolved_bytes`). Never clone, decode, or rescan the
  whole document per step: that per-step cost times S steps is the quadratic
  growth `preflight/tests/scaling.rs` guards with work counters.
- `sequence/task/` executes primitives and concurrent named group legs.
  Group workers clone runtime snapshots, preserving isolated mutations and
  proxy ancestry. Each leg's live document cell is a clone of the group-start
  `SharedFrontmatter` view: it shares that view's base and owns only the
  leg's own writes, which are dropped with the group (the file write already
  happened; the next root step rereads it). `StackExecutionContext::frontmatter`
  is `&SharedFrontmatter`; never materialize a `Map` just to borrow it.
  `task/tests/leg_views.rs` counts cells (`LiveFrontmatterView`) and the nodes
  each copies (`LiveFrontmatterCopy`). The same holds per container start and
  loop pass: `open_loop`'s templated cap, `finish_container_pass`'s condition
  and staged action (`ActionStaging` over an `ActionTarget`, here a view
  clone), and a container's pre-warm (`PrewarmInputs::shared`) read the view
  in place; `task/tests/container_state.rs` counts them
  (`ContainerStateNodes`, `PrewarmStateNodes`). Only groups accept `fail_fast`: atomic failed groups publish
  no leg state; tolerant groups merge completed legs in declaration order.
- `lifecycle/runtime::ContainerRunner` and `LifecycleRunGuard` own container
  events. Root initialize precedes preflight; nested preparation is just in
  time. It reads the container's source on every start but parses it only
  when the text differs from the invocation's last parse
  (`PreflightGraph::nested_sources`, content-compared, successes only);
  `task/tests/nested_source.rs` counts parses (`NestedSourceParse`). The same
  memo holds referenced data documents (`ReferencedDocument`: group files and
  catalogs, `kind: task` files, referenced sequence files) for every walk,
  keyed by the walk's own `capture_source` bytes, which a data format parses
  itself (`data::load_document_from_text`; Markdown keys by the text its own
  read parsed), so an entry never holds a parse of other bytes; a `Loader` shares them by
  `Arc`, a reference borrows its entry (`select_catalog_group`, lazy name
  index), and the retired-read check is memoized per retired-name presence
  set. Never clone a whole referenced document per reference;
  `task/tests/referenced_documents.rs` counts parses and nodes
  (`ReferencedDocumentParse`, `ReferencedDocumentNodes`). A group start
  re-prepares only when one of its own files changed
  (`PreflightGroup::sources`: its authoring document and every file its
  subtree referenced in the audit walk; `PreflightGraph::sources_unchanged`
  rereads only those), so another group's file never affects it;
  `task/tests/group_freshness.rs` counts the reads (`FreshnessSourceReads`).
  The graph's prompt-document, command, and template lookups are indexed
  (`prompt_document`, `contains_shell_command`, `candidates_authored`);
  only the walk appends to those `pub` vectors. Retry retains mutations but clears child results and defers finalize
  until the final attempt. Unhandled failures propagate outward. Cancellation
  settles descendants before `cancelled` and `finalize`, without recovery.
- `composition/runtime_state.rs` holds invocation-local mutations and lexical
  `seq`, `group`, and `loop` roots. `LayeredOverrides.sequence_value` and
  `CallerInputLayers.sequence_binding` carry sequence data separately from
  frontmatter/setters; never flatten them. `replace_sequence_scope` restores
  enclosing position and outputs while retaining mutations.
- `wrap/sequence/{jit,iterate,phase1c,task_run,task_frames}.rs` composes each
  child at its turn. Prompt passive validation and execution share the same
  document epoch and retain `DocumentShellValues`. Closed shell approvals
  travel through step scopes, retries, proxies, and concurrent descendants.
  Body-only steps mask source lifecycle keys to avoid repeating root events.

Successful children publish a string, sequence array, or named group dictionary
only after finalize. Nested sequences start with empty `seq.outputs` and share
`seq.run_id`. In-memory isolation does not roll back filesystem effects.
Task `setup:`/`teardown:`, group `execution:`, sequence-level `fail_fast`, and
`--fail-fast` are removed grammar. Containers loop through the shared
`looping::LoopFrame` and `finish_container_pass`.

Two seams are worth knowing before editing:

- **YAML sources load through `composition::load_yaml_document`.** A `.yaml`
  sequence file is one document whose *root mapping is its frontmatter*. Both the
  initial resolution and the just-in-time re-read
  (`reload_composition_source`) must use that conversion; parsing a YAML source
  as plain Markdown yields an empty frontmatter that is indistinguishable
  downstream from a document declaring nothing.
- **`PrepareOptions::allow_empty_body`** is set only by a step that declares an
  executable. Such a step runs its task instead of the body, and a directly
  invoked `kind: sequence` YAML file has no body at all.
### Active-Document Coordinator and Canonical Preparation

A run has one **active document**. `lib/src/composition/coordinator/` owns the
provider-neutral vocabulary for changing it; the CLI driver owns the process,
terminal, filesystem, and provider-adapter effects (nothing under
`coordinator/` performs I/O or resolves a file reference — a resolved `PathBuf`
arrives as a value).

- `transition.rs` — `DocumentTransition` (`Continue`, `Retry`, `Resume`,
  `Proxy`, `Complete`, `Abort`). Every proxy producer returns it; every
  coordinator outcome consumes or explicitly rejects it. There is **no** second
  optional `Option<PathBuf>` proxy channel — `LoopExecutionResult::init_proxy_target`
  and `route_initialize::init_proxy_target` are both gone, and
  `composition_seams::no_new_optional_proxy_target_channel` holds that baseline
  at zero.
- `handoff.rs` — the two-stage handoff. Lifecycle evaluation can build only an
  `EvaluatedProxyRequest { target, inputs, provenance }`; a `ProxyHandoff`
  additionally requires the opaque `ResolvedProxyTarget` and a `HopApproval`, so
  the type system makes an unresolved or unvalidated handoff unconstructable.
- `commit.rs` — `commit_proxy`, the single site that may change document
  identity. The harness *requests* `Proxy`; it no longer swaps its own source.
- `invocation.rs` / `active.rs` / `document.rs` — the four ownership layers:
  immutable `InvocationInputs`, the coordinator-only `RunLedger` (proxy chain,
  hop accounting, approval cache, timing anchors — extended, never reset),
  `PreparedDocument`, and `ActiveDocumentState` (discarded by a proxy). Retry
  and resume replace only the `ProviderAttempt` slice and retain their labeled
  `ControlBudget`s.

`lib/src/composition/prepare/` is the one canonical preparation service.
`entry.rs` holds the spec's stage matrix as **data** — one `PreparationStages`
row per `DocumentEntryReason` (`Direct`, `ProxyTarget`, `Retry`, `Resume`,
`LoopIteration`), with no fall-through — and `service.rs::prepare_document`
runs it around the two sanctioned composers (`prepare_direct` / `prepare_inline`
in `prepare.rs`). A prepared document stores the **exact** `ComposeContext` it
composed against; ambient `ComposeContext::capture()` is not a runtime fallback
on any prepared path (the wrapper moves process CWD to the repo root, so a
recapture reads the wrong anchor).

Beside it, `service.rs::prepare_bootstrap` takes a document's
**initialize-bootstrap read**: the same `canonical_compose_options`, narrowed
with Darkmatter's `only_frontmatter_surface()`, returning a
`BootstrapPreparation` (identity, caller layers, effective frontmatter,
selection hints, C3-stamped `LifecycleConfig`, context snapshot). It holds
no prompt, closure plan, or schema verdict, and it never dereferences a body
transclusion, so a body that includes a file `initialize` will create does not
fail it. `preflight_bootstrap_shell` rejects frontmatter `$(...)`, and the
bootstrap composer enforces an empty approved-command set even if caller inputs
carry approvals. Lifecycle parsing rejects initialization shell actions.
`LifecycleRunGuard` disables the shell runner until `start`, which follows
preflight, including all early catch chains; the executor independently rejects
initialization shells. Only `Direct`/`ProxyTarget` entries take a bootstrap read. The
post-compose steps (hints, lifecycle parse, C3 stamping, static guards) live in
one `effective_surface` helper shared by all three reads, and `compose_bootstrap`
is a reasoned `COMPOSE_WITH_ALLOWLIST` entry in `cli/tests/l1/composition_seams.rs`.

The command coordinator (`compose/prep.rs`) calls it for every live document
whose authored frontmatter has an `initialize` key
(`wrap::composition::staged_boot::authors_initialize`, the one predicate) — the
caller's own document or an adopted target. `staged_boot` runs the order:
shell-free bootstrap read → `initialize` through the pipeline's own
`route_initialize` (a proxy commits via `pipeline::commit_initialize_proxy`) →
`reread_and_audit` (fresh disk read + overlay, epoch context extended, full
body audit) → `prepare_staged(Validate)`. A reread failure fires the document's
`blocked`/`finalize` once (`route_stabilized_failure`). The single route then
runs the pipeline under that guard (`execute_staged_composition`, the
external-guard seam the loop uses), so the pipeline never routes `initialize`
again. The loop route seeds from the bootstrap
(`build_loop_seed_from_bootstrap`), the engine emits `initialize`, and iteration
1 composes the stabilized reread. A harness-adopted target (a sequence task has
no command ledger) takes `bootstrap_harness_prompt` for boot stages 1-3
(`BootstrapStage::TargetInitialized`). A document without `initialize` keeps
eager discovery.

Sequences do not stage (OQ1 Option A): static preflight
(`approve_preflight_graph`) composes every referenced prompt document before
the first step runs, so an include that a step's own `initialize` or an
earlier step would create fails there as the unchanged typed
`TransclusionError`, preceded by a stderr `note:` telling the author to create
the file first. A sequence step's prompt is composed before its `initialize`
runs; a target that step *proxies* to is still staged inside the harness.

File-valued input keeps its provenance through that service: a relative file
value resolves from the file that authored it. A reference authored in a
document resolves from the document's source context; a caller value (`--set`,
`key=value`) carries a `CallerInputRecord` with the captured launch-area
`FileResolutionContext`; every `with` carries the context of the file that
wrote it. Task `with` becomes origin-anchored records in `task_run.rs`
(`with_origin_path`). `proxy.with`/`prep.with` become records anchored at the
calling file inside the `CallerInputLayers` `build_child_inputs` returns, and
an inherited value keeps its supplier's context through `ValueSources`; a
`prep` target receives them as `SharedComposeArgs::handed`. `retry.with`
travels as a `RetryOverlay` anchored at the document itself, and
`PrepareOptions::compose_caller_records` then supplies explicit records so its
values keep that origin. Ordinary strings are never probed as files; a schema
`[file, string]` union leaves the value raw. Overlay null-removal still
applies to the authored layer because an override object cannot represent an
absent key; a null carries no record.

Two `cli/tests/l1/composition_seams.rs` guards hold these lines mechanically: the
`compose_with` allowlist (four sanctioned composer sites) and the ambient-capture
ban. The ambient `ComposeContext::capture()` baseline is empty; sequence
template preflight now captures one anchored context and reuses it through
validation and execution.

**Retired carriers.** `RematerializeInputs` → `CallerInputLayers` (the four
invocation-scoped caller layers, an input of the canonical service — a
source-specific value belongs to the prepared document instead). The
second/third composers in `harness_orch/prompt.rs` (`materialize_harness_prompt`'s
hand-rolled `compose_with` calls and `preflight_proxy_target`'s option builder)
now route through the canonical service.

**Launch identity is rebuilt per active document.** Launch inputs (provider,
model, MCP, argv, child env/CWD, system prompt, interactivity) and document-loop
recognition are computed for whichever document is active, not frozen from the
originally-invoked one. `materialize_attempt_prompt_phase`
(`harness_orch/loop_control.rs`) re-materializes the active document at each
fresh-read boundary and `target_launch::rebuild_launch_identity` derives the
whole launch bundle from that read, so a proxied target selects its authored
`model:`, acquires its own `loop:`, and launches under the same rebuild a direct
invocation performs (R6/R7).

The boundary is **ownership**. A surfaced composition command — `compose`,
`inline-compose`, and each contained `sequence` step — re-enters the
command-owned preparation and launch pipeline through its coordinator, which
re-prepares the resolved target canonically. A direct provider wrapper
(`claudine claude`, `claudine goose`, …) prepares no active document, so
`surface_or_adopt_terminal_proxy` refuses an otherwise unowned handoff with a
typed diagnostic rather than adopting it under the invocation's own bundle.

`LifecycleCatchProtocol` (Darkmatter's `lifecycle/runtime.rs`, re-exported at
`claudine::composition::lifecycle::runtime`) is the
single provider-neutral owner of setup catch routing, terminal-slot
redesignation, finalize eligibility, active-error threading, and evaluation
error precedence. Every initialize/start/blocked catch and every
success/failure/loop terminal-evaluation path must consume the protocol's
requested steps and result. CLI adapters may build event contexts, execute
effects, and render the selected error; they must not independently reproduce
failure/finalize ordering or precedence.

## Harness Attempt Loop

`cli/src/commands/wrap/harness_orch/loop_control.rs` keeps one
`HarnessLoopState` across all retry, resume, and proxy iterations. It owns the
immutable run context alongside the attempt counter, prompt/session overrides,
retry/resume budgets, proxy chain, cached shell approvals, lifecycle guard,
run-level timing anchor, and accumulated performance data.

The exact-command approval **cache** is invocation-wide, but the interactive
approval **window** is scoped to the active document. `CachedHarnessLoopContext`
(`harness_orch/shell_options.rs`) freezes the window once the current document's
commands are approved — new uncached commands are then denied without prompting,
which is what keeps approvals resolved before the provider workflow begins.
`refresh` reopens it on a document change only, so a proxy target gets the same
approval opportunity as a direct invocation while retry/resume of the same
document stay frozen behind a live agent. An exact command approved anywhere in
the invocation is never re-prompted.

`run_harness_loop_inner` is an ordered coordinator over three typed phases:
prompt materialization/preflight (including lifecycle `start`), provider
attempt execution, and result classification/recovery. Re-entry and terminal
outcomes cross phase boundaries as `LoopStep` values. Provider command and
process details remain in `harness_orch/{launch,attempt}.rs`; lifecycle event
execution remains in `loop_control/lifecycle_events.rs`; and
`drive_terminal_recovery` in `loop_control/control_dispatch.rs` remains the
single terminal-tail executor for retry, resume, proxy, and finalize recovery.
A retry or resume waits in `loop_control/recovery_wait.rs` after its
eligibility checks and before any attempt state changes; a cancellation during
that wait returns `TerminalRecovery::Cancelled`, and the caller runs
`run_cancelled_recovery_cleanup` (the guard's `admit_recovery_cancellation`
lets `cancelled` fire once after the terminal event) and exits 130. Tests
replace the wait with `recovery_wait::test_waiter` (unit) or the
`test-fixtures` seam `CLAUDINE_TEST_RECOVERY_WAITS` (spawned CLI); never sleep
through a real delay.
Attempt preparation exposes separate prompt-preparation,
lifecycle-execution, and retry/proxy-control contracts so each transition can
mutate only the state family it owns.

## Error Handling — the audit before you commit

Full model in [error-architecture.md](topics/error-architecture.md). The rules a change
to any error path must satisfy, and the guards that check them (`just test`,
`just lint-transport`):

1. **Retain the typed cause.** Concrete typed error, `#[from]`, a `#[source]`
   field, or `wrap_err` where the concrete source stays in the chain. Never
   `format!("…{e}")`, `map_err(|e| e.to_string())`, or a prose
   `reason`/`message` field that drops the value. `no_unallowlisted_typed_error_collapses`
   is provenance- and retention-aware, so `Foo { message: e.to_string(), source: e }`
   is *not* a defect — the chain is intact.
2. **Register a new `Diagnostic` impl** in `as_diagnostic`
   (`lib/src/diagnostics/discovery.rs`). `registry_lists_every_diagnostic_impl`
   re-derives the truth from the sources and fails in both directions. An
   unregistered impl is the motivating incident and is never allowlistable.
3. **Do not box a registered diagnostic you need to reach.** `Box<E>` on a chain
   publishes `Box<E>`; the walk skips `E` at every depth. Box the *context*
   instead, or unbox at the boundary (`Report::from(*error)`).
   `no_registered_diagnostic_is_reachable_only_through_a_box` covers both
   `#[source] Box<T>` fields and `Result<_, Box<T>>` returns.
4. **Set `role()` from what the variant forwards**, never from what it wraps. A
   wrapper over a typed Darkmatter cause is `Semantic` (a Darkmatter cause has no
   facets) — and must delegate `status_block` to that cause, or it replaces a
   rich block with one line of `Display`.
5. **Seed `detail()` from `null_detail_for(code)`.** Every declared key present;
   unavailable optionals `null`; never a top-level `null` for a registered code;
   never a key the catalog does not declare.
6. **Never invent a field.** A value the resolver cannot supply is `null` — not
   parsed from `Display`, not back-derived from a neighbouring facet.
7. **Extend the catalog additively.** New code or new detail field: non-breaking.
   Rename or removal: breaking — it silently kills author `when:` clauses.
   `code → disposition` stays 1:1; if two failures need different dispositions
   they are different codes.

Document-command terminal reports use
`composition::report_diagnostics::{failure_diagnostics, composition_warning_diagnostics}`
and Darkmatter's `DiagnosticEntry`, separately from the typed identity the
rules above preserve. Reuse that mapping for real and dry paths rather than
building another message or renderer. The CLI's `emit_document_failure`
keeps an already-emitted marker around the original error; early evaluation
failures must still precede failure/finalize output. Retain the loaded source
so a captured site can supply the excerpt a classified code's template
places with `::code` (and an unclassified entry's one-line excerpt), and
never reopen a file to render one.

**Adding an exception.** Both allowlists (`cli/tests/l1/error_guards/*.toml`) key on
an enclosing **symbol** and require a `tag` and a substantive `reason`.
`retained` is permanent; any other tag is burn-down debt a follow-up spec closes.
A stale entry fails its own guard.

**Where the guards named above live.** Every guard that reads the production
sources is an arm of `SCAN_GUARDS` in `cli/tests/l1/error_guards.rs`, evaluated by
the single passive corpus test `production_sources_pass_every_scan_backed_guard`
— they keep the names used here, and a failure reports them by name, but they
are no longer separate `#[test]` functions. The `syn` parse of `lib/src` +
`cli/src` + `contract/src` costs ~1.7 s and `scan_production_sources`'s
`OnceLock` is process-local, so under nextest's process-per-test model twelve
`#[test]`s meant twelve parses (20.2 s summed against 1.7 s of work). Add a new
source-backed regression by **extending `SCAN_GUARDS`**, not by adding a
thirteenth rescanning test. The six guards that need no production scan — the
allowlist-shape checks, the `scan_text` scanner unit tests, and the runtime
catalog checks — stay independently selectable.

**Changing an error's behavior** means a pass over its rustdoc in the same
change, per the repo's authoring discipline — the rendering and propagation
claims in these doc comments are exactly the kind that drift.

## Test Placement

**Inline tests** (`#[cfg(test)] mod tests { … }`) are the default for small files. Once a file exceeds **~800 production lines** or its test module exceeds **~300 lines**, move tests to a sibling file declared via `#[cfg(test)] mod tests;` at the bottom of the parent. This pattern is already established in `lib/src/provider/`, `cli/…/wrap/composition/`, and `cli/…/wrap/exec/wiring/`.

`claudine-cli/tests/l1/test_placement.rs` enforces this convention as a Level 1 package-area structural test. It scans every source tree in the Claudine family, counts production and inline-test modules written as `#[cfg(...test...)] mod ... { ... }` separately with a Rust-aware lexer, excludes generated sources only through explicit path/header rules, and rejects stale path-specific exceptions. Private modules and the supported Rust visibility forms (`pub`, `pub(crate)`, and `pub(super)`) are all recognized and governed by the same thresholds. Exceptions must be file-specific and explain why co-location materially clarifies a private invariant; stale or rationale-free entries fail the gate. The analyzer does not currently enforce a separate numeric ceiling for exceptions.

## Skill Linking

Cross-provider resource synchronization via symlinks and format-converted derived artifacts.

### Linkable Resources (4 types)

Skill, Command, Agent, Script

### Support Levels per Provider

Full, CustomFormat, Limited, None

### Algorithm (6 phases)

1. **Canonical selection** — elect one provider as the source of truth per `(scope, resource_type)` pair, preferring providers with existing valid assets
2. **Discovery** — scan provider directories for skills, commands, agents, and scripts
3. **Hashing** — xxHash each resource (recursive walk for skill directories, file content for single files)
4. **Conflict analysis** — classify resources as LinkCandidate, InSync, Conflict, or AlreadyLinked; also-reads-from providers are excluded from link targets to avoid redundant symlinks
5. **Compatibility classification** — parse canonical frontmatter, apply deterministic upgrades (alias duplication, name derivation), check required properties per target provider
6. **Apply** — create symlinks (absolute for user scope, relative for repo scope) or generate format-converted derived artifacts; never overwrites real directories

### Provider Skill Paths

| Provider | User Scope | Repo Scope | Also reads from |
|----------|-----------|------------|-----------------|
| Claude | `~/.claude/skills/` | `.claude/skills/` | -- |
| Codex | `~/.codex/skills/` | `.codex/skills/` | `.claude/skills`, `.agents/skills` |
| Gemini | `~/.gemini/skills/` | `.gemini/skills/` | -- |
| Goose | `~/.config/goose/skills/` | `.goose/skills/` | `.claude/skills`, `.agents/skills` |
| KimiCode | `~/.config/agents/skills/` | `.kimi/skills/` | `.claude/skills`, `.agents/skills`, `.codex/skills` |
| OpenCode | `~/.config/opencode/skills/` | `.opencode/skills/` | `.claude/skills`, `.agents/skills` |
| QwenCode | `~/.qwen/skills/` | `.qwen/skills/` | -- |

Note: OpenCode also reads `.claude/skills/` directly

## Exit Code Behavior

| Provider | Exit 0 | Exit 1 | Exit 2 |
|----------|--------|--------|--------|
| Claude | Success | Non-blocking error | Block action |
| Gemini | Success | Warning | Block action |
| Codex | Success | — | — |
| OpenCode | Success | — | Error |

## Capability Matrix

| Capability | Claude | Codex | Gemini | OpenCode |
|------------|:------:|:-----:|:------:|:--------:|
| Observe events | ✓ | ✓ | ✓ | ✓ |
| Block actions | ✓ | - | ✓ | ✓ |
| Modify tool input | ✓ | - | ✓ | ✓ |
| Inject context | ✓ | - | ✓ | ✓ |

## Key Lessons

- **Hook handlers must respond fast**: `claudine handle` enforces a hard **15-second execution deadline** (overridable via `CLAUDINE_HANDLE_DEADLINE_SECONDS`) to prevent blocking the parent agent session. When exceeded, the handler aborts and exits 124. Bash actions are awaited with a fixed 3 s timeout. Message actions have no timeout of their own: the exit drain is capped by the same handler deadline. Phase-level tracing spans ensure any hang is diagnostic.
- **Messages are tracked, not fire-and-forget**: every outbound message and desktop notification in `lib/src/messaging/` starts through `messaging::delivery::track`, never a bare `tokio::spawn` (`lib/tests/l1/messaging_spawn_guard.rs`). A library caller opts in to waiting by awaiting `drain_deliveries(deadline)` on the same runtime, then `outcome.report()`.
- **The CLI has one ordinary-exit path**: `cli/src/shutdown.rs::finish(code)` drains pending deliveries (10 s `DELIVERY_DRAIN_BUDGET`, or less under `handle`'s `set_drain_deadline`), warns about unfinished ones ("delivery is unknown"), flushes stdout/stderr, and calls `process::exit(code)` *inside* the runtime. The runtime must stay alive, because dropping it would wait on `handle`'s blocking stdin task. Commands return their exit code, and they never exit on their own. `cli/tests/l1/exit_site_guard.rs` pins every direct exit, and every call to the diverging helpers `exit_before_runtime` and `force_exit`, one allowlist entry per site, keyed by file, enclosing function, branch position (`tail`, `if …`, `arm …`), and call form, never by line or per-file count: `finish`'s tail exit and `exit_before_runtime` in `shutdown.rs`, the audio-worker branch and the pre-runtime error in `main.rs`, and the Ctrl+C force-exit rungs in `compose/interrupt.rs`. A moved site and a stale entry both fail. A compose run hands its `UserInterruptGuard` to `shutdown::hold_interrupt_guard` so Ctrl+C still works during the drain. See [Messaging](topics/messaging.md#the-cli-drains-before-every-ordinary-exit).
- **All 10 provider identities have adapter behavior**: nine adapter implementations are registered and tested, with Kilo deliberately reusing OpenCode's wire-compatible adapter. Hook delivery mechanisms and blocking capabilities are catalog data; the event-support matrix above is the authoritative summary.
- **Audio is durable fire-and-forget**: TTS and sound actions synchronously
  reserve/publish to Playa's private per-user spool, then return. A detached
  scheduler owns serialized playback after handoff; no audio remains in a
  process-local Tokio task. Log and report actions run inline because they are
  fast.
- **Atomic writes prevent config corruption**: all config file mutations go through `config::atomic` to handle concurrent hook firings safely.
- **Runtime config precompiles regexes**: matcher patterns and Call action mapper regexes are compiled once at config load time, failing fast on invalid patterns with contextual error messages.
- **Legacy single-brace templates are deprecated**: `{placeholder}` is automatically rewritten to `{{placeholder}}` with a tracing warning. New configs should use Handlebars-style double braces.

## Rendezvous Package-Area Family

`claudine/rendezvous/` is a first-class package-area family of **three crates** that back `claudine dashboard` and the (unwired) lifecycle `defer` scheduler. It follows a `core → {daemon, client}` dependency shape — both leaf crates depend on `rendezvous-core`, neither depends on the other.

| Crate | Path | Depends on | Public role |
|-------|------|-----------|-------------|
| `rendezvous-core` | `rendezvous/core` | *(leaf)* + `sniff` | Shared protobuf/gRPC stubs, `NodeIdentity`, `SignedEnvelope`/`EnvelopeSealer`/`EnvelopeInbox`, `DocumentId`/`ChunkId`, invitations, the sync wire framing (`rendezvous_core::sync`), and the typed `LocalEndpoint` contract (`local_endpoint`). Models and resolves the endpoint; performs **no** filesystem mutation and contains no listener. |
| `rendezvous-daemon` | `rendezvous/daemon` | `rendezvous-core`, `sniff` | The long-running service: the `RendezvousService` gRPC impl over the platform's local endpoint, the `redb → Loro → DuckDB` session-log pipeline, the register store, peer discovery/QUIC, and the direct-sync engine. Owns endpoint/data-root authorization, listener setup, and cleanup. Binary `main`; the gRPC and persistence layers live in library modules so integration tests exercise them without spawning a child. |
| `rendezvous-client` | `rendezvous/client` | `rendezvous-core` | Thin tonic gRPC client. Exposes the portable `connect(&LocalEndpoint)` every Claudine CLI call site uses, plus the `rendezvous-test-client` binary. |

Test commands run from the `claudine/rendezvous/` area justfile: `just check`, `just build`, `just test`, `just lint` each iterate all three crates (`test-l2` is a no-op — real-terminal tests do not apply). Ordinary package-keyed L1 cells for `rendezvous-core`, `rendezvous-client`, and `rendezvous-daemon` gate runtime coverage on macOS, Linux, Windows, and WSL2 with no `continue-on-error`; cross-compilation is explicitly **not** accepted as Windows evidence. The per-package Windows check compiles all targets, but the non-test `register_compaction_spike` example no longer receives the retired macOS/Linux compile-only check.

### Local IPC — the typed endpoint

Authoritative doc: `claudine/docs/rendezvous/local-ipc.md`. Read it before touching endpoint, daemon-boot, or connector code.

The load-bearing rules:

- **`LocalEndpoint::{UnixSocket(PathBuf), WindowsNamedPipe(OsString)}`** carries its own transport. There is deliberately no common `path()` accessor — a Windows pipe name is not a filesystem path. Use `as_unix_path()` / `as_windows_pipe_name()`; `Display` is lossy and human-facing only.
- **Per stable OS user.** `sniff::os::current_user_id()` supplies the effective UID (Unix/WSL) or process-token account SID (Windows). Never `$USER`/`%USERNAME%`. Resolution: `RENDEZVOUS_ENDPOINT` → `$XDG_RUNTIME_DIR/claudine/rendezvous/daemon.sock` (when the runtime dir passes inspection) → `<tempdir>/claudine-rendezvous-uid-<uid>/daemon.sock`; Windows: `\\.\pipe\claudine-rendezvous-sid-<sid>`. Failure is typed — **no username, `default`, or random fallback.**
- **One portable entry point.** `spawn_local_server(LocalEndpoint, DaemonConfig)`. `prepare_daemon` builds storage/projection/batcher/identity/registers/QUIC/discovery/workers/service exactly once, transport-neutral; `local_transport/{unix,windows}.rs` own *only* listener, accept, permission, and cleanup. A new transport must not grow a parallel boot path. `spawn_uds_server` survives only as a Unix test seam.
- **Data root** defaults to `<local-data-dir>/claudine/rendezvous` (`node.key`, `session.redb`, `projection.duckdb`), validated by the same `private_dir` contract as the Unix runtime directory. The legacy `<tempdir>/rendezvous-data` is never read or imported — a shared temp dir is not an ownership boundary, so an identity found there could be planted.
- **Overrides change location, not policy.** `--endpoint`/`RENDEZVOUS_ENDPOINT`, `--data-dir`/`RENDEZVOUS_DATA_DIR`. Tests use private temp parents or the core `test-support` feature; never weaken production checks for a fixture.
- **No production `cfg` branches at call sites.** Dashboard, requeue, hook forwarding, session reporting, and health probes all go through `rendezvous_client::connect`.
- The legacy vocabulary (`RENDEZVOUS_SOCKET`, `--socket`, `default_socket_path`, `ServerHandle::socket_path()`, the `socket` module) is **gone with no aliases**. `ServerHandle::local_endpoint()` replaces the last.

**Known open defect** (recorded in the fix's plan, deferred not forgotten): every `unix::serve` endpoint refusal runs *after* `prepare_daemon` has opened redb/DuckDB and spawned workers, and `PreparedDaemon` has no `Drop` — so a transport failure leaks those workers with storage handles open. Trips nextest's `leak-timeout` under parallel load (masked today by `retries = 3`) and risks the `DatabaseAlreadyOpen` trap in production. The fix is to bind before preparing.

### Session-log module boundary

`SessionLogManager` (`rendezvous/daemon/src/session_log/`) is the single public facade over the in-memory chunk map plus the redb source-of-truth and the DuckDB projection batcher. Its behavior is split across private sibling modules, each owning one responsibility, while the shared session state (`ChunkState`, `ManagerInner`, `SessionCursor`) and its Loro/redb-facing invariants stay private to the module tree:

- `append` — local append/rotation and the in-memory/on-disk read surfaces.
- `staging` — snapshot signing, version-vector advertising, delta export, and the two-phase stage→commit that validates a remote update/replace before it touches durable state.
- `rehydrate` — startup rehydration from redb, accepted-envelope replay (crash recovery), and DuckDB projection rebuild.
- `validate` — remote-document invariants: metadata identity, entry schema/monotonicity, and the append-only prefix guard (read-only over a staged doc; nothing persists).

Persistence ordering is invariant: an append persists the redb snapshot before mutating live in-memory state; the sync receive path persists the accepted envelope before committing the snapshot, so a crash window recovers on the next startup replay. The daemon's `sync` and `service` inline-test suites are divided by behavior into sibling `tests/` trees (sync: `envelope_validation`, `schema_validation`, `snapshot_replace`; service: `rpc`, `session_register`, `validation`).
