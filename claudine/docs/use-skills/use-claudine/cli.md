# The `claudine` CLI

```text
claudine <command> [params] [switches]
```

- **Provider names** are fuzzy-matched: an exact name, then a prefix, then a
  substring. So `cl` means `claude`, and `oc` or `open` means `opencode`.
- **Global options:** `-v` (more detail), `--debug <level>`, and `--plain`
  (no ANSI codes). `-V` prints the version.

## Install and first run

```bash
cd claudine && just install        # in the rusty-biscuit repo; installs `claudine`
claudine completions zsh > "${fpath[1]}/_claudine"   # bash | zsh | fish | powershell | elvish
```

There is no `init` command. The first command that needs configuration runs
setup: it's interactive on a terminal and writes defaults otherwise. The
result is `~/.claudine/config.yaml`. Change it later with `claudine config`
(a TUI), or with `claudine config set favorite-agent <slug|none>` and
`claudine config set prompt-for-missing <bool>`. Completion scripts call
back into `claudine`, so regenerate them only after an upgrade.

## Wrapped execution

```bash
claudine <provider> [switches] ['prompt'] [-- <args for the provider>]
```

Providers: `claude`, `codex`, `gemini`, `opencode`, `kimi`, `qwen`, `goose`,
`kilo`, `pi`, `antigravity` (runs the `agy` CLI).

Switches may go before or after the prompt; order never changes meaning.
Everything after the first `--` is passed to the provider unchanged.

| Switch | Effect |
|---|---|
| `-y, --yolo` | request the provider's own permission bypass; approves no Claudine shell command. `CLAUDINE_YOLO=true` does the same |
| `-i, --interactive` | interactive, even with a prompt (the prompt becomes the first turn) |
| `--edit` | write the prompt in `$VISUAL`/`$EDITOR`; an empty buffer quits. `--edit -i` makes it the first interactive turn |
| `-m, --model <M>` | model override |
| `--asp <FILE>` / `--rsp <FILE>` | append to, or replace, the provider's system prompt (long forms: `--append-system-prompt`, `--replace-system-prompt`) |
| `-t, --timeout <D>` | wall-clock limit such as `30s`, `5m`, or `2h` (non-interactive only) |
| `--step-timeout <D>` | kill after this long with no stream event (non-interactive only) |
| `--stall-timeout <D>` | OpenCode stalled-generation backstop (default `10m`; `0s` disables) |
| `--include <ENV>` | keep an env var the secret filter would remove (repeatable) |
| `--dry-run` | show what would run; the provider needn't be installed |
| `-q, --quiet` / `--silent` | less, or no, Claudine output |
| `--operation <OP>` (`--op`) | set `OPERATION` in the child's environment |
| `--repo` | expose only repo-scoped skills, commands, and agents (through a per-launch overlay) |
| `--sandbox` | provider-specific sandboxing |
| `--mcp`, `--use <ID,…>`, `--strict` | Claudine-managed MCP servers; see [config.md](config.md#mcp) |
| `--perf` | timing report on stderr |

- **Position never matters.** Every switch above is Claudine's anywhere
  before the first `--`, before or after the prompt
  (`claudine claude "fix it" -m opus` = `claudine claude -m opus "fix it"`).
  `-h`/`--help` anywhere before `--` shows help and exits 0.
- **Passthrough.** Unknown switches pass through to the provider. After
  `--`, nothing is read as a Claudine switch, and the `--` itself isn't
  forwarded.
- **No `--output`.** `-o`/`--output <anything>`, in any position before
  `--`, is refused with exit 2 and
  `the --output <target> CLI option has not been implemented yet in Claudine`
  on stderr, before anything runs. stdout is the provider's answer text;
  Claudine's own status goes to stderr.
- **Environment.**
  - Removed: secret-looking variables, and their names are listed on
    stderr.
  - Added: `AGENT`, `MODEL` (when known), `YOLO`, `INTERACTIVE`,
    `CLAUDINE_INTERACTIVE`, `AGENT_PARAMS`, `CLAUDINE_SESSION_ID`,
    `CLAUDINE_PID`, `PACKAGE_AREA`, `PACKAGE`, and `OPERATION`.
  - `HOME` is never changed. An overlay sets the provider's own home
    variable, such as `CODEX_HOME`.
- **Output** for non-interactive runs:
  - stdout gets the agent's final answer, rendered as Markdown on a
    terminal.
  - stderr gets the header, environment changes, system prompt, thinking,
    tool calls (`🔧 →`/`🔧 ←`), and a summary.
- **Exit code.** The child's code is passed through, except that a failed
  result with native exit 0 returns `1`.

## `compose`, `inline-compose`, `sequence`

```bash
claudine compose        <file-ref> [key=value …] [switches] [-- provider args]
claudine inline-compose <file-ref> [key=value …] [switches]
claudine sequence       <file-ref> [key=value …] [switches]
```

`-h` on these three commands prints the top-level help, so use this table.
They take every wrapper switch above, plus:

| Switch | Effect |
|---|---|
| `--provider <P>` or `--claude`, `--codex`, `--gemini`, `--goose`, `--kimi`, `--opencode`, `--qwen` | set `agent` for the Markdown invocation, or set `default-values.agent` for a data sequence |
| `--model <MODEL>` | define the model for every document a Markdown invocation reaches (it outranks a task's or handoff's `with.model`), or set `default-values.model` for a data sequence |
| `--exclude <P>` | remove a provider from automatic selection (repeatable) |
| `--no-interactive` | force non-interactive |
| `--set '<JSON5 object>'` | override frontmatter (once; setters beat it) |
| `--dry-run` | check the document and print each composed prompt to stdout, with findings on stderr. Runs no provider, command, or lifecycle event and writes nothing. A missing `required; eager` input is `parameters/missing`; a required, non-`eager` property is graded by its completion check (`output/required-property`, see [composition.md](composition.md#when-a-deferred-value-arrives)). Exits `2` for errors, `1` for warnings alone, and `0` for an informational or clean report |
| `--json` | with `--dry-run`, print one JSON report (`file`, `outcome`, `diagnostics`, `summary`, `models`) on stdout |
| `--max-iterations <N>` | loop cap override |
| `--on-rate-limit pause\|abort\|continue` | rate-limit policy for loops (`abort` exits 75) |

- **Arguments.**
  - The first positional argument that isn't a setter names the file.
    Claudine flags can appear before or after it, before the first `--`.
  - Later bare words become `argv`, an array of strings.
  - Setters are `key=value`. The value is parsed as JSON5 (`count=3` is a
    number) and falls back to a string. A setter beats `--set`.
  - A provider flag plus an `agent` setter, or `--model` plus a
    `model` setter, exits 2 with `command/invalid-value`. Setters
    passed with `--set` count too.
  - Everything after `--` goes to the agent untouched.
- **File references.** `./x.md`, a bare `x.md` (the launch folder, then the
  repository root), `&x.md` (repository root; quote it in the shell), `^x.md`,
  `~/x.md`, absolute paths, and `@x.md`.
  - `@` searches, in order: `{package}/prompts`, `{area}/prompts`,
    `{local}/prompts`, `{local}/.claudine/prompts`, `{local}/docs`, and the
    providers' `skills` folders, then `~/.claudine/prompts`, `~`, and
    `~/.claudine`.
  - So `claudine compose @commit.md` picks the closest `prompts/commit.md`.

Document errors and warnings from these three commands use coded entries on
stderr in real and dry runs: `■ Error: <Title> (<code>)` or
`■ Warning: <Title> (<code>)`, followed by the message (the explanation and
the fix together), evidence, and location. The authored lines of the
problem appear under their location when the message shows them. `--plain` and `NO_COLOR`
keep the layout without styling. Provider runtime failures, usage errors,
and approval prompts keep their own presentation. `--dry-run --json` keeps
its one JSON report on stdout and empty stderr; excerpts are terminal display
only, so a record's `message` is prose without source lines. Lifecycle `when:` selectors use typed `err.code`, which can differ
from a terminal report's code; see [composition.md](composition.md#document-diagnostics).

## Steering and the dashboard

- `claudine steer "msg" [--session ID] [--list] [--json]` sends one message
  to a running session.
  - It needs the `rendezvous-daemon` running.
  - Today only a non-interactive Codex run that Claudine launched can
    receive messages.
  - Exit codes: `0` sent, `1` not sent, `2` invalid, `130` cancelled.
- When a wrapped agent starts repeating itself, Claudine nudges it
  automatically. Turn that off with `CLAUDINE_AUTO_STEER=off`.
- `claudine dashboard [--local]` shows live sessions across hosts.

## Inspection and admin

| Command | Use |
|---|---|
| `claudine hooks [provider] [--support\|--mapping\|--describe\|--variables]` | which hook events each provider has, and how they map to Claudine's events |
| `claudine actions` | configured hook actions, by event |
| `claudine sync [--dry-run] [--provider P] [--fix]` | re-register Claudine's hooks with installed agents (hooks only) |
| `claudine uninstall [--keep-config]` | remove Claudine's hooks |
| `claudine skills\|commands\|agents [FILTER…] [--fix] [-v]` | report shared resources; `--fix` links them across providers ([config.md](config.md#shared-resources)) |
| `claudine mcp …` | MCP catalog ([config.md](config.md#mcp)) |
| `claudine providers [--describe]` | provider capability matrix |
| `claudine logs [today\|week\|sessions\|tools\|errors\|trends\|session <id>…] [--json]` | query the logs in `~/.claudine/logs/` |
| `claudine context [--values\|--expressions\|--side-effects]` | the `ctx.*` variables (with current values), the expression functions, and the side-effect verbs available to documents; the `ctx.*` reports show one table per category (Invocation, Document, Date and Time, Repository, File Changes, Languages, Documents, Operating System, Hardware, Network, Agent), empty ones omitted |
| `claudine errors [--json]` | every diagnostic code, and what it means |
| `claudine doctor [--fix] [--json]` | check the whole setup in one run; see below |

### Checking the setup: `claudine doctor`

`claudine doctor` reports seven rows, always in this order: `config`,
`registration`, `darkmatter-permissions`, `repo-config`,
`stray-config-keys`, `tts`, `path`. Each row has a `severity` (`ok`,
`info`, `warn`, `error`) and remedies for what it found. It works with a
missing or broken configuration, never prompts, and without `--fix`
writes, creates, converts, or deletes none of your files: not Claudine's
or Darkmatter's configuration, not the published registration, and
nothing in your home or user profile (no default config, no `config.json`
conversion, no registration refresh). The one exception is on native
Windows: each PowerShell probe of the `path` row gets a private folder in
the system temporary directory for PowerShell's startup cache, deleted
when the probe ends. It makes no network request and plays no sound.
Reports never show configuration values or permission contents.

- Exit status: `0` when no row is an `error` (warnings are fine), `1` when
  any error remains (including a failed repair), `2` for a usage error.
- `--json` prints one array of `{id, severity, summary, detail, fixable}`
  objects; branch on `id`, `severity`, and `fixable`, not on the wording.
- `--fix` repairs only two rows: `registration` (republishes Claudine's
  schema bundle under `~/.claudine/registrations/darkmatter/` in the
  installed format, 3 or 4 — upgrading an older format 1 or format 2
  installation in place to format 3, writing
  `manifest.yaml` last, and restoring missing or modified members including
  any derived `expression-facts` companion — writes the `register` entry in
  an existing `~/.darkmatter.yaml` and drops any entry still naming the
  format 1 manifest, even after its file was deleted, then removes the
  format 1 `~/.claudine/darkmatter-host*` files) and
  `darkmatter-permissions` (moves an inline `permissions` block from
  `~/.darkmatter.yaml` into Claudine's file, as `claudine setup` does). The
  exit status reflects the state after the repairs, and a second `--fix`
  changes nothing. Everything else needs a manual fix; a missing
  configuration's remedy is `claudine setup`.
- `path` is an `error` when this process cannot find `claudine` on `PATH`.
  On native Windows it also asks each installed PowerShell, Git Bash/MSYS2,
  and Cygwin (without their startup files, 2 s limit); those results are
  at most `warn`.
- `tts` is an `error` only when hook speech is on (`tts: true` or an
  object) and no provider is available; it checks prerequisites, not a
  working voice.

```bash
claudine doctor --json | jq -r '.[] | select(.severity == "error") | .id'
```

## Change analysis: `claudine blast-radius`

`claudine blast-radius` compares the working tree of the Git checkout you
run it in with a base and reports what the change can affect. It starts no
build and runs no test, and it needs no Claudine configuration.

```bash
claudine blast-radius                      # this branch's work, against the default branch
claudine blast-radius --base head --json   # uncommitted changes, as one version 1 JSON report
claudine blast-radius select-tests         # exact test filters for the current build
```

| Option | Meaning |
|---|---|
| `--base BASE` | `default` (the default: merge base with `origin/HEAD`'s target), `head` (uncommitted only), `upstream`, or any local ref or commit; nothing is fetched |
| `--depth N` | reference steps to follow toward tests (default `2`, at least `1`) |
| `--document-root DIR` (repeatable) / `--no-documents` | which folders to scan for documents that may need an edit; `./x` is relative to where you ran it, `x` to the checkout root |
| `--json` | the report as JSON (the same data Darkmatter's `blast_radius()` returns) |

- **Read it in three brackets.** Bracket 1 is the tests the changed
  declarations reach in their own packages, nearest first. Bracket 2 runs
  each changed package in full, says whether its shared interface changed,
  and adds focused runs (`changed_input`) of tests elsewhere that read a
  changed file. Bracket 3 lists the packages that depend on a changed
  interface; it is skipped when the interface did not change.
  Where no runnable test was found for a dependent, its `needs_review` entry
  lists the code that uses the interface (`uses` in `--json`).
- **Not everything is decided for you.** A `needs_review` entry, a test
  shown as `not runnable`, a `name_only` lead, and any coverage line other
  than `outside repository` need a person. Coverage says which scopes each
  stage searched; an empty list means "nothing found" only for a searched
  scope.
- **Each filter is data.** Run it from the launch directory the report
  names, as one argument: `just test-slice '<filter>'`.
- **`select-tests` prints a slice plan.** It lists the bracket 1 tests in
  the current build once per launch directory (`just test-slice …
  --list-json`), counts them once against one budget for the whole change
  (`BISCUIT_SLICE_MAX_TESTS`, default `200`), and prints JSON. Tests are
  taken nearest first until the budget is full, so a parameterized test or a
  whole binary can be partly selected. The plan has
  `areas[].filters[]` with `filter` and `expect_count`, plus `overflow`
  (left out by the budget; bracket 2 covers them), `absent_selectors`, and
  `unavailable`. Run each filter with
  `just test-slice '<filter>' --expect-count=<expect_count>` and select again
  after an edit, rather than reuse an old plan.
- Exit status: `0` for a report or plan (including limited coverage and
  findings), `1` when no report could be made (a registered code such as
  `blast-radius/invalid-base` or `blast-radius/no-checkout` on stderr), `2`
  for a usage error or an unusable `BISCUIT_SLICE_MAX_TESTS`.

A document can name the code it describes, so the report lists it when that
code changes. Any Markdown document may carry the list; writing it never
makes the document Claudine's, and the editor suggests the public names of
the document's package, following source edits in the background:

```yaml
blast-radius:
    - UserEvent                                          # a name in this document's package area
    - darkmatter/lib/src/user_events/record.rs#UserEvent # one declaration in one file
    - ./examples.md                                      # a path beside this document
```

Every entry is checked on every run; a bad one is a finding such as
`blast-radius/missing-symbol` at its line. Canonical page:
`claudine/docs/topics/blast-radius.md`.

## Environment variables you may set

| Variable | Effect |
|---|---|
| `CLAUDINE_YOLO` | same as `--yolo`: provider permission bypass only |
| `CLAUDINE_TIMEOUT`, `CLAUDINE_STEP_TIMEOUT` (default 30m; `0s` off), `CLAUDINE_KILL_GRACE` (10s) | timeouts. Precedence: CLI flag > frontmatter > env > default |
| `CLAUDINE_MAX_ITERATIONS` | loop cap (below `--max-iterations`, above `loop.max`) |
| `CLAUDINE_AUTO_STEER` | `off` disables automatic steering |
| `PLAYA_DRY_RUN=1` | silences lifecycle speech and sounds |
| `MODEL`, `<PROVIDER>_MODEL` (e.g. `CODEX_MODEL`) | model defaults below `--model` |

## Files

- `~/.claudine/config.yaml`, and a repo `.claudine/config.yaml` (YAML,
  validated against `claudine/registration/claudine-config.yaml`; a legacy
  `config.json` is converted on the next load)
- `~/.claudine/logs/`, `~/.claudine/mcp/`, and `~/.claudine/overlays/`
- `~/.claudine/system-prompt.md` and a repo `system-prompt.md`
- `.claudine/non-interactive.md` and `.claudine/inline-compose.md`
- `.darkmatter-shell-whitelist` and `.darkmatter-shell-blacklist`, at the
  prompt's repository root
