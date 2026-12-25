# Claudine

> Claude Code's ex-girlfriend who knows Claude's inner secrets but is now dating other Agents

<img src="../assets/claudine-512.png" style="position:absolute; top:0; right: 100; width: 100" />

Classified problems share slash-separated codes, prepared messages and typed
detail across machine reports, lifecycle handlers and human entries. See
[the user-event contract](darkmatter/docs/errors/user-events.md) for report
migration, templates and exact or family conditions. Claudine includes local
occurrence time in user-entry headers.

## About

Claudine's primary focus is helping you to move between different Agentic CLI's with as much consistency as possible but over time we've added some features on top that benefit all Agentic CLIs.

### Shared Resources

The very first thing Claudine does is synchronize shared resources across all the Agents you use. We define a "resource" as:

- an **Agentic Skill**
- a **Slash Command**
- or a **Agent**/**Subagent** definitions

### Hooks and Actions

When you initialize Claudine, we'll add a hook to all events across all Agentic CLI's your host has installed. These hooks will by default be no-ops but engaging with all hooks it just helps Claudine to abstract the event handling features fully into Claudine.

Claudine provides a "universal" set of of hooks you can hook into. By abstracting to a universal set of hooks you can describe _what you want_ and we'll map that into the individual Agent systems. This abstraction helps reduce cognitive overload by only requiring you to remember a single set of event names and we'll map them into the underlying system with as much consistency as possible.

> **Note:** there is a good deal of _variance_ across Agents in how many hooks are provided and in some cases whether a given event can stop execution flow or not. Claudine let's you report/query on various aspects of Hooks configuration and provider capabilities via the CLI:
>
> - `claudine hooks` - provides a table of the providers and the events which each provider supports
> - `claudine hooks --support` - is shows the Claudine hooks system in the first column and then each Agent platform is a row with an icon showing the level of support which this platform provides
> - `claudine hooks --describe` - provides _descriptions_ for each of the Claudine hooks as well as the schemas for both the Event data and the what can be returned

#### Taking Action

Like any standard hook based event system, you can attach your own custom actions to events. In addition to "custom" events we provide a small set of actions you can use out of the box:

- **Speak** - you can specify a spoken phrase you'd like spoken on a given hook event; static text is fine but you can also interject dynamic elements from ENV variables, the event payload and more.
- **Message** - you can send a message to a platform like Discord, Slack, WhatsApp, etc. on a particular event (FUTURE, almost ready)
- **SoundEffect** - there is a small sound effects library you can leverage which can be triggered when a particular event fires.

In addition to the two actions above, Claudine provides two _services_ which are **cross-event** in nature:

- **Logging** - Claudine logs what it sees. This includes hook events (as well as _wrapped execution_ or _composition_ when that is used). Logging is on by default and can be turned off with `claudine config`.
- **Protect** - We provide a _protection_ service which will analyze hook events for dangerous commands and either block these commands or require explicit user approval.

### Agentic Execution Wrapping

Structured provider wrappers preserve confirmed success during delayed output
cleanup. A failed semantic outcome returns caller exit 1 even if the provider
exited 0, so shell chains continue only on success. Native exit evidence stays
separate; see [completion observations](docs/topics/timeouts.md#completion-observations-and-retained-prefixes).

All of the features described above can be had by configuring Claudine once and then largely ignoring Claudine after that. Claudine, however, is vein and really doesn't like being ignored. This is where _wrapped execution_ comes in.

Wrapped execution takes the form of you starting your CLI Agent _with_ claudine:

- instead of starting **Claude Code** with `claude`, you would instead run `claudine claude`
    - `claudine codex`, `claudine opencode`, `claudine gemini`, etc.

Now we understand that more characters typed is time _not_ well spent but we suggest adding an alias or a `just` recipe so you get in the habit of using the wrapped variants.

> **Note:** in this monorepo you simply run `just cc` for Claude, `just oc` for Opencode, etc.

But before we try to talk you into typing more characters, forcing you to create an alias, or bend to the will of Claudine for no tangible benefit ... let's talk about why you might want to used wrapped execution.

The immediate benefits of wrapped execution are:

- **ENV variables**
    - **Protect.** Claudine will intelligently strip out potentially dangerous/secret **ENV keys** for you; helping you to not spuriously share secrets that aren't needed to be shared.
    - **More Context.** Claudine will also add a few "contextual" ENV keys for you which might be helpful for event handling and are used for logging purposes. Things like 
        - `AGENT` being set for the Agentic CLI's name
        - `PACKAGE_AREA` the name of the package area you are in
        - `PACKAGE` the name of the particular package you are in
        - `INTERACTIVE` is a boolean flag indicating whether the session is interactive or not
        - `YOLO` is a boolean flag indicating whether you are running in **yolo** mode or not
        - `CLAUDINE_SESSION_ID`, `CLAUDINE_PID`, and `AGENT_PARAMS` identify the wrapped session; `MODEL` and `OPERATION` are set when a model or `--operation` is given
        - there is no `REPO` variable; a composition document reads the repo name from `ctx.repo`

    > **Note:** by default when you start Claudine in wrapped execution mode, it will explicitly share which variables have been removed and which have been added. Later, if you don't want to always see that you can run your commands with the `--quiet` flag and this extra information will be removed.

- **Refined Agent Responses**
    - Claudine normalizes and cleans up the output from all agents, ensuring consistent formatting, spacing, and styling.
    - **Section Model.** Every non-interactive run follows a 9-section rendered model (execution line, env, system prompt, agent prompt, session ID, thinking prose, tool/info events, final STDOUT, and metadata) with strictly enforced spacing rules (at most one blank line between sections).
    - **Thinking Prose.** Reasoning and thinking content from providers (Claude, Codex, etc.) is rendered as a `BlockQuote` with a grey vertical line and dim-italic text on stderr, providing continuous feedback during long turns.
    - **Tool-Call Display.** Tool calls use a canonical contract (`🔧 →` for outgoing, `🔧 ←` for incoming) with humanized names and summarized arguments/results. No more raw JSON dumps to the terminal for known tools.
    - **Markdown Rendering.** Improved markdown support, including a fix for Gemini's mid-list truncation and stray blank lines in unordered lists.

- **Better Logging**
    - By being at the _start_ and _end_ of each session we can provide better logs
- **Consistent CLI Switches**
    - Claudine will take functional elements which are exposed as CLI switches across most/all of the Agentic providers and give it a consistent name.
    - Example:
        - almost all Agents provide some sort of **yolo** mode but the nomenclature for starting in that mode varies widely
        - when you're wrapping execution you can use `--yolo`, `-y` with any Agent and it will map that into the provider's CLI appropriately
        - YOLO only covers the provider's own tool permissions; shell commands Claudine runs for a document still need approval (see [YOLO and unattended runs](docs/topics/pre-flight-checks.md#yolo-and-unattended-runs))
    - Note:
        - no CLI functionality is lost via this approach, any CLI switch which is not a "standardized/universal" switch will be passed down to the provider as well so you can still access any feature you need
        - **OpenCode YOLO.** Claudine now correctly forwards `--dangerously-skip-permissions` to OpenCode in non-interactive sessions when `--yolo` is used.
- **Compositional Flow Features**
    - We'll cover this in the next section

For phased implementation, the repository's [phase driver](docs/topics/flow-control/lifecycle.md#verify-a-phase-on-disk-before-advancing)
advances a phase only after the agent records a complete result for it. It
saves progress in the worktree unless you explicitly authorize signed commits.

### Steering a Running Session

`claudine steer "message"` sends one message to one running agent session, to
course-correct it without stopping it. It lists sessions and asks you to pick
one (even when only one is available), or takes an exact ID from
`claudine steer --list [--json]` with `--session <id>`. It never broadcasts,
asks before interrupting a session, and reports only what the provider
confirmed (exit 0 for accepted, queued, or delivered; 1 otherwise; 2 for usage
errors; 130 when you cancel). Which sessions can receive a message is decided
by reviewed provider evidence: today that is a non-interactive Codex run
Claudine launched on macOS with Codex 0.157.1; every other session is listed
with the reason it cannot be steered. Runs started by another `claudine`
process are reached through the local Rendezvous daemon (`rendezvous-daemon`),
so start it first. See [`claudine steer`](docs/cli/steer.md) for setup and a
per-provider compatibility table.

When a wrapped agent starts repeating itself, Claudine also tries to help on
its own: halfway to the repetition stop it sends the agent a short "check your
progress" message, or prints one notice when that session cannot receive it.
The stop itself is unchanged. Turn this off with `CLAUDINE_AUTO_STEER=off` or
`"steering": { "automatic": { "enabled": false } }` in user or repo config. See
[Automatic Steering](docs/topics/automatic-steering.md).

### Composition

Claudine's composition features let you use Markdown as a dynamic template for agentic CLI sessions, leveraging [Darkmatter](../darkmatter/README.md)'s composition pipeline (transclusion, interpolation, conditionals, shell commands).

Composed prompts and dry-run bodies export plain Markdown, including generated
file listings. See [Composition](docs/topics/composition.md#direct-composition).

Document errors and warnings use the same coded entries in real runs and dry
runs, with structured details for lifecycle handlers and an authored source line
when available. See
[Document diagnostics](docs/topics/composition.md#document-diagnostics-and-source-excerpts).

Prompt context uses the launch repository even for prompts stored elsewhere:
`ctx.repo` provides its name independently of Git-variable references, while
`ctx.area` is empty at the repository root. See [context variables](docs/topics/state-management/context-variables.md).

Three canonical commands:

- **`claudine compose <file-ref> [key=value ...]`** — compose a Markdown file and send it as a prompt (no file mutation)
- **`claudine inline-compose <file-ref> [key=value ...]`** — use the frontmatter `prompt` property to generate content and replace the document body, preserving frontmatter byte-for-byte
- **`claudine sequence <file-ref> [key=value ...]`** — run a serial sequence of composition steps declared in one document, with a shared shell approval cache, nested sequences, concurrent task groups, container lifecycle recovery, and cancellation cleanup for sibling failures and Ctrl-C; see [Sequences](docs/topics/flow-control/sequences.md)

**Inline Shorthand.** You can override frontmatter values using `key=value` positional arguments. Values are parsed as JSON5 first (supporting numbers, booleans, arrays) and fall back to plain strings. These shorthand overrides win over `--set` JSON blobs.

```sh
claudine compose @prompts/review.md review="review.md" count=3 draft=true
```

**When inputs are due.** A prompt asks for (or, unattended, refuses without) only the `$schema` properties declared `required; eager`. A plain `required` property can be filled in later, by `start`, an earlier sequence task, or the agent itself, and is checked when the run completes; `compose` refuses before launch only when nothing could supply it. A sequence or group container still needs all of its `required` inputs before its first task. See [When a required property is due](docs/topics/composition.md#when-a-required-property-is-due).

All three commands share a wrapper-grade execution pipeline with full support for environment setup, system prompt resolution, harness detection, structured streaming, and lifecycle-stack recovery.

**Check before you run.** `--dry-run` on any of the three commands is a passive check: it runs no command, provider, or lifecycle event, asks nothing, and writes nothing. It reports every problem it finds (a missing `prompt:` file, a task with no provider, a missing input, a misplaced key) on stderr, grouped by task, and prints each composed prompt on stdout, including prompts supplied entirely by a `prologue:` or `epilogue:`. A top-level body step previews the invocation's prompt even when its row comes from another file. A lifecycle write that can add a section before the prompt is read leaves that section unchecked. A section target that depends on a frontmatter command is also unchecked, and approval discovery explains which static reference the section needs. When a source is unreadable, the report names the checks it blocked and continues with independent work. It exits `2` for errors, `1` for warnings alone, and `0` when the check has only informational findings or is clean. Add `--json` for one machine-readable report. A real `sequence` run that stops before its first task prints the same report. Sequence key hints point to the authored key, including keys inside child tasks supplied by a mapped data field. See [Composition → Dry Run](docs/topics/composition.md#dry-run) and [`claudine sequence` → Dry run](docs/cli/sequence.md#dry-run).

When a prompt composes to nothing, dry and live diagnostics suggest where to supply text.
Repeated inclusions get a diagnostic row for each failed occurrence.

Non-interactive OpenCode requires a model. Claudine can read a
[configured provider default](docs/topics/default-models.md) when the
[model selection tiers](docs/topics/composition.md#model-resolution)
leave it unset. Blank or relative configuration path overrides produce
informational findings and leave the provider's fallback rules in effect.

```sh
claudine sequence renderers/_fleet.yaml --dry-run           # report on stderr, previews on stdout
claudine sequence renderers/_fleet.yaml --dry-run --json    # one JSON report for CI
```

An interactive document can report both a malformed duration and a conflict
with a separate, valid hard timeout. See [Timeouts](docs/topics/timeouts.md#what-is-refused-before-launch).

**Lifecycle events.** A document's frontmatter can react to its own run (`initialize`, `start`, `success`, `failure`, `finalize`, …). The lifecycle grammar and engine are [Darkmatter's](../darkmatter/docs/topics/lifecycle/index.md); Claudine is a host that adds `success`, `failure`, and `loop` and calls Darkmatter's `composed` and `failed` events `start` and `blocked`. An action is a mapping (`say: "done"`) or a call in the notation `claudine context --side-effects` prints (`set_frontmatter(spec, 'status', 'ready')`). An event can also read which processes ran the work: `current.claudine_pid` (Claudine itself) and `current.agent_pid` (the agent it started, `null` until then). See [Lifecycle](docs/topics/flow-control/lifecycle.md) and [context variables](docs/topics/state-management/context-variables.md#process-ids-in-current).

**Recovery.** A `failure` handler can `retry` with a fresh session or `resume` the same one, optionally after a `delay` with `fixed` or `exponential` backoff, which lets a run wait out a temporary provider failure such as an overloaded API. A resumed session keeps the launch settings it opened with, including a `--yolo` permission bypass, and a resume that cannot keep them is refused before the agent starts again. In a sequence, a failed prompt task reports why its document failed as `err.cause`. See [Flow Control](docs/topics/flow-control/flow-control.md#resume), [Composition — Retry and resume re-entry](docs/topics/composition.md#retry-and-resume-re-entry), and [Sequences — Why a prompt task failed](docs/topics/flow-control/sequences.md#why-a-prompt-task-failed-errcause).

Shell approval can fix an exact command or authorize a typed command shape,
such as `template just clean --out {{ string }}/build`. Shape-approved commands
validate current values and pass each containing word as one argument directly
to the program. Later sequence tasks with placeholders require shape approval;
missing values stop execution. A sequence command's placeholders take their
types from the `$schema` of the sequence document the command is written in,
however deeply it is nested there. See [Pre-Flight Checks](docs/topics/pre-flight-checks.md)
for policy rules, supported syntax, and validation timing.

**Unified Harness Execution.** Every non-dry-run `compose` and `inline-compose` run flows through `run_harness_loop` with `HarnessPromptMode::Compose` or `HarnessPromptMode::Inline`. Documents without harness frontmatter yield the empty/bare plan; the plan now carries only timeout configuration (the pre/post validation and handler-recovery DSL has been retired in favor of lifecycle stacks). The loop handles structured streaming, captured/non-structured fallback, inline closure, summary emission, and lifecycle-stack recovery (`Retry`/`Resume`/`Proxy`) through one code path.

Provider selection uses explicit flags (`--claude`, `--codex`, etc.), frontmatter hints, config favorites, or interactive chooser. Use `-i` for interactive sessions, `--exclude` to filter providers.

Live `compose` and `inline-compose` documents with `initialize` can create
files their bodies include: Claudine runs shell-free initialization, then
rereads, audits, and composes the body. Initialization shell actions, bootstrap
frontmatter shell expansion, and shells in early catch handlers are forbidden;
`-y`, `permissions.shell-commands` rules, and cached approvals cannot override this restriction. Dry runs do
not initialize. Sequence includes must exist before the sequence starts. See
[initialization ordering](./docs/topics/composition.md#documents-that-declare-initialize).

`inline-compose` refuses, before composing or launching anything, a document
whose frontmatter it could not stamp afterwards, such as one whose top-level
keys are indented; `md clean --save <file>` fixes the indentation. See the
[launch-time baseline check](./docs/topics/composition.md#launch-time-baseline-check).

Loop initialization and its catch handlers can read the full bootstrap
frontmatter, including derived fields. Mapping-based `set` writes made during
loop initialization persist into subsequent iterations. An absent destination
key in a `set` mapping reads as null during that mapping's snapshot evaluation;
null interpolated into text renders empty.

A document loop keeps the read of its document that its first pass was judged
from (after `initialize`, when the document declares one) and composes every
later pass from it, with fresh loop values, `set` writes, and working-tree
context. An edit to the document's own file during a run is seen by the next
run, a `retry` or `resume`, or a new sequence task; carry values between passes
with `set` or `loop.action`, or read another file explicitly. See
[what each pass reads](./docs/topics/flow-control/looping.md#what-each-pass-reads).

For eager file parameters with a schema `match(...)` glob, a partial path triggers confirmation or a file chooser before `initialize` reads it. This also works with `-y`; missing unrelated parameters remain deferred until after initialization. See [Composition](./docs/topics/composition.md#provided-partial-file-references) for the matching rules and interactive gates.

Sequence prompts read their current row and prior results through the
read-only `seq` root (`seq.name`, `seq.outputs`). Runtime roots are separate
from saved frontmatter. See [sequence bindings](docs/topics/flow-control/sequences.md#the-seq-runtime-root).

A Markdown sequence runs the document prompt for each state row. Put the
rows inline or read a shared Darkmatter `kind: list` file with
`sequence: ./roster.yaml`. YAML and JSON-family sequence files dispatch tasks
and can call Markdown sequences. YAML roots can also select executable rows
from a data file. A nested call can supply values with `with:` and
fallbacks with `default-values:`. For example, on a YAML sequence
`--claude` supplies a provider fallback and `agent=claude` sets the agent
for every document the run reaches. See [Sequences](docs/topics/flow-control/sequences.md#run-one-markdown-action-for-each-state)
and the [runnable YAML example](docs/examples/sequence-containers.yaml).

**Passing state to a called document.** A sequence task, a `proxy`, and a
`prep` all pass state the same way. The called document keeps what it
authored and fills the rest from its caller's current values; the call's
`with:` beats the document's own values, and command-line setters beat
everything. Only the caller's schema can keep a key back (`isolated`), and
`with: {key: null}` clears a key so only a fallback can fill it. See
[What a called document receives](docs/topics/flow-control/flow-control-reference.md#what-a-called-document-receives).

### Change Analysis

`claudine blast-radius` answers "what can this change affect?" for the Git
checkout you run it in: the changed declarations, the tests to run (nearest
first, then each changed package, then its dependents), the documents that
may need an edit, and what each search covered. `--json` prints the same
version 1 report Darkmatter's `blast_radius()` returns, and
`claudine blast-radius select-tests` turns the nearest tests into exact
`just test-slice` filters for the current build. The report starts no
build or test; `select-tests` builds and lists tests but runs none. See [Blast Radius](docs/topics/blast-radius.md).

```sh
claudine blast-radius --base main
claudine blast-radius select-tests --base main
```

### Performance Reporting

All wrapper and composition commands support an opt-in `--perf` flag that emits a detailed performance report to **stderr** after the command completes:

- `claudine {agent} --perf ...`
- `claudine compose --perf ...`
- `claudine inline-compose --perf ...`
- `claudine sequence --perf ...`

The report is divided into three sections:

1. **CLI Overhead** — time spent on arg parsing, config loading, tracing init, and environment setup.
2. **Composition Report** — when document composition occurred, shows Darkmatter pipeline timings (transclusion, interpolation, shell expansion, etc.).
3. **Agent Execution** — number of launches, first-response latency, total execution time, and provider-reported API duration when available.

For `sequence`, a single aggregated report is printed at the very end, averaging first-response latencies across all steps and summing launches and total time. The report is emitted unconditionally when `--perf` is passed, even if `--silent` or `--quiet` are also present — perf is an explicit opt-in that overrides silence settings.

> **Note:** `provider_api_duration` is only available for providers that use the structured-streaming path (e.g., Codex, Gemini, OpenCode). Legacy providers such as Goose do not report this metric.

## Getting Started

The claudine library and CLI will eventually be released to [crates.io](https://crates.io) and will likely also be someday released into the [npm](https://npmjs.com) too but for now if you want to use **Claudine** you'll need to clone the **Rusty Biscuit** monorepo and build locally.

```sh
git clone https://github.com/yankeeinlondon/rusty-biscuit
```

Once cloned, you'll want to make sure you have the [`just`](https://github.com/casey/just) runner installed on your host. If you don't then you can install it via your favorite package manager:

```sh
# macOS
brew install just
# ubuntu / debian
apt install just
```

<details>
<summary>Other Package Managers:</summary>
<pre><code lang=sh>
asdf install just
apk add just
# Red Hat, CentOS, Rocky, etc.
dnf install just
# Arch, Manjaro, etc
pacman -S just
# Snap package manager
snap install --edge --classic just
# Nix Package manager
nix-env -iA nixpkgs.just
# Use NodeJS's **npm** package manager
npm install -g rust-just
# Python's **uv** package manager
uv tool install rust-just
</code></pre>
</details>

Now you'll want to run the following from the repo's root:

```bash
# ensure host has appropriate build tools and a few CLI's from the monorepo
# used for devops are installed on the system
just init
# now install the claudine CLI (this also publishes Claudine's schemas for md and DMLS)
just install_claudine
# the first command that needs a config (for example `claudine hooks`) runs a short
# interactive setup interview; change settings later with `claudine config`
claudine hooks
```

Setup also registers Claudine's schema bundle with Darkmatter (format 3, or the
format 4 bundle `claudine registrations publish` installed; an older format 1 or
format 2 installation is upgraded in place), so `md` and the DMLS editor
integration recognize and check Claudine documents in any folder; see
[The published host registration](./docs/topics/schemas.md#the-published-host-registration).
Upgrade `md` and DMLS before you publish format 4; see
[Upgrading an installation to format 4](./docs/cli/registrations.md#upgrading-an-installation-to-format-4).

Prebuilt `claudine` binaries for macOS and Linux (archives, a shell installer, Homebrew, and cargo-binstall) are **planned**; see [Distributing prebuilt binaries](../docs/distribution.md), which also covers the ALSA library `claudine` needs on Linux.


## Supported Providers

::shell claudine providers --plain

Validate the steering research with `claudine providers steering check` (all
active roster providers) or `claudine providers steering check pi --json` (one
provider with machine-readable findings). This requires the matching
`claudine-gen` build. The check validates research structure and relationships
and checks every reviewed activation grant against that research; it does not
send messages or establish live steering support. See
[Steering Activation](./docs/topics/steering-activation.md).

Non-interactive Pi runs use Pi's RPC mode with extensions, skills, prompt
templates, and context files left enabled; Claudine answers extension dialogs
with Pi's documented cancellation and falls back to Pi's JSON stream only
before the task is sent. See
[Managed Pi RPC execution](./docs/topics/pi-rpc.md).

Non-interactive Codex runs use Codex's app-server when every `codex exec`
option maps exactly to it (same output, final answer, and exit code as
`codex exec`), which lets the run be steered; any other run stays on
`codex exec`. See
[Managed Codex app-server execution](./docs/topics/codex-app-server.md).


## More Information

- You can find full documentation on the CLI from [Claudine CLI](./docs/cli/index.md)
    - The help system is always available with `--help`
    - It is also recommended to install shell completions for full laziness/productivity (`claudine completions --help`)


## Troubleshooting

Run `claudine doctor` when something does not work as expected. It checks
your configuration files, the schemas Claudine registers with Darkmatter,
the permissions handoff, speech, and whether `claudine` is on your `PATH`,
and prints a remedy for every problem (exit status `1` while an error
remains). Catalog conflicts include the positions of both declarations.
`claudine doctor --fix` repairs the registration (upgrading older manifest
versions in place and restoring missing or modified files) and the
permissions handoff, and `--json` prints the report for scripts. See
[`claudine doctor`](./docs/cli/doctor.md).

```sh
claudine doctor          # inspect; changes none of your files
claudine doctor --fix    # repair what can be repaired, then report
```

## Configuration

Hook configuration is stored in `~/.claudine/config.yaml` (user-scoped) or `<repo>/.claudine/config.yaml` (project-scoped). See [Configuration](./docs/topics/configuration.md) for how these files are read, validated, and converted from an older `config.json`.

MCP state is stored separately in `~/.claudine/mcp/`:

- `catalog.json` - normalized server definitions
- `defaults.json` - user-scope default server IDs
- `provider-state.json` - import/export provenance
- `<repo>/.claudine/mcp.json` - repo-scope default server IDs

## Packages

| Package | Description |
|---------|-------------|
| [claudine (lib)](./lib/) | Event model, provider adapters, dispatch pipeline, structured stream parsing with strongly typed protocol models (6 providers), shared-resource linking, MCP catalog/sync/runtime support, composition pipelines, harness timeouts/shell-audit/attempt-classification, permissions policy engine |
| [claudine-cli](./cli/) | Binary `claudine` — setup wizard, hook inspection, shared-resource commands (`skills`/`commands`/`agents`), MCP management, provider wrappers with structured streaming, and composition pipelines (`compose`/`inline-compose`/`sequence`) |

## Documentation

See [`./docs/topics/`](./docs/topics/) for the full topic index. Key topics include:

- [Unified Events](./docs/topics/unified-events.md) - Universal event abstraction (16 events)
- [Skills](./docs/topics/skills.md), [Commands](./docs/topics/commands.md), [Agents](./docs/topics/agents.md) - Cross-provider shared-resource synchronization
- [MCP Catalog](./docs/topics/mcp-catalog.md) and [MCP Mode](./docs/topics/mcp-mode.md) - Catalog storage, `claudine mcp`, provider support, wrapper runtime behavior
- [Composition](./docs/topics/composition.md) - `compose`, `inline-compose`, `sequence` commands and harness
- [Schemas](./docs/topics/schemas.md) - Claudine's frontmatter schemas: what the editor and the launch verdict check, and how a document reaches them
- [Context, Expressions, and Side Effects](./docs/topics/state-management/index.md) - `ctx.*` variables, Darkmatter expressions and their argument types, side effects, and the `claudine context` reports that document them
- [System Prompt](./docs/topics/system-prompt.md) - Discovery and CLI switch resolution
- [Pre-Flight Checks](./docs/topics/pre-flight-checks.md) and [Lifecycle](./docs/topics/flow-control/lifecycle.md) - Pre-flight shell audit/schema validation and the lifecycle stack (gating, verification, recovery)
- [Policy Engine](./docs/topics/policy-engine.md) and [Protect Service](./docs/topics/protect-service.md) - Permissions and runtime safety
- [Log Reporting](./docs/topics/log-reporting.md) and [Traces and Logging](./docs/topics/traces-and-logging.md) - JSONL-to-SQLite reporting, diagnostics, and steering audit records
- [`claudine steer`](./docs/cli/steer.md) - Sending a message to a running session: selection, interruption consent, receipts, exit codes, and the JSON contract
- [Steering Routing](./docs/topics/steering-routing.md) - Per-execution steering ownership, local routing through the Rendezvous daemon, and session discovery
- [Automatic Steering](./docs/topics/automatic-steering.md) - Early repetition warnings sent to the looping agent, the three-opportunity cap, recovery, and `CLAUDINE_AUTO_STEER`
- [Secret Recognition](./docs/topics/secret-recognition.md) - The shared credential recognizer behind scrubbing, webhook redaction, wrapper sanitization, and steering log masking
- [Wrapped Execution Switches](./docs/topics/wrapped-execution-switches.md) - CLI switch translation per provider
- [Non-Interactive Sessions](./docs/topics/non-interactive-sessions.md) and [Mixing Events into Non-Interactive Sessions](./docs/topics/mixing-events-into-non-interactive-sessions.md)
- [Repo Isolation](./docs/topics/repo-isolation.md) - Provider-overlay behavior for `--repo`, and what it never changes
- [Stream Parsing](./docs/topics/stream-parsing.md) - Provider-native structured stream handling

## Monorepo Dependencies

Uses the following libraries from this monorepo:

- `biscuit-file` - File reference resolution (`@` magic paths) for composition commands
- `biscuit-hash` - xxHash content hashing for skill deduplication
- `biscuit-speaks` - Text-to-speech for speak actions
- `biscuit-terminal` - Terminal detection and rich output (tables, prose, OSC8 hyperlinks)
- `darkmatter` - Composition pipeline (transclusion, interpolation, `::shell`) and Markdown-to-terminal rendering
- `playa` - Sound effect playback (88 embedded effects)
- `sniff` - System and environment detection (OS, hardware, git, repo context)

Prompt frontmatter can set `yolo: true` to enable the agent's native permission
bypass, and the documents it calls inherit it. It approves no shell command.
See [composition permissions](docs/topics/composition.md#provider-auto-approval-with-yolo).
