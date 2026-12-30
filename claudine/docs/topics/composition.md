---
kind: canonical-documentation
hash: ef46db3751d8e999-52be26f8b9a4bfff
last_updated: 2026-09-17
---
# Claudine Composition

Claudine supports the ability to _compose_ content by leveraging the Darkmatter library's powerful composition features and routing the result through a wrapper-grade execution pipeline.

Two canonical commands:

- **`claudine compose [flags] <arg>...`** — direct (chained) composition
- **`claudine inline-compose [flags] <arg>...`** — inline composition

Both commands share the same five-stage pipeline and inherit full wrapper-grade behavior: environment setup, structured streaming, and lifecycle-driven recovery.

Because composition flows through the same execution path as `claudine claude` / `codex` / etc., it inherits every behavior of the live stderr surface documented in [Non-Interactive Sessions](non-interactive-sessions.md):

- **Tool call rendering** — `→ Name(summary)` / `← Name(slot)` with shell-name prefixing for `Bash` / `shell` / `run_command` and `description → subject → prompt → task` field order for `Task`.
- **Idle flush** — buffered assistant markdown is flushed by an independent 30-second ticker whenever the block buffer has been idle for 30 s, so a dangling final paragraph never sits invisible while a slow-to-close provider waits to exit.
- **Prompt-scoped timing header** — every 10 minutes the stderr surface emits `⏱️ {HH:MM} {TZ} running the <prompt> prompt for <duration>` anchored on the prompt's start time (and a `t=0` header without the duration at run start). See [Timing Surface](#timing-surface) below.
- **Typed error rendering** — `SemanticEvent::Error` is rendered as a colored `BlockQuote` whose label and border come from `SemanticErrorKind` (`Configuration`, `AgentNative`, `ApiRemote`, `Interrupted`, `Unknown`).
- **Reasoning / thinking** — provider reasoning (Claude, Codex, OpenCode, Gemini, Qwen) renders into `Section::Thinking` as a `BlockQuote` with the wider `▌ ` border that matches the System Prompt and Agent Prompt sections.

### Positional Arguments

Each command takes one file reference plus any number of `key=value` setters
and bare words. The first bare word that is not a setter is the file; it must
come before any provider switch:

```sh
claudine compose @prompts/review.md review=review.md
claudine compose review=review.md @prompts/review.md
claudine inline-compose draft=false @notes/update.md
```

A token is a setter when it contains `=` and its key starts with an ASCII
letter or `_` and contains only letters, digits, `_`, or `-`. Dot-paths and
path-like tokens (for example `foo.bar=baz`) are not setters and are treated
as file-reference candidates (or, after the file, as positional arguments).

Every bare word after the file that no provider switch takes becomes the
`argv` frontmatter property, an array of strings in the order typed:

```sh
claudine compose plan.md alpha --codex -c x=y beta phase=2
# argv: ["alpha", "beta"]   phase: 2   provider tail: -c x=y
```

```markdown
Arguments: {{ argv }}
```

- Values are strings, never JSON5-parsed (`1` stays `"1"`); an empty argument
  stays an empty string. The file is not in `argv`, and neither is anything
  after an authored `--`.
- With at least one positional, `argv` overrides an authored `argv`, like a
  setter. With none, an authored `argv` is left alone.
- `argv` is reserved: an `argv=…` setter, or a `--set` object holding `argv`,
  is an error before `--` (with or without positionals). Pass the values as
  bare words instead.
- `argv` stays caller input through sequence steps, retries, and `proxy`
  hand-offs. A sequence caller or child can declare `argv` as
  `string[](isolated)` to block implicit inheritance at that call.
  `inline-compose` never writes it into the document.
- A document that declares `argv` in its `$schema` validates the effective
  array like any other value (declare it as `string[]`).

Setter values are parsed as JSON5 first and fall back to strings when JSON5
parsing fails, so `count=3`, `enabled=true`, `tags=["a","b"]`, and
`review=review.md` all resolve to their natural types. The value is split at
the first `=`, so `label=a=b` sets `label` to `a=b`, and `phase=` sets an
empty string.

Setters can sit anywhere after the file, including after provider switches
(see [Setters after a provider switch](#setters-after-a-provider-switch)).
When a key is repeated, the last occurrence wins. Inline setters override
matching keys from `--set` wherever either is written (`--set` is accepted
once per command). For `sequence`, reserved per-step overlay keys still win
over both `--set` and shorthand setters.

Use a JSON5 object with `--set`, such as `--set '{count: 3}'`. Both execution
and dry runs report malformed text as `command/malformed` and a non-object
value such as `--set '[]'` as `command/invalid-type`. A positional setter
without a key, such as `=value`, reports `command/invalid-value`.

### Provider Argument Forwarding

Any CLI switch Claudine does not own is forwarded to the underlying agent,
mirroring the direct-wrapper contract. No `--` is needed. Which tokens after
the file belong to the agent is decided per token from the switch's researched
type in Claudine's compiled catalog:

```sh
# Codex's -c takes one value, so the setter-shaped value is forwarded and
# not applied as a frontmatter override; phase=2 is Claudine's setter.
claudine sequence fleet.md --codex -c model_reasoning_effort=low phase=2

# Claude's --add-dir takes a list: a and b are forwarded; x=y is a setter.
claudine compose plan.md --claude --add-dir a b x=y
```

- A `key=value` the document's `$schema` declares is always Claudine's, even
  directly after a provider switch.
- Any other `key=value` goes to the agent only as the first value of a switch
  that takes a string or a list; otherwise it is a setter.
- A bare word a switch does not take is a positional argument (`argv`), so a
  provider operand needs `--`.
- The types come from the provider named on the command line, else the
  document's literal `agent`, else every provider. When those providers read a
  word differently (Claude's `-c` takes nothing, Codex's takes a value),
  Claudine asks which agent the arguments are for in an interactive session,
  and otherwise fails with `ambiguous provider argument`. Naming the provider
  (`--codex`) or using `--` settles it.
- Ownership reads the document **as authored**: a caller `agent=…` or `--set`
  changes the run, not who owns a token.
- Before every launch the implicit switches are checked against the provider
  that actually runs, at the command it runs (including a resume entrypoint).
  A value the switch does not take, or a missing required value, fails before
  the spawn.

An explicit `--` after the file still works and forwards its tail opaquely:
nothing after it is classified or checked. Claudine-owned flags always win
before a `--` — a colliding native switch (e.g. Codex's own `-m`) must be
placed after `--`. The composition file must come first: an unowned switch
(or a `--`) before the file is an error with ordering guidance. The full rules
are in [argv-normalization.md → Type-aware ownership](argv-normalization.md#type-aware-ownership).

#### Setters after a provider switch

A `key=value` written after a provider switch is still a setter: it changes
the prompt's frontmatter and is never sent to the agent. The only exception
is the switch's own value. Claudine knows how many values each provider
switch takes, so it can tell the two apart:

```sh
# -c takes one value: x=y is Codex's, phase=2 is a setter.
claudine compose plan.md --codex -c x=y phase=2
#   frontmatter: phase: 2        agent receives: -c x=y

# The attached form carries its value, so phase=2 is a setter.
claudine compose plan.md --codex --config=x=y phase=2
#   frontmatter: phase: 2        agent receives: --config=x=y

# --add-dir takes a list: the run of bare words ends at the setter.
claudine compose plan.md --claude --add-dir a b phase=2
#   frontmatter: phase: 2        agent receives: --add-dir a b

# A list switch takes at most one key=value, and only as its first value.
claudine compose plan.md --claude --add-dir x=y phase=2
#   frontmatter: phase: 2        agent receives: --add-dir x=y

# A Claudine option (-m) between the words ends the switch's run.
claudine compose plan.md --codex -c x=y -m gpt5 phase=2
#   model: gpt5   frontmatter: phase: 2   agent receives: -c x=y
```

A switch that takes no value, or one Claudine has no record of, never takes
a `key=value`, so a setter right after it stays a setter. Values the agent
receives are unchanged strings: in `-c count=3 count=3` the first `count=3`
reaches Codex as text and the second sets `count` to the number `3`.

The per-token decision, including the cases above, is drawn in the
flowchart under
[argv-normalization.md → Type-aware ownership](argv-normalization.md#type-aware-ownership).

**A declared parameter is never a switch's value.** If the document's
`$schema` declares `phase`, then `phase=2` is a setter even directly after
`-c`. That leaves `-c` with no value, so the command fails before any agent
starts. The words after it never move up to fill the gap, so
`--codex -c phase=2 x=y` fails the same way:

```text
■ Error: Agent Does Not Support This Request (agent/unsupported)
┃
┃ The forwarded argument `-c`, supplied on the command line before `--`, does
┃ not fit codex: the switch takes a value, and none was forwarded with it. Pass
┃ the provider arguments after `--` to forward them as written.
┃
┃ The `phase` setter written after the switch is a parameter the document
┃ declares, so it stays Claudine's and is never the switch's value. Give the
┃ switch a separate provider value.
┃
┃ The switch belongs to the provider's `exec` command.
```

The message names the switch, the parameter, and the provider, but never the
setter's value. Every refusal of this kind, at the first launch or at a later
`retry`, `proxy`, or `resume` launch, has the code
`agent/unsupported`, with `err.detail.reason` set to
`provider_tail_mismatch`, `err.detail.provider`, `err.detail.option` (the
switch), `err.detail.argument` (the switch and value as written, with secrets
masked), and `err.detail.failure` (`missing_value`, `extra_value`,
`too_few_values`, or `attached_only`). `--dry-run` reports it
as an error entry under the task, because the real run stops there before any
agent starts:

```sh
# agent: [claude, codex] -- codex reads x=y as -c's value, claude does not
claudine compose plan.md -c x=y --dry-run
#   ■ Error: Agent Does Not Support This Request (agent/unsupported)   (exit 2)
#   ┃ The forwarded argument `-c x=y` … does not fit claude: the switch takes no value …
``` When the `$schema` is written as an expression, its parameter
names are not known before it runs, so a `key=value` a switch could take is
an error asking you to put the provider value after `--` or pass the setter
with `--set`.

**`--` keeps provider data away from the prompt.** Every word after an
authored `--` goes to the agent untouched, even one shaped like a declared
parameter:

```sh
claudine compose plan.md --codex -- -c x=y phase=2
#   frontmatter: unchanged       agent receives: -c x=y phase=2
```

The same setter applies to every launch of the command: each `sequence`
step, a lifecycle `retry`, `resume`, or `proxy` target. `inline-compose` uses
it for the run and never writes it into the document.

> **Behavior change.** Earlier releases forwarded every token after the first
> provider switch Claudine did not own, so a trailing `phase=2` reached the
> agent and the prompt silently kept its default. Setters are now applied
> wherever they appear. If you meant a `key=value` as provider data, put it
> after `--`.

Before launch, one INFO status says what is forwarded. It names switches only,
never values, and describes a tail after `--` as opaque. Each switch before
the `--` is then explained from Claudine's compiled switch catalog:

```text
ℹ Forwarding provider arguments to Codex: -c
- -c is Codex's --config switch (override one configuration value for this run); forwarding to Codex.

ℹ Forwarding an opaque argument tail to Codex (passed after --).
```

The notice appears once per distinct provider and tail for the whole command,
so a `sequence` whose steps and parallel tasks all launch Codex with the same
tail shows it once. `--quiet` and `--silent` suppress it. A switch the catalog
does not establish is still forwarded, and its sentence says so. Claudine
makes no claim about whether the agent accepts a forwarded switch, so a genuinely
invalid one may be rejected by the agent at startup (see
[When the agent rejects the tail](#when-the-agent-rejects-the-tail)).

Wherever Claudine shows the forwarded tail, secret-shaped values
(`--api-key ****`, `--token=****`, `-c****` for a credential attached to a
short switch) are masked, so a launch can be audited. The `AGENT_PARAMS`
variable the agent's environment carries is masked the same way. The agent
itself receives the original tokens. An argument after the file that is not
valid UTF-8 is refused before anything runs, because Claudine will not change
its bytes.
See the mechanism in
[argv-normalization.md → Provider-argument partition](argv-normalization.md#provider-argument-partition).

#### Every launch carries the tail once

The tail is fixed for the whole command. Each launch the command makes gets
it exactly once, token for token: the first attempt, a lifecycle `retry`, a
`proxy` target, every `sequence` step (whichever provider the step launches),
and a lifecycle `resume`.

A resume launches the provider's resume entrypoint instead of the original
argv. Claudine appends the tail right after that entrypoint, then re-adds
the launch settings it injected that the provider's session does not keep
on its own (the permission mode, write grants, model, and transport flags
such as Codex's `--json`; see
[What a resumed session keeps](#what-a-resumed-session-keeps)):

```text
first attempt:  codex exec --add-dir a --add-dir a --json …
resume:         codex exec resume <session> --add-dir a --add-dir a --json
```

Repeated switches keep their order and count. A flag you forwarded yourself
(the `--json` above) is not dropped and is not doubled by Claudine's own copy.
Claudine does not filter the tail per entrypoint, so a resume entrypoint that
does not accept a forwarded switch rejects it like any other launch.

#### When the agent rejects the tail

When a launch that forwarded a tail fails because the agent rejected its
arguments, Claudine prints one report after recovery is exhausted (a failure
the lifecycle `retry`s or `resume`s away reports nothing):

```text
Agent Error (Goose, exit 2)
Goose rejected its arguments. This was likely caused by the forwarded
arguments: --bogus.
error: unexpected argument '--bogus' found
Check Goose's usage for the forwarded arguments.
```

The report names forwarded switches without values, or says the tail was
opaque when it came after `--`. It quotes the agent's own diagnostic line with
recognized secrets masked, including a forwarded secret the agent echoed back
without its flag. A line you already saw (streamed live by a structured run, or
printed as the run's failure line) is not repeated; the report points at it
instead. `--quiet` and `--silent` never hide the report, and it changes
nothing else: exit code, lifecycle `failure`/`finalize`, and retry policy are
the same as without it.

Claudine classifies the agent's exit from its termination, exit code, and the
last ten lines of both stdout and stderr, in this order; the first match wins:

```mermaid
flowchart TD
    A[agent exited] --> B{interrupted?}
    B -- yes --> X[interrupted: not attributed]
    B -- no --> C{timed out?}
    C -- yes --> Y[timeout: not attributed]
    C -- no --> D{missing binary, auth, API error, unknown model?}
    D -- yes --> Z[that cause: not attributed]
    D -- no --> E{argument rejected?}
    E -- no --> W[missing argument or unclassified: not attributed]
    E -- yes --> F{tail non-empty, and any switch the message names is in the tail?}
    F -- no --> V[generic argument error]
    F -- yes --> R[correlated report]
```

A rejection that names one of Claudine's own injected switches (for example
`--output-last-message`) is reported as an ordinary agent error, not blamed on
the tail. A rejection that names no switch is attributed to a non-empty tail,
including an explicit tail of operands only. A launch path that hands the
terminal to the agent (an interactive session) captures nothing, so its
failures are never classified.

### Shell Completion

Dynamic completion fires at markdown-expecting argument positions on all
three composition commands and on the `--append-system-prompt` /
`--replace-system-prompt` flag values — both on compose/inline-compose/
sequence themselves and on every wrapped provider subcommand (`claude`,
`codex`, `gemini`, `goose`, `kimi`, `opencode`, `qwen`, `kilo`, `pi`,
`antigravity`). All three
composition commands share one markdown-only contract; there is no
per-command frontmatter validation at completion time.

The generated bash/zsh/fish scripts shell out to `claudine __complete` on
every `<TAB>`. The supplement engine applies these rules in order:

- **Candidates are markdown files only** (`*.md`). Directories,
  non-markdown files, `./`/`../` traversal tokens,
  `vault:`, `/abs`, `%`, and `{{…}}` prefixes all return zero candidates.
- **Four supported entry forms**: `@`-prefixed magic paths, `&` repository-root
  paths, `^` repository-scoped paths, and implicit-relative paths like
  `prompts/…`. Each enumerates the same ordered roots its execution form uses.
- **Typed-length scope**: 0–2 "meaningful characters" (a leading `@`, `&`, or `^` and
  segments before a `/` don't count) use the curated scope only —
  `prompts/` and `sequences/` under `<repo>/`, `<package-root>/`,
  `<package-area-root>/`, `~/`, and `~/.claudine/`. 3+ characters extend
  to a `.gitignore`-aware walk of the enclosing git repo.
- **Case-insensitive substring matching** on the filename with `.md`
  stripped for matching only. `@omp<TAB>` matches `prompt.md`.
- **`KEY=<TAB>` setters** offer schema-aware completion when the prompt
  declares `$schema` (property names before `=`; enum members and
  `file`-glob paths after `=`). Without a schema, the setter value still
  supports `@`-gated file completion; plain string/number values yield
  no candidates so shell default behavior kicks in. See
  [Shell Completions](completions/shell-completions.md).

Install with `claudine completions <shell>` — regenerate and reinstall
after a Claudine upgrade that changes the callback wiring. The hidden
`claudine __complete` subprocess always tracks the running binary, so
the completion candidates themselves never go stale. Users
who installed an older `COMPLETE=<shell>` snippet continue to reach the
legacy completion path on every shell until they regenerate. See
[completions/shell-completions.md](completions/shell-completions.md) for the full install
matrix, supported token shapes, and the open-questions list.

## Direct Composition

Direct composition takes a Markdown file, composes it through Darkmatter, and sends the composed content as a prompt to an agentic CLI. Composition does not rewrite the source; lifecycle actions and the provider may mutate files.

Prepared direct and inline prompts use plain Markdown. Generated components
such as `::file-links` retain their Markdown lists and portable links; internal
render-tree metadata is removed before a dry-run preview or provider delivery.
For example, two directives produce two independent listings:

```markdown
### Modes

::file-links ./modes/*.md

### OSC

::file-links ./osc/*.md
```

```sh
claudine compose @commit.md
claudine compose --codex @commit.md
```

Steps:

1. **Resolve** — resolve the file reference using `biscuit-file::FileReference`. A bare **implicit** path (`foo.md`, `dir/foo.md`) resolves from the source document's directory first, then the repository root; an **explicit** `./`/`../` path resolves from the source directory only; `@` is a magic-root search, `&` pins to the repository root, `^` searches package root then package-area root then repository root, `~/` is the user's home, `vault:` a configured vault, `%` a recursive modifier, and absolute paths resolve to themselves. Relative references inside the document may not leave its **tree root**: the repository it is in, else a configured vault, else the anchor of the argument that opened it. A prompt opened as `claudine compose "~/.claudine/prompts/x.md"` (quoted, so the shell leaves the `~`) outside any repository has `~` as its tree root, so `../../shared.md` reaches `~/shared.md` while a link out of the home directory is an error. Opened by absolute path or `@x.md`, it has no anchor and nothing bounds its relative links. See Darkmatter's [File Trees](../../../darkmatter/docs/transclusion/block-transclusion.md#file-trees)
2. **Initialize and compose** — for live staged documents, bootstrap shell-free frontmatter, reject initialization shell actions, run `initialize`, and reread before body discovery; then audit and compose through Darkmatter (see [Documents That Declare `initialize`](#documents-that-declare-initialize))
3. **Prepare** — extract the effective (composed) frontmatter; this is the single source of truth for all downstream decisions
4. **Select provider** — choose which agentic CLI to use (see Provider Selection below)
5. **Execute** — run a non-interactive session (or interactive with `-i`) through the wrapper-grade pipeline

The composed prompt is sent to the provider. Output streams to the terminal with Markdown-to-terminal rendering in non-interactive mode.

> **Deferred lifecycle keys.** The Prepare stage composes every frontmatter key *except* the seven lifecycle event keys and the loop configuration (`initialize`, `start`, `success`, `blocked`, `failure`, `cancelled`, `finalize`, `loop`). Those keep their authored `{{ … }}` spans raw in `effective_frontmatter`; Claudine interpolates them through Darkmatter a **second time, at event-time**, so they can read the runtime globals (`err`, `timing`, `current`) and the live document state. See [lifecycle.md — When Lifecycle Properties Interpolate](flow-control/lifecycle.md#when-lifecycle-properties-interpolate). Shell commands (positional `shell: "…"` or key/value `command:`) also undergo condition-blind preflight: exact approvals freeze resolved bytes; typed template approvals preserve the authored shape and fill values at dispatch.

## Inline Composition

Inline composition uses the `prompt` frontmatter property as the request and
launches the agent **on the document itself**: the agent is told the file's
native absolute path, writes the requested body (and any requested frontmatter)
into that file, and returns a short summary as its final response. This restores
the 2026-03-17 file-aware flow.

```sh
claudine inline-compose @research.md
claudine inline-compose --claude @research.md
```

Steps:

1. **Resolve** — resolve the file reference
2. **Validate permissions** — confirm read + write access to the file
3. **Launch validation** — for live staged documents, initialization and the stabilized reread precede this verdict (see [Documents That Declare `initialize`](#documents-that-declare-initialize)). Schema pre-validation is judged at `SchemaPhase::Launch`:
   a missing `required; eager` property is collected or fails exactly as for
   `compose`; an eager-only property remains optional, while a
   required-but-not-eager property may stay absent (the agent supplies it, the
   completion verdict enforces it) and renders as *deferred* in the launch
   report. A present value is always type-checked against its declared type.
   A `null` the document itself writes for a required-but-not-eager property
   is a placeholder for the agent and is deferred like an absent value: with
   `foo: string(required)` and `foo: "{{ spec ? spec : null }}"`, a run
   without `spec` starts, and the completion verdict refuses it if `foo` is
   still `null`. A `null` a caller supplies (`foo=null`) is a value and fails
   the `string` type before the agent starts. Only the spot that still
   holds `{{ … }}` or `$( … )` text waits for composition, so in
   `counts: [three, "{{ fm.x }}"]` against `number[]` the launch fails at
   `/counts/0` while the template's own element is judged once rendered.
   Before `start`, a deferred property the agent may leave unset is a
   warning unless the authored `prompt` names it; an inline launch never
   refuses over one (see
   [Inline prompts: naming the property](#inline-prompts-naming-the-property)). The intrinsic `prompt`
   verdict comes **after** this step, so a `--set`, positional `prompt=…`, or
   interactively collected eager `prompt` satisfies the gate and becomes the
   delivered prompt without being written to the file.
4. **Compose** — first confirm the closure will be able to stamp the document
   (see [Launch-time baseline check](#launch-time-baseline-check)), then
   compose the effective `prompt` through Darkmatter and wrap it: a header naming the document (`**Document:** \`{native absolute path}\``,
   never JSON-escaped, plus a property table — type expression, present/absent at
   launch, required/optional at completion — when a `$schema` is declared), the
   composed prompt, and the guardrails from `.claudine/inline-compose.md` (a
   shipped default migrates to the current text; a customized file is kept and
   may use `{document_path}`). A customization that still says not to edit the
   source produces a warning naming the file and migration, but the run
   continues and Claudine never overwrites it. The warning is the event
   `config/invalid-value` with `detail.reason: retired_guardrails` and
   `detail.consequence: preserved`, located at the guardrails file. The guardrails name the three closure-owned
   properties (`prompt`, `hash`, `last_updated`), the direct write-and-re-read
   duty, the schema type duty, the plain-scalar rule (a `#` in a value the
   agent writes is kept as text, so a comment needs a quoted value or its own
   line), and the two-to-three-paragraph summary contract.
5. **Prepare** — retain the launch-resolved schema and launch report
   (`PreparedComposition::launch_schema`) and the inline guard (native path,
   pre-run text, pre-run `Simple` hash) so the completion verdict never resolves
   the schema again.
6. **Select provider** — choose the agentic CLI
7. **Write grant** — launch in the narrowest posture that can write the document
   (`cli/src/commands/wrap/write_grant.rs`): Claude `--permission-mode
   acceptEdits`, Codex `--sandbox workspace-write`, Gemini / Qwen
   `--approval-mode auto_edit`/`auto-edit`, Antigravity `--mode accept-edits`,
   Goose `GOOSE_MODE=auto`, OpenCode an `external_directory` allow overlay, Kimi
   / Pi nothing beyond scope. A document outside the workspace adds the
   provider's additional root (`--add-dir` / `--include-directories`); Kilo has
   none and refuses. An explicit deny (`--permission-mode plan`, `--sandbox
   read-only`, `GOOSE_MODE=chat`, `OPENCODE_PERMISSION` edit deny, …) refuses
   before spawn and is never widened to bypass. The effective posture is part of
   the `permission_mode` facet the retry/resume compatibility key compares.
8. **Execute** — run the provider session
9. **Closure** — the agent is the writer, so Claudine reads the file back and
   reconciles it (`composition::closure::reconcile_inline_artifact`). No provider
   output is parsed:
   - The document on disk is the deliverable. Its body is cleaned in memory, then
     compared with the guard's baseline under Darkmatter's **non-strict** `Simple`
     body hash (leading/trailing whitespace and blank lines ignored, internal
     whitespace significant). A trimmed-empty or unchanged body is refused and
     nothing is stamped or written.
   - **Repair.** A top-level key the agent added or changed whose value is a
     single-line plain scalar that YAML would misread is wrapped in double
     quotes, keeping its whole text (comment or blank lines under the key do
     not make the value multi-line): `title: Fix: colons` becomes
     `title: "Fix: colons"`, and `note: see issue #42` becomes
     `note: "see issue #42"` (the `#` is text, not a comment). A value that
     contains `: ` or ` #`, ends with `:`, or starts with a reserved indicator
     (`%`, `@`, or a backtick, which begin no YAML form) is quoted. Numbers,
     booleans, nulls, unchanged keys, and the owned properties are never
     touched, and neither is a value whose first character starts another YAML
     form — a quoted or block scalar (`"`, `'`, `|`, `>`), a flow collection
     (`[`, `{`), an anchor, alias, or tag (`&`, `*`, `!`), a comment (`#`), or
     `- `, `? `, `: ` — whether or not it is valid. A malformed one is refused,
     not saved as text: `added: "half" quoted`, `added: [a, b`, and
     `added: {k: v` each fail on their own line, naming the key and the form
     they started, and the agent can close the form or quote the whole value.
     The whole frontmatter is then parsed again. A duplicate key, bad nesting,
     a missing closing `---`, or anything else outside that repair fails with
     `output/invalid-value`. A failure handler can read `err.location.file`
     and any proven `err.location.line`. When the comparison proves that the
     agent wrote the line, `err.detail.agent_edit` is `true`. The rollback below
     restores the baseline.
   - The three closure-owned nodes (`prompt`, `hash`, `last_updated`) are
     restored textually from the pre-run snapshot with Darkmatter's
     `restore_properties_text`. One warning is printed per property the agent
     touched; this is never an error. Every other frontmatter byte the agent
     wrote is the deliverable and is kept — the 2026-09-01 drift-restoration
     semantics are inverted, because on-disk changes are now the product of the
     run rather than interference with it. A restoration that would change
     the value of any other property is refused with
     `CompositionError::InlineArtifactEditFailed` and nothing is written: for
     example, when the agent anchored `hash: &h …` and added `mirror: *h`,
     restoring the original `hash` line would silently re-point `mirror` at an
     earlier `&h` declaration.
   - **Encode.** Every string value the agent added or changed (compared by
     value, so reformatting does not count; inside a new list or mapping, every
     string) that contains `{{` or `$(` is replaced in place by a Darkmatter
     literal token, `"{{!data:v1:<base64url>}}"`. The next run decodes it to
     the agent's exact text as data, so `summary: fixed {{…}} parsing` never
     becomes a template or a command. Other values stay readable YAML; an
     unchanged value, including a token stored by an earlier run, keeps its
     bytes; mapping keys are never encoded. A value that must be encoded but
     has no exact source span (an anchor, alias, tag, `<<` merge, plain
     flow-collection item, or nested sequence) is refused with the same
     `InlineAgentFrontmatterRejected` error; the document is never encoded
     wholesale. Tools that read the YAML file directly see the token, not the
     text; see [Values an agent writes](frontmatter-properties.md#values-an-agent-writes)
     for the on-disk contract and how to edit a token by hand.
     - Only those two sequences are gated, because they are the only way
       Darkmatter reads frontmatter text as an instruction. `note: see #42` or
       `count: 3` stays exactly as the agent wrote it.
     - List items are compared **by position**. An agent that inserts an item at
       the front of an authored list changes every later index, so an authored
       `{{ … }}` item that shifted is treated as the agent's, encoded, and stops
       being a template. Append to a list whose items are templates, or keep
       templates out of lists an agent edits.
     - A clipped (`|`) or kept (`|+`) block scalar that ends the frontmatter is
       stored as composition reads it: Darkmatter trims the frontmatter block
       before parsing, so the value has no final newline there, and the token
       holds exactly that value.
   - The agent's semantic top-level changes (addition, replacement, deletion;
     value-preserving reformatting is not a change) travel out as a
     `FrontmatterDelta` for the completion instance, with tokens decoded. Owned
     properties are excluded from it.
   - A non-mapping root that survives the repair, or a frontmatter shape
     `restore_properties_text` cannot edit, fails with
     `CompositionError::InlineArtifactEditFailed` without modifying the source.
   - `last_updated` is set to today's date (local time, `YYYY-MM-DD`), `hash` is
     stamped, and the file is written atomically exactly once.
   - The agent's final response is a summary for the caller; it never reaches the
     document.
10. **Completion verdict** — see [Completion Verdict](#completion-verdict).

### Launch-time baseline check

The closure's last act is to restore the owned properties and stamp `hash`
and `last_updated` into the document's text (step 9). Some documents can never
be stamped that way, and finding out only after the agent has worked wastes
the run. So every inline preparation first rehearses that stamp on the
document as read: it restores the owned properties from the document into
itself, stamps the result with the closure's hash options, and throws the
result away. Nothing is written.

When the rehearsal fails, the run is refused with
`CompositionError::InlineBaselineUnstampable` (code the typed cause classification),
rendered under the header *inline baseline not editable* with the document's
path and Darkmatter's reason. The refusal comes before composition, so:

- no frontmatter `$(…)` command or `::shell` directive runs;
- `.claudine/inline-compose.md` is not created or migrated;
- no provider launches;
- the document is byte-for-byte unchanged.

Shell approval runs earlier, but it only discovers and approves commands; it
does not execute them. A document that declares `initialize` is checked on its
stabilized reread, so its `initialize` stack has already run by then.

The usual cause is frontmatter whose top-level keys are all indented. It is
valid YAML, but Darkmatter's text-preserving editors need keys at column 0:

```markdown
---
  prompt: Summarize the release notes.
  phase: 2
---
```

```text
frontmatter root mapping is indented by 2 spaces; text-preserving edits
require top-level keys at column 0 (run `md clean --save <file>` to fix)
```

Run [`md clean --save`](../../../darkmatter/docs/cli/clean.md#indented-root-mappings-yamlroot-indentation)
on the document to move the keys to column 0 without changing their values,
then run `inline-compose` again.

A malformed stored `hash` value fails the same rehearsal, so it is now
refused at launch with this error, naming the `hash` property, instead of
failing after the agent has run. Replace or delete the value, then run
again.

The check applies wherever inline preparation happens: an ordinary run,
`--dry-run` (which reports the refusal as an error without editing anything),
loop iterations, sequence steps run inline, and `retry`, `resume`, and
`proxy` re-entry. `compose` and `sequence` documents composed directly never
stamp their source and are not checked.

**A later loop iteration baselines on the live file.** An `inline-compose`
loop uses its document twice. Its prompt, lifecycle, and schema come from the
read the loop kept at startup (see
[Which read a loop keeps](#which-read-a-loop-keeps)), but the file is also the
deliverable. Each later ordinary iteration therefore reads the file once,
before any composition effect, and uses those bytes for this rehearsal, the
body hash, and the closure's change detection, repair, and rollback. A
`retry` or `resume` of that iteration keeps the same baseline. An iteration
whose agent leaves the file as the previous iteration left it fails with
*document not updated*, and the previous iteration's edit stays in place.
A file that cannot be read at that point fails the iteration with
`CompositionError::InlineArtifactUnreadable`, naming the path, before anything
is composed.

Passing the check only says the document was editable when the run started.
If the agent writes frontmatter the closure cannot edit, for example by
indenting the keys itself, the closure still refuses it and the
[guard](#the-inline-guard-and-rollback) restores the original bytes.

```mermaid
flowchart TD
    prep[Inline preparation] --> rehearse{Rehearse baseline stamp}
    rehearse -- fails --> refuse[Refuse: InlineBaselineUnstampable<br/>nothing composed, run, or written]
    rehearse -- passes --> compose[Compose prompt and guardrails]
    compose --> agent[Agent edits the document]
    agent --> closure{Closure validation}
    closure -- accepted --> stamp[Restore owned properties, stamp, write once]
    closure -- refused --> restore[Restore the original bytes]
```

### The inline guard and rollback

The guard captured at step 5 is **operation-level**: it is taken once from the
read the provider actually runs against (after the staged boot, so an
`initialize`-time rewrite is part of the baseline), retained across every
`retry`/`resume` of that document, and never carried across a `proxy` — a
hand-off ends the run, and the target's own run captures its own baseline.

It restores the captured text atomically, before failure handling, on a non-zero
provider exit, an interrupt/exit 130, a post-`start` launch failure, a closure
edit failure, frontmatter the agent wrote that cannot be repaired or encoded
(`InlineAgentFrontmatterRejected`: malformed YAML, bad nesting, or a duplicate
key, a duplicate owned key included), and an empty or unchanged body. A
rollback stamps nothing — the document goes back with the `hash` and
`last_updated` it had before the run. A *completion-schema* failure is the
deliberate exception: the artifact stands, because discarding the agent's work
to protect metadata the author can add by hand is the wrong trade. An
uncatchable process kill cannot promise rollback and is the documented limit.

Restoration is silent when it works; the run never claims it put the document
back. When it fails, the initiating diagnostic still decides the terminal signal,
the `err.*`, and the exit code, and a typed
`CompositionError::InlineRollbackFailed` (code `system/file/not-writable`) renders beside
it naming the path and the I/O detail.

Body-change evidence is operation-level for the same reason. Once an attempt
writes a meaningfully changed body, a later metadata-only `retry`/`resume` of the
same document is judged on its schema rather than refused as unchanged — a
rollback clears the evidence, because the document is the baseline again. An
empty body is refused regardless of evidence.

### Completion Verdict

One passive check (`composition::completion::complete_active_document`) decides
`success` versus `failure` for **both** composition modes. It is the last check
in the producing slice: caller inputs, `initialize`, `start`, the provider, and
the inline closure have all had their opportunity.

```
initialize → launch validation → admission check → start → provider → inline closure → verdict → success | failure → finalize
```

The admission check is described in
[Checking a deferred property before launch](#checking-a-deferred-property-before-launch).

| Check | `inline-compose` | `compose` |
|---|---|---|
| Body changed meaningfully and is non-empty (non-strict `Simple` body hash) | required | not applicable |
| Owned-property restore warnings | reported | not applicable |
| Retained `$schema` at `SchemaPhase::Completion` | live effective frontmatter **plus** the agent's on-disk delta and closure stamps | live effective frontmatter, unchanged |

- `evaluate_completion(schema, instance, body_evidence, path)` is pure: no
  composition, coercion, expression or shell execution, schema re-resolution, or
  filesystem work. The schema it judges is the one retained at stabilized launch,
  so a run cannot weaken its own contract by editing `$schema` mid-run; the
  edited declaration governs the next run.
- Transient `--set`, positional `key=value`, sequence state, and `proxy.with`
  inputs satisfy the schema exactly as they do everywhere else in Claudine, and
  are still never written to the source. An owned property the file does not
  carry is *not* an absence: a caller-supplied `prompt` that was deliberately
  never persisted still satisfies completion.
- `compose` performs no source read or write at completion, so the agent's
  edit to the file on disk does not count until a later read (a `retry`,
  `resume`, or the next run). Launch collects only `required; eager`
  properties, so a `compose` run reaches an unsatisfied requirement when a
  deferred property was never supplied, or when a lifecycle effect removed
  or replaced a valid value.
- Problems render through the same `SchemaStatusReport` the launch report uses,
  in schema declaration order, so both ends of a run look alike. A property that
  is present and valid prints as satisfied, so the author sees the whole schema
  and not only the failures.
- A failed verdict carries `output/empty` (`err.detail.reason` is
  `body_empty`), `output/unchanged` (`body_unchanged`), or
  `output/invalid-value` (`completion_schema`, with `err.detail.problems[]`
  carrying each problem's `property`, its `kind` of `missing` or `invalid`,
  and a `reason` token such as `missing_required`; there is no per-problem
  message, because the code's template writes the sentence. A key the schema
  does not declare, or has removed, is its own problem whose `property` is
  the key's dotted path (`settings.keeep`), with `suggestions` naming the
  declared key it most likely meant or `replacement` quoting the schema's
  `removed(…)` text),
  fires `failure` **before** `success` can run, and enters ordinary recovery:
  `retry`, `resume`, and `proxy` recover it exactly as they recover a provider
  failure. The process exits non-zero only when none of them does.
- The verdict routes the flow; it does not police the hooks. A `success` or
  `finalize` stack may still write to the document, including its frontmatter,
  exactly as before — and keeping the closure stamp coherent afterwards remains
  the author's responsibility.
- A schema is validated **per composition**: once per sequence step and once per
  loop iteration. A document that needs a property to accumulate across steps
  must not declare it `required`.

#### When a required property is due

A property declared `required` must be present and valid when the
completion verdict runs. Only a property declared `required; eager` must
also be present at launch, where Claudine collects it from the caller or
refuses with `parameters/missing` (see
[Required vs Optional](#required-vs-optional)). Everything else that runs
before the verdict can supply a required, non-eager property:

```mermaid
flowchart LR
    Init["initialize<br/>and stabilized reread"] --> Launch["launch validation<br/>(eager inputs collected)"]
    Launch --> Compose["compose the prompt"]
    Compose --> Admit["admission check"]
    Admit -->|certainly missing| Blocked["blocked → finalize"]
    Admit --> Start["start"]
    Start --> Agent["agent runs"]
    Agent -->|compose| Verdict["completion verdict"]
    Agent -->|inline-compose| Closure["inline closure<br/>(agent's edits merged)"]
    Closure --> Verdict
    Verdict -->|pass| Success["success"]
    Verdict -->|"fail: output/invalid-value"| Failure["failure"]
```

| Writer | Counts for the verdict |
|---|---|
| A caller's `key=value`, `--set`, a sequence task's `with:`, a `proxy` or `retry` overlay | yes |
| A `set` in `start`, or a frontmatter action in `start` that writes this document (`set_frontmatter`, `delete_frontmatter`, …) | yes |
| The document's own file, as the stabilized reread finds it after `initialize` (for example, an `initialize` `set_frontmatter` on the document) | yes |
| A `set` in the `initialize` of a document with no `loop:` | no: its writes end with the event |
| The agent's edit to the document's frontmatter | `inline-compose` only; under `compose` it is read by a later attempt or run |
| A write in `success` or `finalize` | no: it runs after the verdict |
| A write in `blocked` | no: a blocked attempt does not continue |

The prompt is composed **before** `start` runs, so a value that `start`
sets is not there yet when the body reads it. Give the body a fallback:

```markdown
---
$schema:
  revision: string(required)
start:
  - set: { revision: ready }
---
Revision: {{ revision || '(pending)' }}
```

The agent receives `Revision: (pending)`, and the verdict sees
`revision: ready` and passes. When the prompt needs the real value, declare
the property `required; eager` so the caller supplies it before launch.

A document can also leave a **launch placeholder**: a whole-value
`{{ … }}` it writes for a required, non-eager property may render `null`,
and launch then treats the property as not yet supplied rather than as a
wrong type:

```yaml
$schema:
  owner: string(required)
owner: "{{ spec ? frontmatter(spec, 'owner') : null }}"
```

Without `spec`, the run starts and something before the verdict must set
`owner`. A `null` a caller supplies (`owner=null`) is still a value and
fails the `string` type at launch. A value with text around its template
(`"{{ ctx.repo_root }}/notes.md"`) or a whole-value `$( … )` always renders
to something, so it counts as present at launch and is judged by its type.

The placeholder belongs to whoever supplied the winning value. In a
sequence, a task's document inherits the sequence's values beneath its own:

| The task's document writes | The sequence holds | At launch |
|---|---|---|
| `owner: "{{ null }}"` (or any expression rendering `null`) | `owner: parent` | the document's expression wins: a placeholder |
| `owner: null` | `owner: parent` | the sequence's `parent` is used |
| `owner: null` | `owner: null` | the sequence's `null`: fails the `string` type |

A task's `with: {owner: null}` and a `key=value` setter are the caller's
values too, and fail the type the same way.

#### Checking a deferred property before launch

Before `start`, each attempt runs an **admission check**: it reads the
stabilized values, the launch schema, and the document's lifecycle, and
asks whether each required, non-eager property can still be valid at the
verdict. It runs no action, expression, or command to find out. A `retry`,
a `resume`, and an adopted `proxy` target each run it again with their own
values, and a `prep` target runs its own.

| What the check finds | `compose` | `inline-compose` |
|---|---|---|
| A supplied value, or a writer on every path before the verdict | runs | runs |
| The property may be missing or invalid: a write behind a `when:`, a write to a target only known at run time, a value a later action may delete or replace | warning, then runs | warning, then runs |
| The property is certainly missing and nothing before the verdict can supply it | refused before `start` | warning, then runs |

Both the warning and the refusal are
`■ … Required Prompt Property (output/required-property)`, shown at the
line that declares the property, with that line marked: the key under
`$schema` (in a root union, the key in the alternative the document can still
match), or, for a property a referenced schema file declares, the `$schema`
line or list entry that names the file. A sequence's refusal before its first
task points at the declaration in the prompt it names. A run is never
refused when it could leave before its verdict (`skip`, `proxy`, `break`,
`error`, `retry`, `resume`, or `defer` in `start`) or when its `failure` or
`finalize` holds a `retry`, `resume`, or `proxy` it still has budget for,
since that recovery could supply the value. A value that is certainly
*invalid* is a warning, never a refusal.

A refused attempt launches nothing and `start` does not run. The refusal
fires the document's `blocked` event, then `finalize`, with:

| Field | Value |
|---|---|
| `err.code` | `output/required-property` |
| `err.detail.property` | the top-level property, as declared |
| `err.detail.problem` | `missing` or `invalid` |
| `err.detail.certainty` | `certain` or `possible` |

```yaml
---
$schema:
  revision: string(required)
blocked:
  - when: "err.code == 'output/required-property'"
    then:
      - warn: "Pass {{ err.detail.property }}=<value>, or set it in start."
---
Review revision {{ revision || '(pending)' }}.
```

`claudine compose review.md` prints the refusal, runs this `blocked`, and
exits without launching the provider; `claudine compose review.md
revision=r42` runs. `blocked` cannot `retry` or `proxy` (see
[`blocked` cannot recover](flow-control/lifecycle.md#blocked-cannot-recover)).
A `prep` target that is refused runs its own `blocked`, and the caller's
`failure` sees the failed `prep` with the same `err.code`. In a sequence, a
target that an entry event calls and that is certain to be refused stops the
run before its first task instead (see
[Sequences → Container inputs and prompt inputs](flow-control/sequences.md#container-inputs-and-prompt-inputs)).

#### Handling a failed completion

A run the admission check let through can still fail its verdict. That
failure fires `failure` with `output/invalid-value` (`err.detail.problems[]`,
described above), where a recovery can repair the value and run again:

```yaml
---
$schema:
  revision: string(required)
failure:
  - when: "err.code == 'output/invalid-value'"
    then:
      - set_frontmatter: ["./doc.md", "revision", "fixed"]
      - retry: 1
---
Revision: {{ revision || '(pending)' }}
```

Because this `failure` can still `retry`, the first attempt only warns,
launches with `Revision: (pending)`, and fails its verdict. The retry
rereads `doc.md`, composes `Revision: fixed`, and passes. See
[What survives a retry or resume](flow-control/flow-control-reference.md#what-survives-a-retry-or-resume).

#### Inline prompts: naming the property

An `inline-compose` agent can write the document's frontmatter itself, so
inline launch never refuses over a deferred property. It warns about one
that may be missing or invalid unless the authored `prompt` names it as a
whole token. Tokens are split on every character other than a letter,
digit, `_`, or `-`, and compared case-sensitively, so `release-id` and
`provide` do not name `id`:

```yaml
$schema:
  summary: string(required)
  score: number(required)
prompt: "Review the page and set `summary` in its frontmatter."
```

This warns about `score` only. The mention is a hint about what the agent
was asked to do: the verdict still requires both values. Only the
document's own `prompt` counts; a caller's `prompt=` replacement does not.

### `hash` property (auto-stamped)

Every successful `inline-compose` closure stamps a Darkmatter `Simple` content
hash into the `hash:` frontmatter property as part of the same atomic write
that persists the body.

- **Format** — `<16-hex-fm>-<16-hex-body>` (for example,
  `hash: a1b2c3d4e5f60718-9a0b1c2d3e4f5061`).
- **Kind is forced to `Simple`** — even if the document previously held a valid
  `structured` or `detailed` hash, the next `inline-compose` run normalizes it
  to the `Simple` shorthand.
- **Textual write-back** — the managed hash and `last_updated` nodes are edited
  in the reconstructed source text. Unmanaged authored frontmatter and the
  replacement body are not reserialized through a YAML emitter.
- **Self-reference stability** — `hash` and `last_updated` are excluded from the
  frontmatter segment when the hash is computed, so re-running `inline-compose`
  on an already-stamped, otherwise-unchanged document does not perturb the
  stored value. You can verify this with `md hash --diff <file>`, which exits
  `0` when the file matches its stored hash.
- **Malformed existing hash** — if the source file contains a malformed
  `hash:` value, the run is refused at launch by the
  [baseline check](#launch-time-baseline-check), before anything is composed
  or launched. The closure keeps its own `CompositionError::InlineHashMalformed`
  check, which fails before any write and leaves the file untouched.
- **Unwritable `last_updated`** — if `last_updated` carries a YAML anchor
  (`&name`), alias (`*name`), or tag (`!tag`), or holds a list or mapping, the
  date cannot be stamped without changing other values, so the closure fails
  the same way and writes nothing. A single value that cannot be rewritten on
  one line, a block scalar (`|`, `>`) or a plain or quoted value continued
  across lines, is refused the same way. An ordinary date is stamped whether
  it follows the key or sits alone on the line below it, and comment or blank
  lines under it, such as an indented `# set on save`, are kept byte for
  byte. The same happens if the edited frontmatter
  would no longer parse, or if replacing the `hash` node would change the
  value of any other property (an alias to an anchor declared on the hash,
  where an earlier declaration reuses the same anchor name, would otherwise
  resolve to that earlier value).

This behavior is implemented by [`reconcile_inline_artifact`] in the closure
module, using `inline_hash_options`, `restore_properties_text`, and Darkmatter's
`Markdown::stamp_baseline` with `Change::Known`, which parses the stored hash,
plans the save, and writes `hash` and the UTC `last_updated` in one step.

[`reconcile_inline_artifact`]: ../../lib/src/composition/closure.rs

### Inline steps of a YAML sequence file

A YAML sequence file with a top-level `prompt` runs each body step as
inline-compose, like a Markdown inline sequence. A YAML file has no body, so
the whole file is the document's frontmatter, and the agent's work is the
edits it makes to that mapping. The closure keeps the file YAML:

```yaml
# seq.yaml before the run
kind: sequence
prompt: "Step {{ seq.name }}."
status: draft
sequence: [first, second]
```

When the agent changes `status` to `done` during step `first`, the closure
writes the same file back with every authored line unchanged and the two
stamps added as ordinary YAML keys. No `---` fence is added:

```yaml
kind: sequence
prompt: "Step {{ seq.name }}."
status: done
sequence: [first, second]
hash: 0ba3d05d212f0d8a-ef46db3751d8e999
last_updated: 2026-10-20
```

Step `second` then rereads a valid YAML file. The other rules are the same as
for a Markdown document, with these differences:

- **The deliverable is a change to the mapping.** A step passes the body check
  when the agent changed, added, or removed a property other than `prompt`,
  `hash`, and `last_updated`. A file the agent left alone, or changed only in
  layout, comments, or the owned properties, fails as `unchanged`. A file it
  emptied fails as `empty`. In both cases nothing is written and the guard
  restores the original bytes.
- **Owned properties are restored in place.** An edited `prompt` gets its
  authored text back, as in Markdown, and a restore warning is reported.
- **No Markdown cleanup.** The agent's YAML is kept as written. Markdown
  cleanup would change YAML lines, for example by adding blank lines around
  lists.
- **A file with its own document marker is refused at launch.** A YAML file
  with a line that is only `---` or `...` cannot be edited as one mapping, so
  the [baseline check](#launch-time-baseline-check) refuses it as
  `InlineBaselineUnstampable` before anything runs.

A dry run previews such a sequence and writes nothing. A YAML sequence whose
steps name Markdown prompt files (`prompt: ./task.md`) is not inline at the
root: those Markdown files are the documents written, and the YAML file is
never stamped. JSON and JSON5 files cannot be run as a sequence root, so they
never reach this write.

### Inline Conventions


- **`prompt`** (required) — the prompt text; composed through Darkmatter before execution
- **`last_updated`** — auto-updated by Claudine on each successful write
- **`hash`** — auto-stamped Darkmatter `Simple` content hash on each successful write (see [`hash` property (auto-stamped)](#hash-property-auto-stamped))
- **`agent`** — optional provider hint (see Provider Selection)
- **`policy`** — content freshness policy (**planned**; not read today)
- **`blast_radius`** — list of source files that trigger re-generation when changed (**planned**; not read today). This is not the `blast-radius` list, which `claudine blast-radius` reads today to flag a document when the code it names changes; see [Blast Radius](./blast-radius.md#naming-code-in-a-document)

### Inline-Compose / Sequence Mismatch

A document that authors **both** a non-null `prompt` and a non-null `sequence`
defines an *inline sequence*: each sequence state is meant to invoke an
inline-compose operation using the `prompt`. Running such a document with
`inline-compose` would execute the prompt once, ignoring the sequence — so
`inline-compose` rejects it and directs the user to `claudine sequence`
instead.

```yaml
prompt: |-
  How do you say "{{seq.name}}" in Italian?
sequence:
  - name: Hello
  - name: Goodbye
```

Detection rules:

- The mismatch triggers when the **authored** frontmatter has a `prompt` key
  whose value is not `null` **and** a `sequence` key whose value is not `null`.
  Value type and validity are never inspected — empty strings, empty lists,
  scalars, mappings, and other wrong-type-but-non-null values all count.
- `prompt: null`, `sequence: null`, or an absent key does **not** trigger the
  mismatch; ordinary `inline-compose` validation continues.
- Detection reads authored frontmatter only. Command-line `key=value` overrides
  and `--set` neither create nor suppress the mismatch.

The check runs **before** prompt-property validation, schema processing,
override application, composition, provider selection, and execution, so it is
fully fail-fast: no shell commands run, no provider launches, and the source
file is never mutated. Malformed frontmatter retains its existing
`FrontmatterParse` diagnostic, which takes precedence because no reliable
frontmatter keys are available to inspect.

The diagnostic is `command/invalid-value` with `err.detail.reason` set to
`inline_compose_sequence`, so a `failure` handler can match it with
`when: "err.detail.reason == 'inline_compose_sequence'"`. Its message names the
command, the authored `sequence` key that makes the document an inline
sequence, and the remedy, `claudine sequence`; it identifies the resolved
document (OSC8-linked when supported). It uses the shared document entry and
shows an authored source line only when its location is proved; see
[Document diagnostics](#document-diagnostics-and-source-excerpts).

### Where a sequence's rows come from

`claudine sequence` turns the rows of a document's `sequence:` into steps
with Darkmatter's list renderer, the one `load_data` uses for a
`kind: list` file. An inline list in the frontmatter and the same rows
moved into their own `kind: list` file produce the same steps: string
shorthand (`- Hello` is `{ name: Hello }`), `template:` defaults filled in
the order written, the generated `id`, `index`, `count`, `is_first`, and
`is_last`, and a `$state` check of each finished row:

```yaml
# greetings.yaml
kind: list
template:
  language: Italian
list: [Hello, Goodbye]
```

```yaml
---
prompt: |-
  How do you say "{{seq.name}}" in {{ seq.language }}?
sequence: ./greetings.yaml
---
```

Writing `template:` and `sequence: [Hello, Goodbye]` in the frontmatter
instead gives the same two steps.

A referenced `kind: sequence` file is not a list: it still runs as a
sequence document with its own values and events. See
[Sequences → Reading a whole file](flow-control/sequences.md#reading-a-whole-file-list-sequence-document-or-data)
for the three ways a file is read, and
[How a list is normalized](flow-control/sequences.md#how-a-list-is-normalized)
for the rules.

## Whole-Value Frontmatter Expansion Is Executable State

A frontmatter value whose trimmed content is *exactly one* expansion form —
either a single `{{ ... }}` interpolation span or a single `$(...)` shell
expression — is not ordinary text. It is executable state that downstream
pipeline stages (and the provider prompt) consume as a resolved value, so it
must parse and resolve successfully. Such a value must never leak into the
effective frontmatter as raw expansion syntax.

- **Whole-value `{{ ... }}` interpolation** must parse and evaluate
  successfully. A parse failure (e.g. the malformed `spec_path: "{{ dirname(review) + '/spec.md') }}"`)
  or an evaluation failure aborts composition with a precise
  `Interpolation parse failed` / `Interpolation evaluation failed` diagnostic
  naming the frontmatter key — **regardless of enclosing group failure policy**. An absent
  document property is not a failure: a bare `{{ missing }}` resolves to
  `null`, and no `||` fallback is needed to make it legal.
- **Whole-value `$(...)` shell expansion** must parse and expand when
  frontmatter shell expansion is enabled. If shell expansion is explicitly
  disabled, the `$(...)` value is deferred unchanged. When enabled, a value
  that still trims to a whole-value `$(...)` candidate after the expansion pass
  is rejected as a leak.
- **A stored literal token is data, not executable state.** A value such as
  `summary: "{{!data:v1:…}}"` (written by the inline closure or a lifecycle
  frontmatter effect) decodes to its text and is never evaluated or run, even
  when that text is exactly `{{ x }}` or `$(echo X)`. See
  [Values an agent writes](frontmatter-properties.md#values-an-agent-writes).

This strictness is scoped to whole-value expansion only. **Mixed strings**
(`"prefix {{ x }} suffix"`, `"literal $(echo ok)"`) and **body prose**
interpolation use the default strict behavior; a group’s `fail_fast: false`
handles leg failures and does not relax interpolation validation. The enforcement lives in Darkmatter composition; see
[Frontmatter Interpolation](../../../darkmatter/docs/inline/fm-interpolation.md)
and [Frontmatter Shell Expansion](../../../darkmatter/docs/inline/fm-shell-expansion.md).

## Document diagnostics and source excerpts

`compose`, `inline-compose`, and `sequence` show document failures and
warnings as entries on stderr. The same finding uses the same entry in a
real run and a dry run, while the dry run keeps its document or task headings,
grouped `not checked` lines, and summary. For example, an unclosed expression
in a prompt produces:

```text
■ Error: Malformed Expression (expression/malformed)
┃
┃ The expression `title +` is not valid expression syntax, so it cannot be evaluated.
┃
┃ The expression ends early, where the parser expected expression. Complete it: an
┃ operator needs a value after it, and every opening bracket needs its closing one.
┃
┃ doc.md
┃
┃ ▶ {{ title + }}
┃   ^^^^^^^^^^^^^
```

An entry shows its recorded severity, title, and code, then the message its
code's template writes: what happened, the remedy, and any text quoted from
outside, such as the parser's words above. There is no separate `hint:`
line. Evidence and the file follow, never a line or column number. Where the
template places an excerpt of the authored site, the entry shows those lines
under the file name, with `▶` on each line of the problem and the exact text
highlighted (or underlined with `^^^` without color); see
[Excerpts an event message places](darkmatter/docs/errors/README.md#excerpts-an-event-message-places).
The lines come from source already retained by the run; rendering
never reopens the file. A lifecycle handler's `err.message` and the JSON
record hold the message without those lines. Paths and source text are literal text, and a proven
location is linked when stderr supports hyperlinks. Colors and width follow
stderr; a pipe, `--plain`, or `NO_COLOR` uses the same layout without styling.

A caller's setter, a task's `with:`, an inserted construct, or a position known
only in transformed text gets no excerpt of the document line it replaced.
An unavailable source line does not hide the location. These entries replace
the wider frontmatter appendix on document-command failures; legacy library
`BlockError` rendering remains available to callers.

The report code is separate from the typed failure a lifecycle handler
receives. For example, a wrapped expression failure can show
`expression/malformed` while `err.code` keeps its existing Claudine
code. Match the typed code in `when:`, never the terminal message. See
[Error architecture](error-architecture.md#findings-one-record-for-a-report)
for the mapping and an example selector.

Usage errors, application configuration failures, provider runtime failures,
provider model requirements, interactive-session restrictions, approval
prompts, progress, and lifecycle-authored messages keep their own output. A provider failure that names a prompt is still a provider failure.

## Prepare-time warnings

Unknown expression functions and unknown `ctx.*` references detected during
prepare emit non-fatal did-you-mean warning entries to stderr, suppressed by
`--silent`. String literals and code fences do not trigger the `ctx.*`
diagnostic because it is parsed from the interpolation AST, not a raw text
scan.

A failure the document tolerates, such as a missing `::file` target under
`ignore_invalid: true`, is a warning entry that retains the reference,
resolution evidence, and remedy. The real run can continue and launch the
provider; a dry run retains its warning verdict and starts nothing.

A schema trigger skipped as invalid is one the typed cause classification
warning entry per trigger, once per invocation even though loops, retries,
and repeated schema checks discover it again. It is also suppressed by
`--silent`. See [When a trigger is invalid](schemas.md#when-a-trigger-is-invalid).

## Provider Selection

Use `--provider claude` or its shorthand `--claude` to supply `agent` to a Markdown document. `--model sonnet` supplies `model` the same way. The document sees these values in `fm`, and `--set` or a positional setter for the same key produces an argument error.

```sh
claudine compose review.md --claude --model sonnet
claudine compose review.md agent=claude model=sonnet
```

Both commands give the document the same caller values. In a data sequence, the selection flags supply root fallbacks instead. See [Choosing a provider for each step](../cli/sequence.md#choosing-providers).

A single installed match in the effective `agent` value resolves automatically.
When the value leaves a choice, an interactive terminal opens an inline picker.
The configured `preferred_agent` seeds the picker. A headless invocation or
`--silent` returns the diagnostic for the unresolved agent.

### Frontmatter `agent` and `model`

Both `agent` and `model` accept a single string or an ordered list:

```yaml
agent: [gemini, codex, claude]
model: gemini-2.5-pro
```

With an `agent` list, Claudine chooses the first installed provider. Claudine forwards a selected frontmatter `model` to the provider, which decides which IDs it accepts. A list-valued `model` resolves to the first nonempty entry the catalog recognizes, or the first nonempty entry if it recognizes none. When the resolved frontmatter model is outside the provider's expected offerings (for OpenCode that baseline is the `opencode/*` aggregator ids, so any provider configured in `opencode.jsonc`, such as `minimax/…` or `zai-coding-plan/…`, qualifies), composition prints one `warning: [model] …` naming the value and the provider, suppressed by `--silent`, and launches with the value unchanged. `--dry-run` resolves the same way without printing the warning.

### Model Resolution

Claudine checks these tiers for the selected provider, in order. Tiers 1, 4,
and 5 read the document's `model` value, which is decided by the same
[precedence as every other property](flow-control/flow-control-reference.md#precedence);
the environment tiers sit between them.

| Tier | Inputs |
| --- | --- |
| 1 | An explicit model for this document. First the invocation's model: `model=…`, `--set '{"model": …}'`, or `--model` on `compose`, `inline-compose`, or a Markdown sequence. It applies to every document the run reaches, including called sequences and `prep` and `proxy` targets, and outranks a `with.model`, including `with: {model: null}`. Then, with no invocation model, the immediate call's `with.model`, for that one target. |
| 2 | The selected provider's declared model environment variables, in [catalog order](./provider-metadata.md#what-we-capture). |
| 3 | The generic `MODEL` environment variable. |
| 4 | The document's effective `model`: its own authored value or a runtime `set` it made, else the model it inherits from its caller's live state. A child's own `model` beats an inherited one, and a `with.model` forwarded from an earlier hop arrives here as an inherited value. |
| 5 | Fallbacks: `default-values.model` (including `--model` on data sequences), nearest declaration first, then the schema default if still unset. A task's defaults come before its owning sequence's defaults. |
| 6 | The provider's [configured default model](./default-models.md), read passively. |

For example, with `CLAUDE_MODEL=sonnet`, `claudine sequence jobs.yaml
--model opus` supplies a Tier 5 fallback, so Claude uses `sonnet`.
`claudine sequence jobs.yaml model=opus` supplies Tier 1, so Claude uses
`opus` for every task, including one whose `with:` names or clears a model.
Without an invocation model, a task's `with.model` is Tier 1 for that task,
and `with: {model: null}` clears the document's model, its own and the
inherited one, so resolution continues at the environment tiers.

An empty `model` (`''`, `[]`, or a list holding only empty strings) is a
value like any other: written in the document, it replaces the inherited
model at Tier 4 but names no model, so resolution continues with the later
tiers. The caller's model is never used in its place; only `model: null` or
no `model` at all lets the inherited one through.

```yaml
# seq.yaml: model: big            # task.md: model: ''
# the task launches with no `--model big`; MODEL, the provider's
# configured default, or no model at all decides
```

An invocation model used to yield to a task's `with.model`; it no longer
does. To give individual tasks different models, leave the model off the
command line, or use a data sequence's `--model` fallback, and set the model
on the owning document or in the task's `with:`.

A target reached by `proxy` or `prep` inherits its caller's `model` when it
leaves its own unset, independently of `agent`. A failover target that
authors a different `agent` should author its own `model` too, or the
caller passes `with: {model: null}`; see
[Lifecycle — Recover from a usage cap](flow-control/lifecycle.md#recover-from-a-usage-cap-by-switching-providers).

`ctx.model` holds the resolved name, or `default` when no source
supplies one. Dry runs show the tier and source, including each task's
prediction in the JSON `models` array. Launch logs preserve the
selection and its source even when the provider supplies its own default.

Claudine forwards Tiers 1–5 through the provider’s model flag when it
has one. It decides
whether to forward a Tier 6 model after the launch's overlay has been
materialized. It forwards Tier 6 when the provider requires a model in
non-interactive mode or the overlay redirects the provider away from its
native configuration. For example, a Codex composition with MCP can
require forwarding even without `--repo`. An explicit provider model
argument after `--` owns the native value, suppresses duplicate argv,
and is identified in the redacted forwarding notice. Claudine exports
generic child `MODEL` only for a forwarded model and uses the value
forwarded to the provider. The display label `default` stays in
`ctx.model` and the report.

### Providers That Require a Model in Non-Interactive Mode

OpenCode requires a model for non-interactive launches. Claudine also checks
OpenCode's local configuration through `get_default_model`, for example the `model` key
in `~/.config/opencode/opencode.jsonc`. A malformed candidate produces
`config.provider_default_unreadable` once per source while lookup continues.
When the lookup and the other sources yield no model, including a native
option such as `-- --model=opencode/model`, the run reports
`agent/missing`.

The entry lists ways to supply a model. If the prompt selected the
provider with `agent`, its authored location identifies that key:

```text
■ Error: Model Selection Is Missing (agent/missing)
┃
┃ OpenCode needs a model in a non-interactive run, and none was given. Pass
┃ `-m <model>`, add `model:` to the prompt's frontmatter, or configure a
┃ default model in the provider's own settings.
┃
┃ These environment variables can also name the model:
┃
┃ - `OPENCODE_MODEL`
┃
┃ plan.md: provider: from `agent`
```

The refusal's code is `agent/missing`, with `err.detail.reason` set to
`model_required`, the provider's display name in `err.detail.provider`, and
the variables that can name a model in `err.detail.env_vars`. A sequence task that meets it fails
with the same code, so a `failure` handler can react to it; see
[Sequences — a task that cannot launch](flow-control/sequences.md#a-task-that-cannot-launch).

### Shorthand Flags

The [argv normalizer](./argv-normalization.md) turns shorthand such as
`--cl` into `--provider claude`. On `compose` and `inline-compose`,
provider and model flags supply `fm.agent` and `fm.model` as caller
values. A Markdown sequence uses the same rule. A data sequence puts
the flags in its root `default-values`. Combining a selection flag
and a setter for the same key (including a null setter) reports
`command/invalid-value` and exits 2.

### Provider auto-approval with `yolo`

Set `yolo: true` to request the provider's native permission bypass for a prompt:

```yaml
---
agent: codex
yolo: true
---
Commit the staged files.
```

For Codex this disables approvals and sandboxing, allowing Git to write a
linked worktree's metadata outside the workspace. Other providers use their
native YOLO mode, subject to their supported session modes.

`--yolo` (or `CLAUDINE_YOLO=true`) takes precedence: it requests the bypass
for every launch of the invocation, even from a document that authors
`yolo: false`. Without it, the document's effective `yolo` decides; `false`,
`null`, or an unset value does not enable bypass. Other types are rejected.
The active document's setting is re-read for retry, resume, and proxy launches.

**YOLO never approves a shell command.** It controls the provider session
only. Claudine's own shell commands (`::shell`, `$( … )`, lifecycle `shell`
and shell-valued `set`) still need approval by your rules, a saved choice, or
a prompt on a terminal, with or without YOLO. See
[YOLO and unattended runs](pre-flight-checks.md#yolo-and-unattended-runs).

**`yolo` passes down.** Like any other property, a called document inherits
its caller's `yolo` (a sequence task, a `proxy` or `prep` target, and a
`::file` transclusion), unless it authors its own. From highest to lowest:

1. `--yolo` or `CLAUDINE_YOLO=true`, for the whole invocation
2. the call's `with: { yolo: … }`
3. the called document's own authored `yolo`
4. the caller's `yolo` at the point of the call

To keep one called document supervised under a `yolo: true` caller, have it
author `yolo: false`, or turn it off at the call:

```yaml
# pipeline.yaml
kind: sequence
yolo: true
sequence:
    - name: implement
      prompt: ./implement.md      # authors no `yolo`: launches with the bypass
    - name: rulings
      prompt: ./rulings.md        # authors `yolo: false`: stays supervised
    - name: summary
      prompt: ./summary.md        # whatever it authors, this call turns it off
      with: { yolo: false }
```

A child that authors `yolo: true` keeps it under a `yolo: false` caller. A
child's `yolo: null` takes the caller's value, while `with: { yolo: null }`
clears it, leaving only a `default-values` entry or schema default to fill
it. A document whose value should go no further declares
`yolo: boolean(isolated)` in its own `$schema`; the documents it calls then
inherit nothing (see
[Isolation is the sender's decision](flow-control/flow-control-reference.md#isolation-is-the-senders-decision)).
A transcluded `::file` child launches nothing, so for it the inherited value
is only something its body can read.

### The `--interactive` and `--no-interactive` Flags

`-i` / `--interactive` forces an **interactive provider session**; `--no-interactive` forces a **non-interactive provider session**. Both flags control the session mode, not provider selection, and the composed prompt is still prepared first before being passed to the provider.

Session interactivity is resolved from (highest to lowest precedence):

1. `--no-interactive` CLI flag
2. `-i` / `--interactive` CLI flag
3. `interactive` as the document composes it: a caller's `interactive=`
   setter (or `--set`), else a sequence task's `with: interactive`, else the
   document's own `interactive` frontmatter property (`true` / `false`)
4. Default: non-interactive

For example, `claudine compose plan.md interactive=true` runs an interactive
session even though `plan.md` says nothing about it, and
`claudine compose plan.md --no-interactive` runs a non-interactive one even
when `plan.md` says `interactive: true`.

`--interactive` and `--no-interactive` are mutually exclusive; clap rejects `-i --no-interactive` at parse time. The `interactive` frontmatter property is honored by `compose`, `inline-compose`, and the documents a sequence's `prompt:` tasks run; `claudine sequence` rejects `interactive: true` in the sequence document itself, under every flag, because a sequence is serial automation: remove the key, then choose the session mode per run with `--interactive`/`--no-interactive` or per task.

An interactive session cannot launch in two cases. Each is refused before the
provider starts, with its own code, and a [dry run](#dry-run) reports the
same refusal as an error:

| Code | When | Example |
| --- | --- | --- |
| `agent/unsupported` | an inline composition (`inline-compose`, or a sequence task whose document has a `prompt:`) runs interactively on a provider that cannot capture the final assistant message the new body is written from (every provider but Codex today) | `inline-compose` of a document with `agent: goose` and `interactive: true` |
| `session/conflict` | the session is interactive and a wall-clock or step-silence timeout was asked for, by `--timeout`/`--step-timeout`, by the frontmatter's `timeout`/`step_timeout`, or by `CLAUDINE_TIMEOUT`/`CLAUDINE_STEP_TIMEOUT`; the built-in step-silence default never conflicts | `interactive: true` with `timeout: 5m` |

`err.detail.interactive_source` says where the interactive mode came from
(`frontmatter` for the document, a setter, or `with:`; `interactive_flag` for
`--interactive`), and the remedy the message gives follows it. The refusal's
block also says who supplied each setting it names: the document's key at its
line and column, the caller (the flag, an `interactive=` setter, a timeout's
environment variable), the sequence that runs the task (its `with:`), a
lifecycle `set` earlier in the run, or the `proxy` or `retry` action whose
`with:` reached the document. A handler reads the same suppliers from
`err.detail.interactive_origin` and, for `session/conflict`,
`err.detail.timeout_origin` (each a `file`, `key`, `line`, and `column`, or a
`supplier`). A dry
run shows the same setting origins and remedy:

```text
■ Error: Conflicting Session Settings (session/conflict)
┃
┃ `--timeout` cannot apply to an interactive session, which never ends on a
┃ timer.
┃
┃ Drop the timeout, or run it non-interactively (`--no-interactive`, or
┃ `interactive: false`).
┃
┃ plan.md: interactive: from `interactive`
┃ plan.md: timeout: from `timeout`
```

A sequence's `failure` handler tells the two refusals apart by code:

```yaml
failure:
  - when: "err.code == 'session/conflict'"
    then:
      - say: "the review step cannot run interactively with a timeout"
```

`-i` written beside `--timeout` or `--step-timeout` on the command line is a
usage error instead: clap rejects it at parse time with exit `2` and its
usage message, in a dry run too.

### The `--exclude` Flag

`--exclude <PROVIDER>` removes a provider from automatic selection (repeatable). Explicit flags (`--codex`, etc.) override exclusions.

## Dry Run

`--dry-run` checks a document and previews what it composes, without
running anything. It is available on `compose`, `inline-compose`, and
`sequence`. Use it before a real run, or in CI, to see every problem at
once:

```sh
claudine compose release.md --dry-run             # report on stderr, preview on stdout
claudine compose release.md --dry-run > body.md   # keep only the preview
claudine sequence plan.md --dry-run --json        # one JSON report for a script
```

Use the diagnostic's source to find the input to edit. For `inline-compose`,
an authored `prompt: null` or `prompt: [review]` needs a string such as
`prompt: Review this draft.`. If the document omits the property, you can
supply it with `prompt='Review this draft.'` on the command line. When a
valid string composes to nothing, edit the value named by the error. For
example, add unconditional text to `prompt:`, a caller's `prompt=` setter,
or a sequence task's `with.prompt`. The report labels excluded block lines
relative to the inline prompt. For `compose`, edit the Markdown body.
When both `prompt:` and `sequence:` have non-null values, the document runs
with `claudine sequence`. An inline-compose dry run reports this as
`command/invalid-value` and points to `sequence:`.

The report keeps a row for each failed inclusion. For example, two
`::file ./child.md` directives produce two rows for a missing reference in
that child. Each row points to the reference in the child, and its trail
identifies the parent inclusion when the source is known.

### What it does not do

A dry run is passive. Whatever the YOLO setting, it:

- runs no command: `$( … )` values, `::shell` lines and blocks, and sequence
  `shell:` and `side_effect:` tasks are skipped, and no approval is asked for;
- fires no lifecycle event, follows no `proxy`, and runs no `prep` target or
  loop pass (a sequence check still reads a literal `prep` or `proxy` target
  of an entry event to judge its required properties, see
  [Sequences → Container inputs and prompt inputs](flow-control/sequences.md#container-inputs-and-prompt-inputs)); a file the document's own `initialize` creates
  (`ensure_file: [gen/notes.md, "…"]`, a `{{ … }}` target resolved from
  the document's values) and that does not exist yet, or whose contents
  it changes (an append or a frontmatter rewrite), is read as known only
  at launch: an inclusion, `$schema`, `load_data`,
  `file_exists`, `find_files`, or another reader whose verdict the write
  changes is a not-checked row, not a missing file or a verdict on its
  current bytes. A known write can also add a section to the document
  itself. For example, `set_frontmatter: [./release.md, epilogue, ./notes.md]`
  in `release.md`'s `initialize` leaves that epilogue unchecked even when
  the author has yet to declare it
  (see [Files the root's `initialize` creates](flow-control/sequences.md#files-the-roots-initialize-creates));
- does not know what the document's own `initialize` will `set`. A document
  with a `loop:` composes every pass, the first included, with those values
  over its own and over a `key=value` setter, so each check that reads an
  assigned key (an interpolation, a `::block` condition, a section, an
  inclusion, or its schema) is a not-checked row. With the document below,
  the real run composes `./new.md`, so the dry run reports no missing
  `./old.md`. Without `loop:`, the `set` does not reach the composition and
  the dry run judges `./old.md`:

  ```markdown
  ---
  initialize:
    - set: { part: ./new.md }
  part: ./old.md
  loop:
    while: "false"
  ---
  ::file {{ part }}
  ```
- launches no provider and asks no question (no agent picker, no
  missing-input prompt, no provider review screen);
- writes nothing: no configuration file is created or migrated, no cache or
  approval record is stored, and `inline-compose` never edits the file;
- probes nothing: a function that would start the login shell, send network
  packets, or query a provider's API (`has_alias`, `ping`, `pr`, …) is not
  called.

Expressions and the functions that only read (`file_exists`, `::block
when=`, `::map`, `::filter`) evaluate as in a real run, and local files are
read. Since nothing is launched, the preview renders `current.claudine_pid`
as the dry run's own process ID and `current.agent_pid` as `null`, as a real
run's composed body does. A remote read (`::file`, `::code`, `load_data`, a `$schema` slot) is
fetched when the configured `network` permission allows its host, and
stored in no cache; under `network: deny` it is the same refusal a real run
reports; under `network: ask` no request is sent and the read is a
not-checked row ("needs network approval"), since a dry run asks nothing.
Each file and URL is read once per dry run, however many of its checks
(inputs, inclusions, preview) and tasks read it, so every finding judges the
same bytes: a prompt, an included file, a `$schema` file, and a referenced
sequence file are each opened once; see [`claudine sequence` → Dry run](../cli/sequence.md#dry-run).

Whatever needs one of those effects is left as written in the preview,
marked `[not evaluated in a dry run]`, and reported as a not-checked row,
while everything that does not depend on it is composed as usual. Anything
else that reads such a value (a `::block` condition, an interpolation, a
`::map`/`::filter` collection, kept whole) is marked the same way:

```text
release.md
  ℹ not checked: frontmatter value (needs the output of `git branch
    --show-current`, which a dry run does not run)
```

### What it checks

Each prompt is prepared exactly as the real command prepares it: references,
`$schema` and missing inputs, removed or misspelled keys, the provider, a
model the provider requires, and the refusals of an interactive session
(see [the `--interactive` flags](#the---interactive-and---no-interactive-flags)).
The session is interactive or not by the same flags, setters, `with:`
values, and prepared frontmatter the real run reads (after interpolation and
schema defaults), so `claudine compose plan.md interactive=true --dry-run`
does not ask OpenCode for a model, a `$schema` default of
`interactive: true` does not either, and `inline-compose` of an
`interactive: true` Goose document is an error. The timeouts are judged on
their prepared values too: `timeout: "{{ duration }}"` in an interactive
session is the same conflict as `timeout: 5m`, and an invalid duration is
refused at its field (see
[Timeouts → What is refused before launch](timeouts.md#what-is-refused-before-launch)).
Every other setting Claudine reads from the prepared document is judged the
same way, by the schema check the run makes before it starts the provider:
`mode: true`, or `choice: true` with `mode: "{{ choice }}"`, is
`parameters/invalid-type`, `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing`, `parameters/missing-file`, `parameters/removed`, `parameters/unknown`, `system/file/not-readable` at `mode`, as are `exit_expressions: 5`, a
`description` list, and a lifecycle action's argument of the wrong type
(`length: [true]`); an `exit_expressions` rule the runaway guards cannot use
is `config/invalid-value` (see
[Timeouts → Configuration surface](timeouts.md#configuration-surface)).
A failed prompt preview still reports launch settings the early schema can
judge. For example, `mode: true` beside a body containing `{{ 3 / 0 }}` produces
a schema finding at `mode` and an expression finding in the body. A known
schema default also still applies. An OpenCode prompt with
`interactive: boolean(default(true))` in its `$schema` keeps its interactive
session mode when the body fails to preview. A setting that still depends on
rendering leaves the checks that use it marked `not checked`.
When the document's own `initialize` rewrites `interactive`, a timeout, or
any of these settings, the checks that read it are `not checked` (for
example ``not checked: launch control `mode` ``), except that a timeout a flag
or `CLAUDINE_TIMEOUT`/`CLAUDINE_STEP_TIMEOUT` requests still conflicts with
an interactive session. The provider is chosen by the same rules a real run uses,
and its finding lists each source it read, in order:

```text
release.md

  ■ Error: Agent Selection Is Missing (agent/missing)
  ┃
  ┃ Nothing selects a provider here.
  ┃
  ┃ Add `agent: <provider>` to `release.md`, or run with `--provider
  ┃ <provider>`.
  ┃
  ┃ The places read for a provider, in order:
  ┃
  ┃ - release.md agent: not set
  ┃
  ┃ A non-interactive run fails here.
```

A handler or a script reading `--json` gets the same list as
`detail.consulted`: one `{source, state, value}` entry per place, where
`state` is `not_given`, `not_set`, `chosen`, `at_launch`, or `unusable`.

The chosen provider is also what the document composes with, as in a
real run: `env.AGENT`, `env.MODEL`, `ctx.agent`, and `ctx.model` name it,
and `env.YOLO` is the bypass the launch would request: `true` under
`--yolo` or `CLAUDINE_YOLO=true`, else the document's effective `yolo`,
including a value it inherits or receives through `with:`. The dry run reads
that value from frontmatter alone, running nothing; when it cannot be read
before launch and the invocation did not request the bypass, what reads
`env.YOLO` is `not checked`. A Goose document
whose body sits under `::block when="env.AGENT == 'goose'"` is previewed;
under `ctx.agent == 'claude'` it is an empty prompt in both runs. When no
provider is chosen before launch (the picker asks), what reads them is
`not checked`.

Before it composes, a real run walks the document to approve its
commands, and the dry run makes the same walk. That walk refuses a
command or inclusion whose shape depends on a value it cannot evaluate as
composition will, whatever the value is: here `topic` holds a shell
probe, so `::file ./{{ topic }}.md` is an error entry (`shell/failed`, `shell/malformed`, `shell/not-approved/non-interactive`, `shell/not-approved/rejected`, `shell/timed-out`,
titled "Shell Command Shape Is Not Known Before the Run") in the dry run and stops the real run with exit
`1`. A literal `topic`, or one supplied with `--set`, is not refused.

```markdown
---
topic: "{{ has_alias('zz') }}"
---
::file ./{{ topic }}.md
```

A run the walk stops never composes, so the preview's composition warnings
are not reported beside that error.

An empty prompt reports which block conditions were false when they explain
the entire empty result. When composition yields no text and the cause is
broader, add text to the Markdown body, `prologue:`, or `epilogue:`.
For example, if a prologue contains only an interpolation that yields nothing,
add an unconditional line to the body or write text in the prologue.
In inline composition, write prompt text in the value that supplied the
prompt, such as `prompt: "Review this draft."`.

A required, non-eager property is not a missing input. The dry run runs the
same [admission check](#checking-a-deferred-property-before-launch) a real
run makes before `start`, from the document's values and lifecycle, and
reports each finding as one `output/required-property` row at the
property's declaration in `$schema` (in a root union, the alternative the
document can still match). For a property declared in a referenced schema
file, the row points at the document's `$schema` line, or at the list entry
that names the file, and names the file's declaration as a related location:

| Finding | Severity | Exit |
|---|---|---|
| A `compose` prompt, run directly or as a sequence task or body step, whose property is certainly missing, so a real run refuses it | error | `2` |
| Any other finding, including every `inline-compose` finding | warning | `1` |
| A property the run writes before this prompt (an earlier task, an enclosing container's event, or the document's own `initialize` rewriting its file) | ``ℹ not checked: completion of `…` `` | unchanged |

```text
prompt.md

  ■ Error: Required Prompt Property (output/required-property)
  ┃
  ┃ The required property `revision` is missing at completion. Supply it at
  ┃ launch, set it in a lifecycle action that runs before completion, or mark
  ┃ it eager so the caller is asked for it.
  ┃
  ┃ prompt.md
  ┃
  ┃   agent: goose
  ┃   $schema:
  ┃ ▶     revision: string(required)
  ┃       ^^^^^^^^^^^^^^^^^^^^^^^^^^
  ┃   ---
```

A writer the dry run can see settles the property: the same `prompt.md` with
`start: [{ set: { revision: ready } }]`, or run with `revision=ready`, checks
clean. A `set` in the `initialize` of a document with no `loop:` does not
supply the property (its writes end with the event), so the dry run grades
it as the real run's refusal. What `initialize` writes to the file on disk,
or assigns in a looping document, is known only at launch, so that property
is reported as not checked instead of graded.

The dry run fires no `initialize`, while the real check runs after it. A
document whose `initialize` always `skip`s or `proxy`s never reaches that
check, so it gets no row; one whose `initialize` does so only under a
`when:` the dry run cannot decide gets a warning instead of an error:

```yaml
---
$schema:
  revision: string(required)
initialize:
  - skip        # the real run ends here: no admission check, no launch
---
Review revision {{ revision }}.
```

On a terminal, a choice a real run would ask for (no provider, several
listed providers installed, a missing input it can prompt for) is a warning;
without a terminal it is an error, since the real run fails there.

What every prompt of the run shares is reported once, under the root
document, never repeated per task: a configuration file that does not load
(Claudine's, or `~/.darkmatter.yaml`), an invalid `permissions` setting
(`network: aswk` is an error even for a prompt that reads nothing remote,
and a remote read it refuses names that setting as its related location), a
schema trigger that fails to load, the repository's retired inline
guardrails, a launch directory whose repository or folder cannot be
read, and a `--timeout`, `--step-timeout`, or `--stall-timeout` value that
is not a duration (`--timeout abc`), which a real run refuses before it
starts. An absent or `null` setting takes its default and is no finding. The
check goes on with the defaults after a Claudine configuration error. See
[`claudine sequence` — Dry run](../cli/sequence.md#dry-run) for each case.

A sequence is read the way its preflight reads it, and a problem in one task
does not hide the problems in the others. See
[Sequences — Dry run](flow-control/sequences.md#dry-run) for what happens to
each kind of task.

### Output and exit status

- **stderr**: the report, with finding entries grouped by document or task, ending with a
  summary such as `Dry run found 1 error and 0 warnings; 1 check not run.
  Previewed 1 of 1 task.`
- **stdout**: each composed preview, the prompt the provider would receive.
- `--json` (only with `--dry-run`) prints one JSON report (`file`,
  `outcome`, `diagnostics`, `summary`) on stdout instead, and nothing on
  stderr. Classified diagnostics carry `code`, `severity`, and `message`. `location`
  includes any proven authored position. Scripts can select findings by
  `code` and read their typed `detail`.
- The exit status is `2` for errors, `1` for warnings alone, and `0` for a clean or informational report. Each failure appears in the report as a finding.
- A refused command line, such as `--json` without `--dry-run`, also exits
  `2`, with its usage message on stderr and no report or JSON.

`--silent` grades unresolved provider choices as errors even on a terminal, as a silent run would fail there.

`--dry-run-shell` was removed; it is a usage error with or without
`--dry-run`:

```text
error: `--dry-run-shell` was removed. Dry runs skip commands.
  hint: use `--dry-run` to check and preview, or run the command without it
```

To see what a command does, run the document.

## Schema Validation

Composition documents can declare a `$schema` in their frontmatter to constrain the property values that drive the prompt. Schema processing is anchored on Darkmatter's `SimplifiedSchema` and runs as a stage inside the existing `Resolve → Pre-Flight → Prepare → Select → Launch → Closure` pipeline — between override application and shell expansion. The wrapper layer translates Darkmatter's structural failures into typed claudine errors so users see actionable reports instead of a generic compose failure.

### Claudine's Trigger Schemas in the Launch Verdict

The launch verdict judges a document by its **effective schema**: Claudine's
trigger schemas (`claudine.yaml`, `inline-compose.yaml`, and `sequence.yaml`)
plus any other matching trigger schema, under the document's authored
`$schema`. A document with no `$schema` is still checked: a lifecycle stack,
`loop`, `agent`, `model`, timeout, or linking key with the wrong shape blocks
the launch.

A template schema (one whose `{{ … }}` slots read files or URLs) resolves
through the same schema-slot session the document was composed with, so the
verdict judges the snapshot composition already approved: a read the
captured `permissions` (or the network permission) allow resolves without
asking, one they do not is `schema/not-approved/non-interactive`, and a URL
read under `network: deny` is `schema/not-approved/rejected`, exactly as
`md compose` decides it.

```yaml
---
prompt: "review the diff"
start:
    - shell: { cmd: "git status" }   # the long form's key is `command`
---
```

`claudine compose` of this document fails launch validation at
`/start/0/shell`, and no provider is launched. The report names the action's
path and echoes the offending value (`{"cmd":"git status"}`); it does not yet
single out the unknown key. [Schemas](schemas.md) describes the eight schema
files, what they check, and how a document reaches them.

The rules:

- **A Claudine control is never dropped.** A property whose winning
  declaration comes from a Claudine trigger is a *Claudine control*. An invalid
  one fails the launch at every phase, even though it is optional; Claudine
  never scrubs it and runs without the author's intended actions.
- **Authored application values keep drop-and-warn.** An optional, non-eager
  property declared in the authored `$schema` and holding an invalid value is
  still dropped with a warning (see [Required vs Optional](#required-vs-optional)).
  A file inside an object the caller supplied is the exception: the launch leaves
  it to composition, which reads it from the launch directory and fails the run
  if it is missing there.
- **A caller's `$schema` replaces the authored one.** With
  `--set '{"$schema": {"topic": "string"}}'`, the launch, the dry run, and
  composition judge the document by the caller's declaration, as `md compose`
  does, and the authored one is never loaded, so one that cannot be prepared
  does not fail the run.
- **The authored `$schema` applies last and takes ownership.** Redeclaring a
  property in `$schema` replaces the trigger's declaration, so the authored
  type and cleanup rules apply instead. This can weaken Claudine's type; the
  lifecycle parser still enforces what can run.
- **Selection adds no required inputs.** The trigger payloads declare nothing
  required. Both `compose` and `inline-compose` keep `SchemaPhase::Launch`,
  exactly as described below.
- **Two decisions still read only the authored `$schema`:** which argument
  tokens are setters ([type-aware ownership](argv-normalization.md#type-aware-ownership)),
  and which caller values are eager files to complete before `initialize`
  ([Provided Partial File References](#provided-partial-file-references)).
  Claudine's payload never turns `model=x` into a setter.
- **`initialize` still runs first.** For a document that declares
  `initialize`, the verdict is reached on the stabilized reread (see
  [Documents That Declare `initialize`](#documents-that-declare-initialize)).
  A failing verdict fires `blocked` and `finalize`; `start` and the provider
  never run. A lifecycle stack the parser cannot read fails earlier still,
  before `initialize`, because the bootstrap parses every stack.
- **A deferred operand waits for its event; a malformed one does not.** A
  whole-value `{{ … }}` template in a generated verb's argument
  (`ensure_file: "{{ target }}"`) passes the verdict, and its evaluated value
  is bound to the verb's signature when the event runs. A literal mistake
  beside it, or a template that does not parse (`"{{ 1 + }}"`), fails the
  launch (see
  [Deferred values and what happens at the event](schemas.md#deferred-values-and-what-happens-at-the-event)).
- **Retired spellings report the migration.** When a document fails the
  verdict and its lifecycle uses a removed spelling, the error is the parser's
  `RemovedGrammar` with its replacement, not a bare schema mismatch.
- **Fresh reads use the same verdict.** Retries, resumes, proxy targets, and
  sequence steps re-read their document through it.
- **An invalid trigger file is skipped, not fatal.** A discovered trigger that
  cannot be used (a bad envelope, or a payload or import that fails to load)
  contributes nothing to the effective schema; the valid triggers still
  apply. Claudine records it before the authored `$schema` resolves, so every
  preliminary check and the launch carry it, and prints one
  the typed cause classification warning entry per trigger per invocation,
  before an unrelated error if the launch then fails.
  It is never a composition error. A `$schema` naming a trigger file still
  fails (see
  [When a trigger is invalid](schemas.md#when-a-trigger-is-invalid)).
- **The schema is frozen at launch.** The inline completion verdict judges the
  effective schema resolved at launch, trigger payloads included. An edit to
  `$schema` or to a schema file during the run takes effect on the next run.

```mermaid
flowchart LR
    I["initialize<br/>(when declared)"] --> V{"launch verdict:<br/>trigger payloads<br/>+ authored $schema"}
    V -- "invalid Claudine control" --> B["blocked → finalize<br/>no start, no provider"]
    V -- "invalid authored optional" --> D["drop with a warning,<br/>retry once"]
    D --> V
    V -- valid --> S["start → provider"]
```

The `claudine` binary embeds the eight schema files, so this holds for an
installed binary with no checkout. A schema file on disk with the same name
wins over the embedded copy; see
[How a Document Reaches the Schemas](schemas.md#how-a-document-reaches-the-schemas).

### Caller File Provenance and Materialization

One rule decides where a relative file value resolves from: **the file that
authored it**.

| Value | Resolves from |
|---|---|
| a caller setter (`key=value`, `--set`) | the launch directory |
| a prompt task's `with:` | the sequence document that wrote the task (one a root `sequence:` names included), or the `kind: task`/`kind: group` file that wrote it |
| a `proxy.with:` or `prep.with:` | the document whose lifecycle holds the directive, not the target |
| a `retry.with:` | the retried document itself |
| a value inherited from a caller | the file that supplied it, through any number of calls; a runtime `set` value resolves beside the document that wrote it |
| a row written in a list file or selected with `-> items` | that file, for explicit `./` and `../` paths |
| the document's own frontmatter | the document |

Where a document and its caller both contribute leaves to one mapping, each
leaf resolves from its own supplier: a caller in `router/` passing
`inputs.spec: ./spec.md` and a child in `tasks/` authoring
`inputs.notes: ./notes.md` read `router/spec.md` and `tasks/notes.md`.

Opening a repository through a symbolic link preserves that rule. If
`workspace/root.yaml` calls `tasks/review.yaml`, `with: {notes: ./notes.md}`
in `tasks/review.yaml` resolves beside `review.yaml` even when `workspace`
is a link to the checkout.

Each explicit caller setter retains an immutable, per-property record
containing the raw value and the file-resolution context captured at launch.
Each `with:` value carries the same kind of record, with the context of the
file that authored it, layered below the caller's: a caller setter for the
same property replaces the `with` value and its origin together. Canonical
preparation keeps these records separate from the effective frontmatter map.
Document frontmatter, schema defaults, and runtime mutation retain their own
ownership, and a `with` value is never relabeled as caller input.

Before frontmatter interpolation pass 1, Darkmatter applies the active
document's effective schema to each caller record. For a root union, the arm
the caller's values apply to decides whether a property is a file. When no
single arm applies, because several accept the values or none does, a caller
property is still materialized if every contending arm declares it as the same
kind of file: the value resolves from the caller origin whichever arm wins.
With the two-arm `features`/`fixes` schema shown under
[Provided Partial File References](#provided-partial-file-references),
`spec=fixes/x/spec.md` typed at the repository root resolves from the root even
though the prompt lives in `prompts/`. When the arms disagree (one declares
`spec: string`, another `spec: file`) or one omits the property, it stays raw
for normal schema validation, and the eager-file rewrite never re-anchors a
raw caller value on the document. A selected local `file(eager)` value resolves from
the caller origin and must identify an existing file. A selected non-recursive
lazy `file` value binds to the first ordered, lexically normalized candidate
from that same origin without checking whether it exists. Lazy HTTP(S)
references remain remote identities and are never sent through a local
candidate plan or filesystem probe. Recursive lazy references have no single
unprobed identity and fail with guidance to declare `file(eager)`.

The raw caller value remains unchanged for fresh preparation. Absent and
explicit-null properties, ordinary strings, and values a `[file, string]`
union leaves ambiguous are not materialized.

#### Spelling and identity

A materialized local file has two faces:

- its **spelling**, the text the document reads: the Git-style path from the
  root of the launch checkout, with `/` separators. A caller in
  `/work/repo/sub` who passes `spec=mod.md` reads `spec` as `sub/mod.md`;
- its **identity**, the absolute path that was selected plus the context that
  selected it. File operations use the identity, so moving the text into
  another document cannot make it name another file.

| Where the value is used | What it uses |
|---|---|
| Body prose, effective frontmatter, lifecycle messages, comparisons, string functions, shell placeholders | The spelling |
| File operands of `absolute()`, `relative()`, `file_exists()`, `frontmatter()`, `load_data()`, `link()`, and `code_link()`; lifecycle file actions; `proxy` and `prep` targets; `::file {{ spec }}` and `::code {{ spec }}` | The identity, with the checks a file selected at that site gets |
| A direct copy: a nested member or list item, a lifecycle `set`, a whole-value `with:` expression such as `spec: "{{ spec }}"` | Both: the copy keeps the identity |
| Text a string operation builds, such as `dirname(spec) + '/plan.md'` | Neither: it is new text, found by ordinary lookup from the file that wrote it |

Caller values, document values and defaults, and `with:` values that select
the same file show the same spelling. Because the spelling comes from the
launch checkout, the one that also supplies `ctx.repo_root` and the Git file
lists, a document can ask whether its input has uncommitted changes:

```yaml
$schema:
    spec: file(required;eager)
dirty: "{{ contains(ctx.dirty_files, spec) }}"
```

A linked worktree uses its own root. A file outside the launch checkout, in
a nested or separate checkout, or in a run with no checkout is spelled as an
absolute path. A caller's lazy value binds to its first planned candidate
without checking that it exists, while a document's own lazy value, such as
`out: ./out/new.md`, keeps the text it was written with and is found when
something uses it. [File References](biscuit-file/docs/topics/file-references.md)
describes how the file is selected, and Darkmatter's
[Schema Validation](darkmatter/docs/inline/schema-validation.md) gives the
complete spelling rules.

A shell placeholder receives the spelling. A command that may run below the
launch root, or anywhere else, should pass the identity instead:

```yaml
start:
    - shell: 'wc -l -- "{{ absolute(spec) }}"'
```

Pre-flight approves the same arguments the command runs with, so a command
approved by its exact text needs approving again when its rendered arguments
change. To build the path of a sibling file, start from the identity too:
`ensure_file: "{{ dirname(absolute(spec)) + '/implementation-log.md' }}"`.
A lifecycle action that stores the file in another document's frontmatter
writes a reference that selects the same file from there (`sub/mod.md`,
`&/sub/mod.md`, or an absolute path), and fails before writing, with
`system/file/unrepresentable-reference`, when no such reference exists; see
Darkmatter's [lifecycle error handling](darkmatter/docs/topics/lifecycle/error-handling.md).

#### A receiving document with a same-named neighbor

The identity is what lets a document use a file it was handed even when a
file of the same name sits beside it. Run from `/work/repo`, where both
`sub/mod.md` and `docs/sub/mod.md` exist:

```bash
claudine compose docs/receiver.md spec=sub/mod.md
```

```markdown
---
$schema:
    spec: file(required;eager)
success:
    - proxy: ./child.md
---
Review {{ spec }} at {{ absolute(spec) }}.

::file {{ spec }}
```

| In `docs/receiver.md` | Addresses |
|---|---|
| `{{ spec }}` | the text `sub/mod.md` |
| `{{ absolute(spec) }}` | `/work/repo/sub/mod.md` |
| `::file {{ spec }}` | `/work/repo/sub/mod.md` |
| `spec` as `docs/child.md` inherits it through the `proxy` | `/work/repo/sub/mod.md`, still shown as `sub/mod.md` |
| a plain string `'sub/mod.md'` written in the document | `docs/sub/mod.md`, by ordinary lookup from `docs/` |

#### Children, retries, and loops

Proxy, retry, resume, inline-compose, and sequence/task entry preserve the same
raw value and per-property origin, for caller and `with` records alike. Fresh reads rematerialize them against the
new active schema; a reused loop plan keeps its installed binding, and a
retry or resume keeps the binding while it is live.
Neither route recaptures process CWD, and a proxy target cannot re-anchor a
caller-owned value merely because it declares a different file mode.

A property a child inherits carries its identity. An explicit input (`with:`)
replaces it, along with its own origin, and outranks the child's own default
for the property under the usual
[precedence](flow-control/flow-control-reference.md#precedence); a default
the child does use resolves from the child. Writing the same text as a plain
string, such as `set: {spec: "sub/mod.md"}`, clears the identity: the value
is found again by ordinary lookup from the document that wrote it. An
`isolated` property stays with the sender unless it is supplied explicitly.

## Lifecycle Integration

Composition runs execute the full seven-event lifecycle declared in the prompt's frontmatter:

```
initialize → preparation → start → (success | failure | cancelled) → finalize
                         ↘ blocked → finalize
looping documents: finalize → loop gate (except after cancellation)
```

- **`initialize`** fires after the prompt file is resolved and frontmatter has parsed, before body discovery, shell preflight, and the schema verdict. Shell actions and bootstrap frontmatter shell expansion are forbidden regardless of approval. A `skip` control action here opts the whole document out cleanly.
- **`start`** fires after schema validation and the lifecycle shell-audit pass succeed, immediately before provider invocation.
- **`success`/`blocked`/`failure`/`cancelled`** are the terminal events. Cancellation bypasses failure recovery and the loop gate; cleanup waits for descendants and Ctrl-C exits 130. Schema-validation failures and shell-audit denials produce `blocked`; provider errors produce `failure`.
- **`finalize`** fires after the terminal event, unless `skip` ended the run or an accepted `retry`, `resume`, or `proxy` transferred control. It is never re-entered for the same attempt.
- **`loop`** is the post-`finalize` gate. Lifecycle concerns authored inside the `loop:` block run first, then the `while`/`until` condition is evaluated, then per-iteration mutations are applied only when continuing. The gate follows every iteration, including the first, so a loop always runs at least once.

Legacy prompts that only declare `start`, `success`, `blocked`, and `failure` continue to behave the same way. See [lifecycle.md](flow-control/lifecycle.md) for the full lifecycle reference, including stacks, control actions, the `err`/`timing`/`current` globals, and examples.

Each lifecycle property interpolates **when its event fires**, not during the initial compose — Darkmatter defers the seven lifecycle event keys and the loop configuration from compose-time resolution (so their `{{ … }}` spans survive raw in `effective_frontmatter`) and Claudine re-interpolates each property/action string through Darkmatter just-in-time, against the live document state plus the in-scope late-binding globals. Resolution fails closed before any side effect dispatches. See [lifecycle.md — Binding Time: Early vs Late](flow-control/lifecycle.md#binding-time-early-vs-late).

### Loop vs lifecycle interpolation

Claudine renders `{{ … }}` templates on two frontmatter surfaces: **loop action values** (`set`/`append`/`prepend`/`merge`, via `looping::actions::render_action_value`) and **lifecycle event text** (via the Darkmatter DM2 substrate `SubtreeCompose`). The loop action grammar keeps its own `set(prop, value)` operation; a Claudine lifecycle event writes `set: {property: value}` or the call `set('property', value)`, whose arguments are expressions evaluated by the same core, never rendered as templates. Both consume the *same* Darkmatter expression core — `parse` / `evaluate` / `ExpressionFinder` / `scalar_string` over an `EvaluationLookup` — so the loop renderer is **not** a second expression engine; it is a loop-specific value renderer sharing that core. A [shared conformance matrix](../../lib/src/composition/interpolation_conformance.rs) pins the overlap: literal/mixed strings, whole-value typed expansion, arrays/objects, the `fm` namespace, functions, string-literal escaping, and malformed-expression fail-closed behavior all resolve **identically** from the same input and state.

Two differences remain between the renderers:

| Concern | Loop action renderer | Lifecycle DM2 (`SubtreeCompose`) |
|---------|----------------------|-----------------------------------|
| Error on a malformed/invalid template | Contextual `CompositionError::LoopActionExpressionInvalid` carrying iteration + action index | Typed `MarkdownError::Interpolation` |
| A `{{{ … }}}` escape | Not recognized; the text passes through unchanged | Renders the literal `{{ … }}` |

Everything else is shared, and the matrix holds both engines (and the sequence
source renderer) to one missing-property table: an absent property is `null` as
a whole value and empty in a mixed string (`"x={{typo}}"` renders `"x="`), a
ternary over it takes the falsy branch, a fallback chooses the next operand, and
a bare name never reads `ctx`. Both keep a mixed string such as `"{{a}}{{b}}"`
(with `a=1, b=2`) as the string `"12"`: the inserted values are data, so the
result is never re-parsed as JSON. A malformed span or unknown function fails in
both before anything is written or dispatched.

### Loop Execution

A frontmatter `loop:` block turns the prompt into a repeating run. The first iteration runs `initialize` once; later iterations re-enter at `start` without re-running `initialize` or schema validation. Later iterations compose the document the loop kept when its first iteration was judged, not a new read of the file, so an edit to the document during a run is seen by the next run (see [Which read a loop keeps](#which-read-a-loop-keeps)). Each iteration is a composition run of its own: it captures its own `ctx`, so it observes what earlier iterations changed, and it audits the commands its own state produces. `success`, `failure`, and `finalize` fire once per iteration, and the loop condition is evaluated at the post-`finalize` gate after any `loop:` lifecycle concerns.

The condition is checked at the **end** of each iteration, against the state that iteration ran with, and the actions are applied only when the loop continues. A loop therefore always runs at least once, and a counter counts one further than it reads: `while: "n < 2"` counting from `0` runs three times. To run zero times, `skip` from `initialize`. See [Looping — Iteration semantics](flow-control/looping.md#iteration-semantics) for the full counting table.

### Authoring

`$schema` accepts the same forms Darkmatter accepts: inline `SimplifiedSchema` mappings, references to external YAML/JSON schema files (resolved through the shared `FileReference` contract — a bare implicit reference uses the prompt document's parent directory first, then the repository root; an explicit `./`/`../` reference uses the document's parent only), and root-level unions. Raw JSON Schema also validates, but it does not expose typed property metadata, so it does not feed the interactive prompts or shell completion described below.

```yaml
$schema:
  topic: 'string(required)'
  tier: 'enum(small, medium, large; required)'
  draft: boolean
  cover: "file(match('*.png'))"
```

Remote `http://` / `https://` schema references remain unsupported.

### Supplied values are never located in the document

A setter (`count=abc`), a sequence task's `with:`, a `proxy.with:` or
`retry.with:`, or a lifecycle `set` replaces the value the document writes. A failure about that
value names who supplied it, never the line it replaced: a dry-run row gives
the file alone (or the task's `with:` value where it is written), and the
live entry shows no excerpt of the document's line.

```text
$ claudine compose review.md count=abc --dry-run --json
"code": "parameters/invalid-type",
"origin": "caller",
"location": { "file": "/work/review.md" },
"detail": { "reason": "type_mismatch", "via": "setter", "property": "/count" }
```

The supplier is the one that won the key: after
`failure: [{ retry: { with: { count: abc } } }]` the retried attempt's error
says "the value came from the `retry` action's `with.count`", and after a
lifecycle `set` it says "a lifecycle `set` earlier in the run".

Without the setter, a wrong value that `review.md` writes is reported at its
line and column.

### Required vs Optional

For each property declared in `$schema`, claudine routes the validation outcome through three categories. A [Claudine control](#claudines-trigger-schemas-in-the-launch-verdict) follows the **Required** column for a present-but-invalid value whatever its declaration says, and so does a property the authored `$schema` does not declare (a root union declares none):

| Outcome                | Required                                                            | Optional                                                                                |
| ---------------------- | ------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| Present and valid      | continue                                                            | continue                                                                                |
| Present as `null`      | takes the default if one is declared; a `null` the document writes for a non-eager property is deferred at launch like a missing one; otherwise judged by its type, so `string(required)` is a hard `SchemaValidation` abort and a null-admitting type is valid | takes the default if one is declared; otherwise treated as absent (valid) |
| Missing                | for a `required; eager` property, prompt in Interactive Mode when allowed, otherwise `MissingProperties`; a non-eager one is deferred to completion ([when it is due](#when-a-required-property-is-due)) | continue                                                                                |
| Present but invalid    | hard `SchemaValidation` abort (no prompt, no recovery)              | the value is dropped from the prompt context with a warning, and composition retries once |

The drop-and-retry for invalid optionals is automatic, and each drop prints a
warning entry naming the value and why it failed:

```text
■ Warning: Invalid Value for Parameter: topic (parameters/invalid-value)
┃
┃ `topic` breaks a rule its declaration sets. Change the value so it meets
┃ the rule.
┃
┃ The validator reported: `"missing" is not one of "a"`
┃
┃ The run discarded this optional value and goes on without it.
┃
┃ It was discarded when the launch checked the document against its schema.
┃
┃ The value comes from the document's frontmatter.
┃
┃ opt.md
┃
┃ ▶ topic: missing
┃          ^^^^^^^
```

The entry's code is the one the schema problem has (here
`parameters/invalid-value`, because `missing` is not a member of the enum).
When the value has an authored location, as here, the entry shows that
location and the line as written.

When a setter or a task's `with:` supplied the invalid value, only that value
is reported (`from override`), without a document line; the value the document
writes for the same property is not blamed.

#### When one member of an optional object fails

Claudine drops whole top-level properties, never a part of one. When the
problem is a key *inside* an optional object, the warning names that key and
says which property was discarded with it. Here `settings` declares one key,
`keep`, and the document misspells it:

```yaml
---
$schema:
  settings:
    $constraints: {closed: true}
    keep: string
settings:
  keeep: x
---
```

```text
■ Warning: Unknown Parameter: /settings/keeep (parameters/unknown)
┃
┃ `/settings/keeep` is not a key the schema declares inside `settings`.
┃ Remove it, or rename it to a key the schema declares.
┃
┃ Did you mean:
┃
┃ - `keep`
┃
┃ The run discarded the optional `settings` value that holds it and goes on
┃ without it.
┃
┃ It was discarded when the launch checked the document against its schema.
┃
┃ The value comes from the document's frontmatter.
┃
┃ doc.md
┃
┃       $constraints: {closed: true}
┃       keep: string
┃ ▶ settings:
┃   ^^^^^^^^^
┃ ▶   keeep: x
┃   ^^^^^^^^^^
┃   ---
```

The location is the discarded property, and every line it spans is marked: a
real run and a dry run show the same lines. A value a caller supplied
(`--set`, a task's `with:`) is not written in the document, so its warning
names the file alone. So does a value dropped after an `initialize` handler
ran, because the handler may have rewritten the file since it was read.

The record keeps the two apart, so a script reading `--dry-run --json` can
tell what to fix from what the run lost:

| Field | Meaning | Here |
| --- | --- | --- |
| `detail.property` | the top-level property the run discarded | `settings` |
| `detail.pointer` | the JSON Pointer of the member that failed, when the problem lies inside the value | `/settings/keeep` |
| `detail.offending_properties` | every key the schema does not declare, for `parameters/unknown` | `["keeep"]` |
| `detail.suggestions` | the declared key the author most likely meant | `["keep"]` |
| `detail.replacement` | the schema author's `removed(…)` text, for `parameters/removed` | |

The same holds for the other problems a member can have. A key the schema
declares as `legacy: "removed(use keep instead)"` is a `parameters/removed`
warning at `/settings/legacy` that quotes `use keep instead`; a required key
the object lacks is `parameters/missing` at that key's pointer
(`/settings/keep`); a member that is not a usable file reference is
`parameters/malformed-path`, `parameters/missing-file`, or
`system/file/not-readable` at the member (`/settings/source`). For a wrong
type or a broken rule, the message names the property and adds "The refused
part of the value is at `/config/size`."

It applies only to an optional, non-eager property of the authored `$schema`;
an invalid Claudine control fails the launch instead. It also depends on the
route that composes the document:

| Route | Invalid optional value |
| --- | --- |
| `compose`, `inline-compose` | dropped with a warning |
| a `sequence` document's own values, and a root step that composes its body | dropped with a warning |
| a sequence `prompt:` task's document, and a body step of a nested or referenced sequence | refused: the task fails before it launches |

A `--dry-run` grades the value the way its route does: a value the run would
drop is a `parameters/invalid-type`, `parameters/invalid-value`, `parameters/malformed-path`, `parameters/missing`, `parameters/missing-file`, `parameters/removed`, `parameters/unknown`, `system/file/not-readable` warning entry with the same message
(exit 1 when no error is present). A value the run would refuse appears as
the schema's error entry.

An invalid **required** value stops the run before anything is dropped, so
its error lists that value alone. A dry run shows the same error and, beside
it, the warning for each invalid optional the run drops once the required
value is fixed:

```yaml
---
topic: "{{ 'missing' }}"   # optional, enum(a)
count: many                # required number
$schema:
  topic: enum(a)
  count: number(required)
---
```

```text
doc.md

  ■ Warning: Invalid Value for Parameter: topic (parameters/invalid-value)
  ┃
  ┃ `topic` breaks a rule its declaration sets. Change the value so it meets
  ┃ the rule.
  ┃
  ┃ The validator reported: `"missing" is not one of "a"`
  ┃
  ┃ The run discarded this optional value and goes on without it.
  ┃
  ┃ It was discarded while the document was composed.
  ┃
  ┃ The value comes from the document's frontmatter.
  ┃
  ┃ doc.md
  ┃
  ┃ ▶ topic: "{{ 'missing' }}"   # optional, enum(a)
  ┃          ^^^^^^^^^^^^^^^^^

  ■ Error: Wrong Type for Parameter: /count (parameters/invalid-type)
  ┃
  ┃ `/count` has the wrong type for its declaration. Change the value to the
  ┃ declared type.
  ┃
  ┃ The validator reported: `"many" is not of type "number"`
  ┃
  ┃ The value comes from the document's frontmatter.
  ┃
  ┃ doc.md
  ┃
  ┃   ---
  ┃   topic: "{{ 'missing' }}"   # optional, enum(a)
  ┃ ▶ count: many                # required number
  ┃   ^^^^^^^^^^^
  ┃   $schema:
  ┃     topic: enum(a)
  ┃
  ┃ property: count
```

`Missing` means a top-level property is absent. A field missing *inside* a
value is that value's problem, routed by the property's own row: with
`config: '{ name: string(required) }(required)'` and `config: {}`, `config` is
present but invalid, never a `name` property to collect. Every report keeps
the problem's JSON Pointer: that `SchemaValidation` message reads
`/config: "name" is a required property`, and a dropped optional's warning
sends the pointer as its own fact, `detail.pointer`, when the problem
lies inside the value (`/content_policy/1`, or `/config/name` for the missing
key), beside the validator's words in `detail.validator_message`
(`"Duration(3mo)" is not valid under any of the schemas …`) for a wrong type
or a broken rule.

The `Missing` row above is the **launch** view of an agent prompt, and it
splits by constraint, the same way for `compose` and `inline-compose`. `eager`
means "validate at launch when present"; `required` means "the value must be
present by the time the composition completes".

| Declaration | At launch (`compose` and `inline-compose`) | At completion |
|---|---|---|
| `eager`, not required | validate when present; absence continues | valid if present |
| `required; eager` | judged after the document's own expression has run: prompt when allowed, otherwise `MissingProperties` | must be present and valid |
| `required`, not eager | absent, or `null` written by the document: never prompted, never a launch error (deferred); a supplied value, a caller's `null` included: type-checked | must be present and valid |
| `generated; required` | exempt from launch collection | must be present and valid |
| neither | continue | valid if present |

A sequence or group container is not a prompt: it needs every `required`
input it declares before its first task, whether its list is written inline or
in a file it references. A body step that sends the document's own prompt to
a provider is a prompt, and follows the table above (see
[Sequences → Container inputs and prompt inputs](flow-control/sequences.md#container-inputs-and-prompt-inputs)).

`eager` controls validation timing and `required` controls presence. Therefore
`file(eager)` expresses an optional file that is resolved and validated at
launch when supplied.

#### A property with a default is never collected

A property that declares `default(...)`, required or optional, is answered by
its default when it is absent or `null`, so claudine never prompts for it and
never reports it as missing, in either mode. Composition writes the default
into the composed frontmatter (never into your file), and the status report
marks the property as using its default:

```yaml
$schema:
  retries: number(required; default(3))   # absent or null: runs with retries = 3
  depth: number(default(2))               # absent or null: runs with depth = 2
  topic: string(required; eager)          # absent: prompted, as before
  count: number(required)                 # `count=null` from a caller: judged by type; null is not a number
```

- A missing key and an explicit `null` are the same value. `required` asks
  only whether the key was written: `count: null` meets it and then fails
  the `number` type, while a missing `count` is a missing property. At an
  agent prompt's launch, a `count: null` the document writes for a non-eager
  property is instead a placeholder, deferred to completion. The
  full rule is SimplifiedSchema's
  [Validation](../../../simplified-schema/docs/topics/validation.md) page.
- Earlier releases treated an optional property's default as documentation
  only, and judged `retries: null` by its type instead of replacing it.
  Both now take the default.
- A default the schema refuses (`number(required; min(5); default(3))`) blocks
  the launch with a `SchemaValidation` error that names the default's schema
  location, `/properties/retries/default`, instead of prompting. This holds
  for `inline-compose` too, even for a property that is not `eager`, because
  composition would otherwise fill it from that default.
- A required property inside an absent object is the object's question: with
  `config: '{ level: number(required; default(1)) }(required)'` and no
  `config`, claudine collects `config`.

Raw JSON Schema has no phase vocabulary: its `required` entries are enforced
before either mode starts and are checked again at completion. Use
SimplifiedSchema when an actor inside the run is meant to produce the value.

### Interactive Mode

When properties due at launch are missing (a prompt's `required; eager` properties, or any `required` input of a sequence or group container), claudine offers to collect them interactively. A required, non-eager property of a prompt is never collected; it is due at the [completion verdict](#when-a-required-property-is-due). Interactive Mode is allowed only when **every** condition is true:

1. `prompt_for_missing` is `true` (the default user-config value),
2. stdin is attached to a TTY,
3. stderr is attached to a TTY (stdout may be piped),
4. `--silent` is not set,
5. no required value is present-but-invalid (the abort above wins),
6. at least one required value is actually missing.

When Interactive Mode is denied, claudine emits a `MissingProperties` error with the prompt file (OSC8-linked), the list of missing property names in declaration order with their type labels and descriptions, the frontmatter `description` (when present), and a remediation hint: `Pass key=value, use --set, or set prompt_for_missing to true in an interactive terminal.`

When Interactive Mode is allowed, claudine first prints a per-property status report to stderr (required and optional, with valid/invalid/missing glyphs; a required property its default answers is marked as using its default) and then drives `biscuit-tui` widgets sized to each property's `SimplifiedType`:

| Property type                                  | Widget                                  |
| ---------------------------------------------- | --------------------------------------- |
| `enum(...)`                                    | single-choice picker                    |
| `enum(...)[]`                                  | multi-choice picker                     |
| `boolean` / `boolish`                          | boolean switch                          |
| `number` / `numberlike`                        | text input with parse-and-retry         |
| `string` / `date` / `datetime` / `time` / `url` / `email` / `file` | text input with format hint |
| `alphanumeric` / `shell`                       | plain text input                        |
| `object`, `unknown` (`any`), property-level union, root-level union without projection | `UnsupportedInteractiveSchema` |

Each widget renders inline, directly below the status report, in a viewport sized to its label, rows, and help hint (choosers show at most 8 terminal rows and scroll beyond that). None switches to the alternate screen, so earlier output stays in scrollback. Numeric inputs reprompt with an inline error on parse failure instead of aborting. Collected values feed back into the override set; composition re-runs with the new overrides before any provider session starts.

### Provided Partial File References

A `file`/`file[]` property declared with a `match(...)` glob accepts more than a literal path. When the user **provides** a value (via `key=value` or `--set`) that does not resolve to an existing file, that value is treated as a **partial** — a substring to match against the property's `match(...)` glob candidates — rather than an immediate hard abort. The comparison is case-insensitive and made in portable (`/`-separated) spelling on every platform, so `spec=documents/review` finds the same file on Windows as on macOS, and a partial typed with `\` is accepted as well.

```yaml
$schema:
  spec: 'file(required;eager;match(**/*spec*.md))'
```

`claudine compose plan spec=everywhere` (with no literal `everywhere` file) now:

1. walks the `match(**/*spec*.md)` glob exactly as TAB completion does, so *offered == accepted*: a bare pattern searches the **launch area** first and then the repository root, and `./`, `&`, `^`, `~`, and `@` name their own folders (see [Property values](./completions/shell-completions.md#property-values-after-)),
2. filters candidates whose path contains `everywhere` (case-insensitive), and
3. drives a **confirmation dialog** on a single match or a **chooser** on multiple, then records the selected path in the effective override and caller provenance before continuing preparation. Each unresolved supplied input is handled, including individual file-array elements.

The `match(...)` glob is consulted **only after** literal path resolution fails, so valid explicit paths keep their existing behavior. Both required-eager and optional-eager file properties reach this resolution. Lazy file properties may name future output files and do not enter this early completion pass. Zero glob+substring matches, a declined confirmation (`n`/`Esc`), or a cancelled dialog or chooser (`Ctrl-C`) fall back to the original `no existing file matched reference` schema-validation error unchanged.

Root-union schemas get the same completion. The caller's inputs first pick the arm they apply to; a sibling whose value is still a template (`doc: "{{spec || design}}"`) cannot rule an arm out, because composition may yet make it valid. When no single arm applies, completion still runs if **every** arm in contention declares the property as an eager `file(match)` of the same shape, because the file must exist whichever arm wins. The chooser then searches all of those arms' globs, de-duplicated in arm order:

```yaml
$schema:
  - kind: 'literal(feature)'
    spec: 'file(required;eager;match(**/features/**/spec.md))'
  - kind: 'literal(fix)'
    spec: 'file(required;eager;match(**/fixes/**/spec.md))'
```

`spec=cli` lists matching specs from both trees. The pick is a literal path, and the arms' globs then settle which arm applies: picking `fixes/…/spec.md` rules the `feature` arm out, so only the `fix` arm's requirements and types apply. The pick resolves from the launch directory, because both arms declare `spec` as an eager `file` (see [Caller File Provenance and Materialization](#caller-file-provenance-and-materialization)). If any contending arm types the property differently (a `string`, a lazy `file`, `file[]` against `file`) or does not declare it, the pass stays out and the full verdict decides.

In a root union, an **existing** file outside a simplified arm's declared `match(...)` glob rules that arm out, whether you typed the path, picked it in the chooser, or the document authored it. The rule also applies when another arm declares the same glob, does not declare the property, or uses raw JSON Schema. A single schema's glob still only suggests candidates:

| Schema and input | Result |
|---|---|
| single schema `match(**/fixes/**/spec.md)`, `spec=features/x/spec.md` | accepted: the glob only suggests |
| the union above with `kind: fix`, `spec=features/x/spec.md` | rejected: the path is outside the `fix` arm's `match(**/fixes/**/spec.md)` |
| the union above, `spec=fixes/x/spec.md` | the `fix` arm applies |
| the union above, `spec=features/x/spec.md` | the `feature` arm applies |

A partial such as `cli` names no file yet, so it rules no arm out; a settled `kind: fix` still offers only the `fixes` tree. Paths are compared in `/` spelling relative to the launch directory, the same anchor the chooser walks, so every file the chooser offers is one its arm accepts. When the late verdict reports an unresolved value on a union whose literal discriminant is settled, the chooser searches only that arm's glob.

Every report of an unresolved caller value names the directory that value was resolved from, which is the launch directory for `key=value`, not the prompt's directory. This holds for the verdict reached after `initialize` as well as for the early pass. When Interactive Mode is denied (not both stdin and stderr TTYs, `--silent`, etc.), the original error is preserved byte-for-byte so scripts and CI output are unaffected. The directory walk lives in `claudine-cli`, and the glob comparison is Darkmatter's `FileMatchGlobs`, the one validation uses; the library only classifies the failure into the typed `UnresolvedFileReference { property, provided, alternatives, .. }` signal and never gains a `globset`/`ignore` dependency. `alternatives` (`Vec<Vec<Vec<String>>>`) is an OR over root-union arms of an AND over one property's `match(...)` groups: a file qualifies when it satisfies every group of some alternative. A single schema gives one alternative holding every group, including groups a reused named type inherits; an undecided root union gives one alternative per contending arm, so one arm's exclusions never apply to another. `InteractiveShape::File` carries the same `alternatives` field, with one alternative, or none for a bare `file`.

`--dry-run` opens no confirmation dialog or chooser. Where a real run would
open one, it reports the pending choice as a warning that lists the
candidates. Where a real run would refuse, it reports that refusal as an
error (see [the dry run](../cli/sequence.md#dry-run)).

Supplied eager file inputs are resolved **before `initialize` consumes them**,
including on a proxy target that first declares their file schema. Candidate
search uses the frozen caller launch origin. The selected identity survives
proxy handoff and fresh preparation without another dialog for that resolved
input. This pass does not collect absent required values or issue the full
schema verdict: a review router can complete `spec` and proxy without asking
for unrelated `plan` or `review` inputs. `-y` does not suppress confirmation or
choose a file automatically; the usual TTY, configuration, and `--silent`
gates still apply.

For a root-level schema union, an arm is chosen after deferring existence
checks on caller-supplied files and treating templated values as undecided;
an existing caller file outside a glob the arm contests rules it out.
When exactly one arm applies, its declaration drives completion. When no arm
applies, or several do, completion runs only through the merged-glob rule
above; otherwise it defers to canonical preparation without guessing a file
type or issuing an early schema verdict.

### Schema Collection Independence

The decision to prompt for missing required values depends **only** on the six signals listed under [Interactive Mode](#interactive-mode) above and **must not** depend on the resolved `session_interactive` value. Collection completes during the pre-flight schema-validation stage, before the provider child process is ever spawned. This means an `interactive: true` document with missing required properties still collects them interactively under a TTY, and a `--no-interactive` invocation of an `interactive: true` document still emits a typed `MissingProperties` error rather than launching a non-interactive session.

### Documents That Declare `initialize`

For live `compose` and `inline-compose`, an authored `initialize` key selects
staged preparation, even when its value is empty or malformed. A newly adopted
proxy target enters staged initialization too. The bootstrap composes only
frontmatter and lifecycle inputs through Darkmatter's shared projection; it
retains document identity, caller provenance, and the captured resolution
context, but produces no composed prompt and never follows body includes.

The order is: shell-free bootstrap → reject initialization shell actions → run
`initialize` once → reread the stabilized document → discover and approve the
full body/lifecycle shell surface → finish canonical preparation and the schema
verdict → launch. Initialization can therefore create an absent file used by
an unconditional include or by nested `file_exists(log)` / `phase > 1` blocks.
The full audit remains condition-blind and reuses prior approvals. A surviving
missing include blocks launch through the existing typed diagnostic.

`--dry-run` fires no `initialize` and follows no proxy, so a dependency that
only initialization creates can still fail discovery. Sequences retain their
separate static-preflight boundary: create required includes **before starting
the sequence**. A prior task in that sequence cannot satisfy preflight. At its
turn, a `prompt:` task whose document declares `initialize` is composed once
before that event, then reread after it: the reread's schema verdict, prompt,
and admission check are the ones the launch uses, as for `compose`. So an
`initialize` `set_frontmatter` on the task's own document, or a change it makes
to an existing include, reaches the prompt the agent receives.


A document declaring an `initialize` lifecycle stack defers the full invocation-boundary verdict and missing-value collection. Explicitly supplied eager file partials are still completed before initialization, as described above. `initialize` runs before schema validation (R4), and it can add or repair the very property a verdict would reject — writing frontmatter with `set_frontmatter`, or producing a file a `file`-typed property points at. Judging first would fail the document for a violation the next stage is about to fix, and prompting the caller would ask a question the document is about to answer itself.

The verdict is instead reached by the **stabilized reread**: canonical preparation re-reads the document after `initialize` returns and validates that read. A violation that survives `initialize` is therefore reported *after* the document's own `initialize` has run and *through* its own `blocked`/`finalize` stacks, as the same typed `CompositionError` a directly-invoked document reports. A proxied target follows the identical order through its staged bootstrap, and a sequence `prompt:` task's document through the reread its launch makes after its `initialize`, which is what makes the diagnostic route-independent. For example, with this task document, `claudine compose needs.md` and a sequence task `prompt: ./needs.md` both deliver `Summary: ready` and pass the completion check:

```markdown
---
$schema:
  summary: string(required)
initialize:
  - set_frontmatter: ["./needs.md", "summary", "ready"]
---
Summary: {{ summary || '(pending)' }}
```

The sequence's pre-flight check and `--dry-run` count such a rewrite as a value supplied before the check, so they report no missing `summary` for it. A `set` in the same `initialize` is different: its writes end with the event, so the reread does not see them and the property is still missing.

Documents without an `initialize` are unaffected: nothing can change their frontmatter between the read and the verdict, so they are judged where they are read.

**The stabilized reread is the read a loop keeps.** A looping document that declares `initialize` composes every later iteration from this reread, with the caller's inputs, the proxy overlay, and the shell approvals it earned. An edit `initialize` makes is therefore part of every iteration, and an edit made after it is not. The lifecycle actions the reread produced are installed together with the `ctx.*`/`env.*` context it composed against, so `start`, and `blocked`/`finalize` when the reread's checks fail, render the values the prompt saw. When the reread itself fails to load or compose, the bootstrap's actions and context handle the failure. See [Which read a loop keeps](#which-read-a-loop-keeps).

### User Config

The user-scoped Claudine config (`~/.claudine/config.yaml`) exposes a single switch:

```yaml
prompt_for_missing: true
```

The default is `true`. The field is scoped to the user config only — the repo-scoped config rejects it. The interactive `claudine config` TUI offers a boolean toggle, and the non-interactive setter accepts `claudine config set prompt-for-missing true|false`.

### Validation Timing

For every flavor (`compose`, `inline-compose`, `sequence`):

1. Parse `--set` and shorthand `key=value` setters (JSON5-first).
2. For `sequence`, merge per-step overlay values after caller setters; reserved overlay keys win.
3. Compose through Darkmatter.
4. Build the effective schema for the composed document.
5. Validate effective frontmatter.
6. If values due at launch are missing and Interactive Mode is allowed: collect, apply as overrides, re-compose, re-validate.
7. Proceed to provider/model resolution only after validation succeeds.

`compose` and `inline-compose` both validate an agent prompt at `SchemaPhase::Launch` (see [Required vs Optional](#required-vs-optional)). Only a missing `required; eager` property is collected interactively once, or is a launch error when Interactive Mode is denied; that includes an eager property whose own expression resolved to `null`, which is a gap and never a wrong-type failure. Neither mode prompts for a required, non-eager property or refuses to launch over its absence, or over a `null` the document wrote for it; the completion verdict is where that is reported, and `compose` refuses before `start` only when the admission check proves the property cannot arrive (see [Checking a deferred property before launch](#checking-a-deferred-property-before-launch)). A value supplied for it is judged by its declared type at launch, so a caller's `null` for a type that does not admit `null` refuses the launch. A sequence or group container's own required inputs are still all due before its first task. A non-string `prompt` still surfaces as `PromptPropertyWrongType` before schema scrubbing; a *missing* `prompt` is judged only after eager collection and caller overlays, so it surfaces as `PromptPropertyMissing` only when no layer supplies one. The original `$schema` declaration is preserved byte-for-byte during the inline rewrite — interactive values collected for one run are never written back to the source file.

Source loading (shared by all three commands) parses frontmatter strictly. A document whose `---` block contains malformed YAML — e.g. inconsistent block-scalar indentation — surfaces as a `FrontmatterParse` error that renders Darkmatter's rich frontmatter-parse block (file link, YAML location, offending-line excerpt), not as a misleading `PromptPropertyMissing`.

`sequence` validates every step during Phase 1a, before any provider session starts. When multiple steps share the same missing property with the same shape and description, the user is prompted once and the answer is reused for later steps (unless the step overlay supplies a different value). Non-interactive failures are aggregated into a single `SequenceMissingProperties` error so the user can fix the entire sequence in one edit pass.

### Schema-Aware Shell Completion

The composition completion engine consults `$schema` when the cursor sits on a setter slot AND a positional prompt-file argument is already committed. See [shell-completions.md — Schema-Aware Setter Completion](completions/shell-completions.md#schema-aware-setter-completion) for the full contract.

## Launch-Anchored Prepared Context

Plain `ctx.*` in a composed document describes the caller's **launch context** — the directory Claudine was invoked from and the repository/package-area facts projected from it — never the prompt document's storage location and never the mutable process CWD (which the wrapper deliberately moves to the repo root).

- **One owner.** The launch anchor and the launch repository/topology/host evidence are paired as a single operation on `InvocationContext` (`capture_launch_context` for a fresh document epoch, `extend_launch_context` for a same-epoch reread), together with the environment of the document that context is a view of (see [One Environment per Document](#one-environment-per-document)). A caller cannot combine a launch directory with prompt-derived evidence, so moving a prompt, task, group, overlay, or system-prompt file cannot change launch-facing `ctx.*` values (`ctx.area`, `ctx.repo_root`, `ctx.current_packages`, …). A source stored in another repository never substitutes that repository for the launch repository.
- **`ctx.cwd` is invocation state.** Darkmatter exposes the absolute, portable launch directory through its no-I/O `Invocation` context group. Supplied invocation evidence never rediscovers the process CWD; ambient compatibility capture reports `null` with a partial-capture diagnostic if its one boundary read fails.
- **Caller file parameters retain their authoring anchor.** Darkmatter materializes only overrides whose selected effective schema arm is `file` or `file(eager)`. Lazy local values retain the first unprobed candidate, eager values select the first existing file, recursive lazy values are rejected, and remote lazy values remain URLs. The raw override stays in the input layer while effective frontmatter and expressions receive the selected file: spelled from the launch checkout's root (`sub/mod.md`) and bound to the absolute path it selected, so later document handoffs cannot reinterpret the caller's relative text. See [Spelling and identity](#spelling-and-identity).
- **`ctx` is evaluated once for each composition run.** A composition run is one document being composed and executed: a document invoked directly or adopted through `proxy`, each sequence step (a concurrent group shares one capture until a sibling re-enters), each loop iteration, and each retry or resume attempt. Transclusion does not start a run: a document and every file it includes share one `ctx`. `current` is observed once per lifecycle event. Each run prepares one target-adjusted early-binding snapshot after provider/model resolution — a new document epoch — and reuses that exact snapshot through shell preflight, body and effective-frontmatter composition, schema evaluation, loop conditions, and every lifecycle event of the run. Only the groups the run's composed tree names are captured, so a run that names no Git fact observes no Git state.
- **Git working state belongs to the run; everything else to the invocation.** Git working state — `branch`, `worktree`, `merge_conflicts`, the staged, dirty, and untracked file keys, and `recent_commits` — can change between runs, including by another process, so each run observes it once, on the run's first request for it, and holds it for the rest of the run. Which run first mentioned a property has no effect on what a later run sees. The launch directory, repository identity, package topology, area, host facts, languages, and documents are observed once per invocation and never rediscovered, so a hop cannot move `ctx.cwd` or `ctx.repo_root`. The environment sits between the two: each document captures it once and every run of that document reuses it (see [One Environment per Document](#one-environment-per-document)).

  ```md
  ---
  start:
      - shell: "git add notes.md"
      - proxy: ./commit.md
  ---
  ```

  Here `commit.md` is a new run, so its `ctx.staged_files` lists `notes.md` whether or not the router named `ctx.staged_files` itself. The router's own `ctx.staged_files` keeps the value it observed before its `start` stack staged the file.
- **Requirements come from the whole tree.** A run captures what its root page names — frontmatter, lifecycle blocks, and body — plus what every file it transcludes names, recursively, including a file chosen by an interpolated `::file`. A mention inside a fenced or indented code block, an interpolation literal (`{{{ … }}}`), or a `::code` inclusion is an example, not a reference, and captures nothing. Pre-flight discovery walks the tree with the inputs composition gives each child, so an included file's groups are captured before anything in the run executes; an include path that cannot be resolved before execution is a preparation error naming the directive, never an empty value.
- **A staged document reads its root before `initialize`.** A document that declares `initialize` captures what its root page names — text, frontmatter, lifecycle blocks, and body — before `initialize` runs, and follows no include until afterwards. The post-`initialize` reread stays in the same run: a group already observed is reused, never observed again. **The one exception is an include.** An included file cannot be read before `initialize`, which may be what creates it, so a group that an include is the first to name is captured on first demand, after `initialize`, and held for the rest of the run.
- **Parallel groups share at launch and refresh on re-entry.** Before any sibling starts, a parallel group captures the union of what its tasks and their prompt documents name, once, and every sibling's first run starts from that view of the working tree. A sibling that retries, resumes, proxies, or begins another loop iteration is a new run and observes the working tree as it is then, including what its siblings changed. Sharing covers Git evidence only: each task layers its own resolved `ctx.agent`, `ctx.model`, `env.AGENT`, and `env.MODEL` over it.
- **Reuse is observable and attributable.** Every canonical preparation carries a Claudine-local document-epoch token whose recorder owns that epoch's launch construction, same-epoch extensions, ambient fallbacks, and populated-context observations under the stable consumer names `preflight`, `body`, `effective-frontmatter`, `loop-condition`, and `lifecycle`. The recorder is separate from Darkmatter's `ComposeContext`; overlapping parallel sequence workers therefore cannot contribute to one another's exact maps. Performance reports project both invocation totals and each sorted epoch map. Git working-state observations are counted apart from stable discovery, per group, and the `--perf` note lists them as `volatile observations [...]`: one per requesting run, never more. Canonical preparation records a fallback on the owning epoch if its prepared context is absent, so dropping the snapshot cannot pass a zero-fallback assertion invisibly.
- **Target identity is layered, not captured.** `ctx.agent`, `ctx.model`, `env.AGENT`, and `env.MODEL` reflect the resolved target's environment overrides applied on top of the document's captured environment, preserving target-identity precedence on every route.
- **The source context stays source-relative.** The active document's `SourceContext` (its authoring base, repository identity, and `FileResolutionContext`) remains authoritative for document-authored file references, transclusion, `$schema` discovery, and provenance. Source-relative resolution is unchanged by this contract.
- **`current.*` is the lazy root.** It is a Darkmatter reserved root, not a fallback for a missing prepared `ctx.*`: `current.<key>` observes a fact through the invocation's refresh capability once per lifecycle event — every read in one event's stack sees the same value, and the next event observes afresh. A key the invocation cannot observe renders `null` with a `PartialRuntimeCapture` diagnostic — never an ambient probe. Lazy is bounded by the request: Repository metadata and topology (`repo`, `repo_root`, `packages`, `area`, and the rest of the repository keys) are fixed by the request's repository observation, so `current.repo` always reads what `ctx.repo` does; only mutable Git and filesystem facts (`branch`, `recent_commits`, `dirty_files`) refresh. `current_env` is an ordinary frontmatter property, not a root. See [Context Variables — Binding time](state-management/context-variables.md#binding-time-eager-ctx-lazy-current).
- **The body is composed before the provider starts.** A composed body or frontmatter value can read Claudine's two process-ID members of `current`, but only one has a value yet: `current.claudine_pid` is the Claudine process, and `current.agent_pid` is always `null` (rendered as empty text), because composition happens before launch. Once the provider has started, its ID is readable from `success`, `failure`, `cancelled`, `finalize`, and the loop gate (a `failure` after a spawn that failed still reads `null`); see [Context Variables — Process IDs in `current`](state-management/context-variables.md#process-ids-in-current).

  ```md
  Wrapper {{ current.claudine_pid }}; agent started: {{ current.agent_pid != null }}
  ```

  composes as `Wrapper 81234; agent started: false`.

In sequences, the graph phase runs before per-task target selection, so graph-resolved shell bytes cannot legally reference target identity: a command referencing `ctx.agent`, `ctx.model`, `env.AGENT`, or `env.MODEL` fails graph preflight with a typed target-identity rejection directing the author to the task that owns the target. Static bracket access such as `ctx["agent"]` is canonicalized to the same identity path. A computed index rooted at `ctx` or `env` also fails closed because its dynamic key could select a target-dependent leaf; computed indexes under other namespaces are unaffected. Per-task and just-in-time audits — where the selected target's environment is available — continue to expand those roots. The capture-owner drift guard in `cli/tests/l1/composition_seams.rs` rejects any new direct prepared-context capture outside the invocation owner and its allowlisted compatibility sites.

## One Environment per Document

Every document Claudine runs reads **one environment map**, captured once when
that document starts and kept for its whole lifecycle. Within a document,
`{{ env.X }}`, a `{{X}}/file.md` reference, and `echo $X` in a shell command
always agree. Two documents in one invocation may see different values, because
each captured its own.

These are documents, and each captures its own map before its `initialize`:

| Document | Captures |
| --- | --- |
| The launched document (`claudine compose`, `inline-compose`, `sequence`) | once, at launch |
| Each sequence step and its task | when the step starts |
| Each parallel group leg | before any leg of the group starts, in declaration order |
| Each `proxy` target | after the target is resolved, before it is prepared |

These are not new documents, so they reuse the map of the document they belong
to: transcluded files, loop iterations, `retry` and `resume` attempts, lifecycle
events and their handlers, and `finalize`.

```md
---
notes: "{{ env.NOTES_DIR }}/today.md"
start:
    - shell: "ls $NOTES_DIR"
    - proxy: ./summarize.md
---
::file {{NOTES_DIR}}/index.md
```

The `notes` value, the transcluded `index.md`, and the `ls` in the `start`
stack all read the router's `NOTES_DIR`, on every retry and loop iteration of
the router. `summarize.md` captures its own map when the `proxy` fires, and its
`{{ env.NOTES_DIR }}` reads that map. In an ordinary run Claudine's environment
does not change between documents, so successive maps hold the same values; the
contract is what keeps each document self-consistent when they do differ.

Every consumer in a document reads its map:

- `env.*`, the environment values in `ctx` (`ctx.agent`, `ctx.model`), and the
  lazy `current.*` evidence;
- env-expanded file references, schema roots (`SCHEMAS_DIR`), and transclusion;
- model selection, loop settings, and shell approval;
- shell children: `::shell`, `::shell-block`, frontmatter `$( … )`, lifecycle
  `shell` actions, and a task's `shell:` commands.
  A child starts from the document's map, not from Claudine's process, and only
  the variables the document's map changes relative to the launch map are
  rewritten; the home variables are never rewritten.

A child shell's `export` changes nothing outside that child, so it cannot move
a later document's environment. Claudine itself rewrites `PWD` when it switches
a child's working directory, so a captured map keeps the launch value of `PWD`;
that bookkeeping is never read as a changed environment.

```mermaid
flowchart TD
    L["launch: capture map L"] --> P["sequence preflight<br/>approves shell text under L<br/>plans models under L"]
    P --> S1["step 1: capture map A"]
    S1 --> C1{"approved text resolves<br/>the same under A?"}
    C1 -->|yes| R1["run step 1<br/>(env, files, shells, model read A)"]
    C1 -->|no| X1["refuse before anything runs"]
    R1 -.->|"proxy fires"| T["target: capture map T<br/>before its initialize"]
    R1 --> S2["step 2 is a parallel group"]
    S2 --> G1["leg 1: capture map B1"]
    S2 --> G2["leg 2: capture map B2"]
    G1 --> C2["each leg re-checks its approved text,<br/>then runs under its own map"]
    G2 --> C2
```

### Approval under a later document's map

Sequence preflight audits task `shell:` commands and lifecycle shells, including
container events, before any step runs. First-position commands without late
values can receive exact byte approval. Before a task executes, each such
byte-approved command resolves again under its captured map:

- identical text runs as approved;
- changed text is refused with `CompositionError::SequenceShellApprovalChanged`,
  which names the command, the approved and resolved text, and the variables
  that changed. Nothing in the task runs.

```text
preflight (launch map TARGET=staging):  shell: deploy {{ env.TARGET }}  approved as "deploy staging"
step 1 (its map TARGET=prod):           resolves to "deploy prod"  refused: changed TARGET
```

Resolved text covers only itself. A later task's command with a placeholder
is approved by its typed shape rather than its text (see
[Sequences — Phase 1](flow-control/sequences.md#phase-1--static-preflight));
it runs as a template filled from the task's current state. Prompt and step
documents preserve the same static position and late inputs: a later document
uses its preflight shape approval, with ordinary values read at command entry.
Before task execution, a passive walk checks every deferred document hole,
including transcluded documents, and retains those values for that execution.
Sequence validation discovers document shells without executing them.

### Model selection under a later document's map

Preflight plans every step's model under the launch map, because the review
screen and `--dry-run` need the plan before any step runs. When a step or group
leg starts, an environment-derived model is selected again from its own map,
and that model is the one that runs. A model given with `--model` or confirmed
on the review screen stands. The provider is never selected again, because no
environment variable chooses it. A `proxy` target selects under its own map as
part of its preparation. See [Sequences — Phase 1](flow-control/sequences.md#phase-1--static-preflight).

### In code

`InvocationContext` is a view of one document. `enter_document(DocumentEnvironment)`
returns a view whose environment-dependent state (the request snapshot map, the
launch `FileResolutionContext` map and the tree root it selects, and the child
baseline) all come from the new map; home, launch CWD, repository and host
evidence, caches, and the launch `@` scope stay shared. `capture_document()`
captures a map from the installed `EnvironmentSource`
(`with_environment_source`); with none installed it re-enters the launch map,
so the library never reads the process. `document_environment()` and
`DocumentEpoch::environment()` expose the map, `shell_runner()` gives the
document's shell runner, and `InvocationWorkSnapshot::document_environment_captures`
counts one capture for the launch document plus one per entered document.

## Document Handoffs and the Equivalence Contract

A run has exactly one **active document** at a time. A lifecycle `proxy` action replaces it: the target enters at its own `initialize`, becomes active, and owns everything from there — the remaining lifecycle, the closure, and the output. See [Flow Control — `proxy`](flow-control/flow-control.md#proxy) for the authoring surface, including the `with:` overlay.

### The equivalence contract

> **A document reached through a proxy behaves like the same document invoked directly.**

`claudine compose target.md` and a `proxy` to `target.md` route through **one** canonical preparation service, so the route is not supposed to be a behavior. A proxy is a change of document, not a downgrade to a reduced pipeline: the target's `initialize`, schema validation, shell discovery and approval, `ctx.*` context, and typed diagnostics are all decided from the target's own stabilized frontmatter.

On the composition commands (`compose`, `inline-compose`, `sequence`) the contract holds for everything preparation owns **and** for the whole launch bundle. A handoff on those commands surfaces to the command-owned coordinator, which re-prepares the target as a fresh document and re-enters the production selection/MCP/argv pipeline, so provider, model, profile/binary sub-selection, argv entrypoint, MCP runtime injection, document-loop ownership, child CWD, and system-prompt delivery are all recomputed from the target's own frontmatter (see [Target-specific behavior](#target-specific-behavior) below).

A command that owns no coordinator to surface to — the **direct provider wrappers**, which prepare no active document — cannot satisfy that contract, so it refuses the handoff rather than running the target under a bundle the target did not choose. See [Handoffs on the direct provider wrappers](#handoffs-on-the-direct-provider-wrappers) below.

### Active-document ownership

Only the **coordinator** — which sits above both the document loop and the provider-attempt harness — may commit a change of document identity. Lifecycle evaluation cannot; it produces an *evaluated proxy request* (target string, resolved overlay, provenance) and hands it up. The provider harness cannot; it *returns* a `Proxy` transition rather than swapping its own source path. The coordinator alone resolves the target through the shared file resolver, checks hop and cycle state against the invocation-wide chain, and atomically commits a resolved handoff. No layer below it resolves the target a second time.

State is owned in four layers, which is what makes "what survives a handoff" answerable rather than incidental:

| Layer | Lifetime | Survives a proxy? |
|---|---|---|
| Invocation inputs (caller overrides, launch inputs) | the command | yes — immutable |
| Run ledger (proxy chain, hop accounting, approval cache, timing anchors) | the command | yes — extended, never reset |
| Prepared document | one active document | no — the target is prepared afresh |
| Active-document execution state (attempt, budgets, session) | one active document | no — discarded |

A failed handoff never half-activates the target: the source stays active for diagnostic attribution, the failure follows the normal event-aware routing, and no duplicate terminal or `finalize` event is synthesized.

**The chain records handoffs, not requests.** A request refused because its target does not resolve, its `with:` overlay fails to evaluate, it would revisit a document already in the chain, or it would exceed the hop limit adds nothing to the chain, so a later legitimate request is never refused against it. A committed handoff adds exactly one entry, and every owner adopts what it commits. Adoption does not depend on the target succeeding: a target that then fails its `initialize` or validation stays in the chain. For example, a document whose first attempt proxies to itself is refused as a cycle and fails that attempt; a later request in the same chain, such as one made after a `retry` from `failure`, can still proxy to `target.md`, and the chain reads `loop.md -> target.md`.

### Entry reasons and the stage matrix

Every entry into canonical preparation declares **why**, and each reason has exactly one row — no reason falls through to another's policy:

| Entry reason | Built from | Emits `initialize` | Schema + full shell audit | Loop ownership |
|---|---|:-:|:-:|---|
| Direct document | the caller's resolved source | yes | yes | recognized from this document |
| Proxy target | a fresh read from disk | yes | yes | recognized from this document |
| Retry | a fresh read from disk | no | yes | inherits the active document's |
| Resume | a fresh read from disk | no | yes | inherits the active document's |
| Next loop iteration | the document the loop kept at startup | no | shell audit only | reuses the owning loop's plan |

The table describes live entry. Direct documents with an authored `initialize` key and newly adopted proxy targets use staged boot; direct documents without that key retain eager preparation. A proxy target reads fresh because the handoff commits to a document the source may never have touched.

`initialize` fires once per **active document**, not once per attempt: a retry or resume re-enters a document that has already initialized. A loop iteration skips schema validation because iteration 1 already judged the document it composes again: it reaches no verdict and leaves none pending, while schema defaults still apply and the schema still judges completion. Every row is still a new composition run with its own `ctx` capture, and every row audits the command bytes its own state produces (see [Pre-Flight — Re-Audits](pre-flight-checks.md#re-audits-handoffs-retries-and-loop-iterations)).

### Which read a loop keeps

A document loop keeps one read of its root document: the read that its first
iteration's launch verdict judged. Which read that is depends on how the first
iteration started:

| First iteration | The kept read |
| --- | --- |
| no `initialize`, judged before launch | the document as the command (or the handoff) resolved it |
| `initialize`, staged by the command | the reread after `initialize` |
| a proxy target without its own `initialize` | the provider harness's stabilized read, exactly as it validated it |

The kept read carries its resolved text, the caller's records and resolution
anchors, the anchored proxy overlay, and the shell approvals it earned. Each
later ordinary iteration composes it again with that iteration's own values:
the `loop.*` values, runtime `set` writes and loop actions, and a fresh capture
of the working tree. It reaches no launch verdict, and its template and
lifecycle commands are audited deny-only against the kept approvals, so a value
that changes a command beyond them is refused. The root file need not still
exist: an iteration reads nothing from it.

Everything else keeps its own read boundary:

- **Retry and resume** read the document from disk for that attempt and judge
  it under their own entry reason. Their lifecycle commands are audited under
  the loop's frozen shell policy, and their actions are installed with their
  own context before the attempt's harness plan is checked, so the attempt's
  `start`, `blocked`, and `finalize` use that read. The next ordinary iteration
  returns to the kept read.
- **A proxy** ends the loop; the target starts from its own file.
- **A sequence task** resolves and reads its document when the task starts, so
  each task invocation keeps its own read.
- **Includes and explicit reads** (`::file`, `frontmatter("progress.md",
  "done")`) read disk whenever an iteration composes or evaluates them.

Each preparation hands its lifecycle actions, its `ctx.*`/`env.*` context, and
its document epoch over together. A reread after `initialize` extends the
epoch's snapshot instead of capturing a new one: a group already observed keeps
its value, and a group only the reread names is observed on demand. The loop's
gate, condition, and actions after an iteration read that iteration's
preparation, including one made by a retry or resume, with `set` writes from
the shared runtime state layered over it. `current.*` stays an event-time read.

```mermaid
sequenceDiagram
    participant Cmd as Command
    participant Harness as Provider harness
    participant Disk as Root file
    participant Events as Lifecycle events
    Cmd->>Disk: Read the root (bootstrap)
    Cmd->>Events: Run initialize once
    Cmd->>Disk: Reread after initialize
    Cmd->>Cmd: Audit commands, reach the verdict, keep this read
    Cmd->>Events: Install its actions with its context and epoch
    Cmd->>Harness: Iteration 1
    Harness-->>Cmd: Iteration 1's preparation (for the gate)
    loop Each later iteration
        Cmd->>Cmd: Compose the kept read with new loop values and a fresh epoch
        Cmd->>Events: Install its actions with its context
        Cmd->>Harness: Iteration N (no verdict pending)
        opt retry or resume
            Harness->>Disk: Read the root for this attempt
            Harness->>Events: Install the attempt's actions with its context
        end
        Harness-->>Cmd: The preparation the iteration ran with
    end
```

For a proxy target without its own `initialize`, the provider harness makes
the judged read during iteration 1 and returns it to the command with that
iteration's result. Reading the file again after the provider returned could
adopt an edit the provider made, so the command never does; the later
iterations are the same as on the staged route.

### Retry and resume re-entry

Retry and resume replace only the **provider-attempt slice** of the active document. They refresh the document canonically (a fresh read, full validation), keep the document's retained proxy overlay and proxy provenance, and retain and decrement their own budgets — a retry cannot reset its budget by replacing the attempt. Retry drops any live session and starts a fresh attempt; resume keeps the session and delivers its follow-up message. Proxy and the next loop iteration are the two transitions that grant *fresh* budgets, because both are new active-document scope; retry, resume, proxy, and loop counters each have their own labeled home rather than sharing one counter.

**A retry can carry a one-read overlay.** `retry: { with: { … } }` evaluates its mapping once when the directive fires (the same evaluation as `proxy.with`) and applies the result to the retried attempt's fresh read only. It is layered over the retained proxy overlay, so a key both name takes the retry's value. The overlay is never written to disk, and nothing after that one transition sees it: a later `retry` without `with`, a `resume`, or a `proxy` adoption reads the document without it. An overlay that fails to evaluate takes no transition and spends no retry budget. See [Flow Control Reference](flow-control/flow-control-reference.md).

```yaml
failure:
    - retry:
        max_attempts: 2
        with:
            reason: "{{ err.message }}"
```

**Launch identity is rebuilt at the fresh-read boundary, not snapshotted at adoption.** Every retry/resume re-materializes the active document from disk and recomputes the whole launch bundle against *that* read — provider, the profile and binary it selects, the resume protocol that profile supports, model, interactivity, the permission mode `--yolo` actually achieves for that pair, the structured-output shape it implies, the MCP tag set lexed from the refreshed body, the provider argv, and the environment overlay (`harness_orch/loop_control/target_launch.rs::rebuild_launch_identity`, called at every fresh-read boundary). An attempt therefore launches with the identity the document it is about to run resolves to now, not with an adoption-time snapshot.

A document with no `agent:` can keep the planned provider. One whose `agent:` names only unknown providers (`retry: { with: { agent: nosuch } }`) is refused before it launches, as at a first launch. A model chosen by the document's own `model:` is read again: removing that property before retry removes its old choice from the next prompt, provider arguments, and child environment, for a sequence task as well as a direct invocation. An explicit `--model` or captured model environment still wins, and a genuine inherited or review-selected fallback remains eligible while the provider stays compatible. The model value Claudine injected into the previous attempt's environment is not a new caller choice.

**One rebuild per attempt, and it *is* the launch.** The rebuilt bundle is both what the child is spawned with and what the compatibility key below is computed from, so the key can never describe a plan the child did not receive. Argv and MCP injection come from `wrap/launch_plan.rs::build_launch_plan`, a re-entrant, side-effect-free builder the invocation feeds once with the results of every effect it performed (temp files, the provider overlay plan, MCP tag ambiguity resolutions — which is why a retry never re-prompts for an ambiguous tag). A rebuild whose facets match the invocation's gets that recorded plan back verbatim, so an unchanged document is byte-identical to the invocation by construction. System-prompt *delivery* is re-applied per provider and so moves with the provider; its *content* is composed once at invocation.

Retry and resume want opposite things from that rebuild. A **retry** opens a fresh session, so there is nothing to conflict with: it simply launches under the refreshed plan, and a document that changed `agent:`, `interactive:`, its permission mode, or its MCP `#tag`s before the retry gets a child spawned from the refreshed plan rather than the invocation's. A **resume** reuses a session the old plan opened, so a moved facet is a genuine conflict and refuses.

> **The resume session-compatibility key.** A `resume` retains the live provider session only when a compatibility key of the target's launch properties still matches across the canonical refresh; when a facet changed, the resume refuses with `lifecycle/not-allowed/resume` (`CompositionError::LifecycleResumeIncompatible { changed }`), lists each changed facet as a typed `err.detail.changed` item, and recommends `retry` to start a fresh session. Values are published only for plain settings, masked; see [Error Architecture — What a resume refusal publishes](error-architecture.md#what-a-resume-refusal-publishes). The key is computed from the *final* typed launch bundle (`AttemptLaunch` — the resolved argv plus the effective child environment `build_harness_launch` produces) and digested with `biscuit_hash::xx_hash`; it distinguishes inline (`--append-system-prompt`) from file-backed (`--append-system-prompt-file`) system-prompt delivery, hashing the file's *content* rather than its unstable temp path. Its facets are provider, model, binary, resume protocol, workspace CWD, permission mode, interactivity, structured output, system prompt, the MCP signal set, and the provider overlay; each is also projected and pinned at L1 (`harness_orch::session_key::tests`).
>
> **Reachability.** Every facet a document can move drives a real refusal end-to-end. Five isolating L2 rows — `level2_lifecycle_resume_refuses_when_refresh_changes_{model,provider,interactivity,permission_mode,mcp_server_set}` — each prove no second provider launch, the changed facet named on the pane, and `retry` recommended. Three further facets are named by those same rows rather than by a row of their own, because none has a document surface independent of the facet that determines it: `binary` and `resume protocol` move with `provider`, and `structured output` with `interactivity`. The converse — no false refusal — is `level2_lifecycle_resume_with_dropped_launch_flag_stays_compatible`, which proves an intentionally dropped resume-only flag does not trip the key.
>
> The remaining two facets are **immutable invocation inputs**, which R8 defines as such rather than leaving them as unreachable requirements. `workspace CWD` is resolved from the process launch directory before any document is read, and the only document surfaces over launch identity — `agent:`, `model:`, `interactive:` — name no directory. `system prompt` refers to delivered *content*, which is composed once at invocation and captured; the one mutation a lifecycle stack could attempt, rewriting the discovered `system-prompt.md`, provably moves neither delivery path. Both are carried in the key for completeness and held by L1 tests where they are computed. `SessionCompatibilityKey::extra` is deliberately empty: no provider adapter has a precise resume identity to contribute.
>
> **Refusal lifecycle shape.** `start` fires *before* the key comparison, so a refusal is a post-`start`, pre-spawn failure and takes the same shared typed catch protocol as every other failure in that window: `failure`, then exactly one `finalize`, both carrying the `LifecycleResumeIncompatible` diagnostic as `err.*` so a document's cleanup and `err`-aware logging still run. `success` does not fire. Routing does not weaken the refusal — no flow-control directive in the re-run `failure` or `finalize` stack is dispatched from this path (a `resume` there does not spawn the provider a second time, and a `retry` there does not open a new session), and the refusal is the document's result. All five L2 refusal rows assert the full trace, and `loop_control::tests::retry_resume::a_refused_resume_routes_through_failure_then_finalize_with_err` pins the routing decision at L1.

#### What a resumed session keeps

A resume continues the session with the launch settings the session was
opened with. The decision Claudine made for the first launch is reused, not
remade: `--yolo` and `yolo: true` resume with the bypass the provider
actually received, an ordinary launch resumes with ordinary permissions, and
a bypass request the provider could not honor (Pi has no bypass; OpenCode and
Kilo apply theirs only to a non-interactive `run`) is still not applied.
Write grants for an inline document outside the workspace, the model, the
output format, and settings delivered through the child environment (the
same environment the opener received) all carry over.

Each provider keeps some settings in its session and needs others again on
its resume command. Claudine re-sends only what the session does not keep,
after the forwarded tail, which still appears exactly once:

| Provider | The session keeps | The resume command repeats | Through the environment |
| --- | --- | --- | --- |
| Claude | the system prompt, which Claude records with the conversation (repeated when the tail turns that off with `--system-prompt-snapshot off` or `--bare`) | output format, `--dangerously-skip-permissions`, `--permission-mode`, `--add-dir`, `--model` | |
| Codex | | `--sandbox` (`workspace-write` for Claudine's universal `--sandbox`) and `--add-dir` between `exec` and `resume`; `--dangerously-bypass-approvals-and-sandbox`, `--model`, the system prompt `-c` override, `--json`, `--output-last-message` after the tail | |
| Gemini | | `--approval-mode`, `--include-directories`, `--model`, `--output-format`, `--allowed-mcp-server-names` | system prompt (`GEMINI_SYSTEM_MD`) |
| Goose | the model (restored by `--session-id`) | `--system` | `GOOSE_MODE`, `GOOSE_MODEL` |
| Kimi | | `--wire`, `--yolo`, `--model`, `--add-dir`, `--agent-file` (the replacement prompt) | |
| Kilo | | `--auto`, `--dangerously-skip-permissions`, `--model`, `--format` | MCP (the Kilo config overlay) |
| OpenCode | | `--dangerously-skip-permissions`, `--model`, `--format`, `--print-logs`, `--log-level` | MCP, appended instructions, permission and write overlays (`OPENCODE_CONFIG_CONTENT`) |
| Pi | the model, when none was given (the session's active branch supplies it) | `--approve` or `--no-approve`, `--mode`, `--model`, `--append-system-prompt`, `--system-prompt` | |
| Qwen | | every setting: `--yolo`, `--approval-mode`, `--include-directories`, `--sandbox`, `--model`, `--output-format`, `--input-format`, `--append-system-prompt`, `--system-prompt` | |
| Antigravity | | `--dangerously-skip-permissions`, `--mode`, `--add-dir`, `--sandbox`, `--model`, `--output-format` | |

For example, a Claude document run with `--yolo` whose first attempt fails
and resumes (arguments abbreviated):

```text
first attempt:  claude … --dangerously-skip-permissions --model sonnet
resume:         claude -r <session> --print … --dangerously-skip-permissions --model sonnet
```

**A setting the provider cannot carry refuses the resume.** OpenCode's
`run --session` has no option that replaces the system prompt, so a session
opened with a replacement prompt (`--rsp`) cannot be resumed with it. Rather
than continue under a different prompt, Claudine refuses before spawning
with `lifecycle/not-allowed/resume-setting`. `err.detail.provider` names the
provider and `err.detail.settings` lists the setting names (here
`["system_prompt"]`), never their values. A changed setting is still
`lifecycle/not-allowed/resume`; the setting check runs only when nothing
changed.

#### Recovering from a refused resume

Both refusals end the document's run: its `failure` and `finalize` see the
refusal as `err`, but a `retry` written there does not run. Recover one level
up, in the sequence or group that runs the document. There the refusal keeps
its own `err.code`, with the task on `err.trail`, and a container `retry`
reruns the task with a fresh session:

```yaml
# review.yaml: run with `claudine sequence review.yaml`
kind: sequence
sequence:
  - name: review
    prompt: ./review.md   # review.md resumes its session in `failure`
failure:
  - when: >-
      err.code == 'lifecycle/not-allowed/resume'
      || err.code == 'lifecycle/not-allowed/resume-setting'
    then:
      - warn: "The session cannot continue; starting a new one."
      - retry: 1
```

A container `retry` reruns its attempt from the first task, so put tasks
that are not safe to repeat outside this sequence (see
[Sequences — Container lifecycle and recovery](flow-control/sequences.md#container-lifecycle-and-recovery)).
Inside the document, the way to avoid the refusal is to use `retry` instead
of `resume` after an edit that changes a launch setting.

### Target-specific behavior

The target's stabilized frontmatter is the basis for the target's decisions. What is rebuilt per target today:

- **Context** — the prepared document stores the exact `ComposeContext` it composed against, captured once per document epoch from the invocation's launch context (see [Launch-Anchored Prepared Context](#launch-anchored-prepared-context)) with the resolved target's identity overrides applied. Body interpolation, effective frontmatter, lifecycle DM2 lookup, schema and file evaluation, and shell preflight all read that one stored snapshot; nothing recaptures ambient context at runtime, which matters because the wrapper deliberately moves the process CWD to the repo root. `current.<key>` remains the late-binding surface, served by the invocation's refresh capability, and is explicitly *not* a fallback for a missing prepared `ctx.*`.
- **`initialize` and shell** — the target runs shell-free `initialize`, rereads the stabilized target so initialization mutations are visible, and then audits the remaining lifecycle and template shell surfaces. Shell actions in initialization and shell expansion in bootstrap frontmatter are forbidden regardless of approvals. Early failure/finalize handlers remain shell-free until successful preflight reaches `start`. An `initialize` proxy may chain another proxy; the chain stabilizes before any launch.
- **Schema and diagnostics** — the target's `$schema` validates the target's effective frontmatter (including any `with:` overlay), and a given failure has one typed identity whichever route reached it.
- **Launch identity** — when the handoff surfaces to the command-owned coordinator, `compose/prep.rs::prepare_and_run_active_document` re-prepares the target as a fresh document and re-enters the production selection/MCP/argv pipeline, rebuilding from the target's own frontmatter under explicit-CLI precedence: provider selection, profile/binary sub-selection, the argv entrypoint and flags, MCP runtime injection, the effective child environment, interactivity and structured-output mode, dispatch/correlation configuration, model selection, document-loop ownership/recognition, child CWD, and system-prompt delivery. A proxied target therefore selects its authored `agent:`/`model:`, gets its own provider binary and MCP server set, and acquires its own `loop:`, matching a direct invocation. Verified by L2 equivalence rows including a provider *switch* (`level2_lifecycle_equivalence_target_launch_bundle_matches_direct_run`, router `goose` → target `codex`; `level2_lifecycle_equivalence_target_mcp_injection_matches_direct_run`, router `codex` → target `gemini`).

#### Handoffs on the direct provider wrappers

The **direct provider wrappers** (`claudine claude`, `claudine goose`, …) take their prompt from argv or stdin and run a provider *memory file* as the harness document. They prepare no active document and carry no run ledger, so there is no coordinator to surface a handoff to and nothing that could re-enter the selection/MCP/argv pipeline for a target.

Wrapper harness detection has two distinct costs and behaviors. **Eligibility** parses only the candidate memory file's authored frontmatter with Darkmatter and checks `has_harness_properties`; a valid ordinary memory file returns “no harness” without composing its body. **Materialization** runs only for an enabled harness and uses the request-owned source context: its source-derived `FileResolutionContext`, demand-driven runtime evidence, explicit source-repository shell policy, and launch-root shell CWD. A malformed frontmatter document still fails with its typed parse error. No prompt means no memory-file lookup, and no candidate means neither parse nor materialization.

**A handoff raised there is refused, not adopted.** `surface_or_adopt_terminal_proxy` produces `CompositionError::LifecycleProxyWithoutOwningCoordinator`, naming the target, the wrapper that cannot host it, and `claudine compose` as a command that can. Nothing is committed and nothing is resolved: the request is refused while it is still an evaluated proxy request, so the source stays active and the refusal routes through the source's own `blocked`/`finalize` exactly as any other refused hop does.

Refusing is what keeps the equivalence contract total. Adopting the target in place would have run it under the *invocation's* profile, binary, argv entrypoint, and MCP injection — a reduced launch path the target's own frontmatter never chose, and one the contract forbids existing at all. There is no such path today; `rebuild_target_launch` runs only for a target the command coordinator already re-prepared, where it supplies the remainder (the lifecycle early-binding context and the `AGENT`/`MODEL`/`YOLO` env for the staged bootstrap).

### Command-level ownership

The coordinator is nested **inside** the command's own ownership — a handoff changes the document, never the command:

- **`compose`** routes the final active document's output to stdout.
- **`inline-compose`** stays inline mode across a handoff, but only the **final** target is eligible for the inline closure. The document that proxied away is not rewritten.
- **`compose --loop`** (any looping document) ends the loop on a proxy from any event that can raise one — `initialize`, `start`, `success`, `failure`, or `finalize` — and hands the target to the command's coordinator. No further source iteration runs, and the loop gate does not fire for the abandoned iteration. The target is not an extra iteration.
- **`sequence`** contains a proxy within its current step: no step advance, no restart, and the step keeps its scoped inputs and timing identity. There is no cross-step handoff. This holds for a step that runs the document body and for a `prompt:` task, whichever event raised the proxy:
    - the target reads the step's inputs (the user's setters, a task's `with`, and the lexical `seq` root) and sees the step's environment (a task's `operation` as `OPERATION`), while `AGENT`, `MODEL`, and `YOLO` describe the target's own provider; runtime `set` writes and committed `seq.outputs` remain visible to later steps;
    - the task publishes one `seq.outputs` entry after successful finalization: the final target's. A target that fails fails the task and propagates to the enclosing container's failure handler; an unhandled failure stops the sequence;
    - each task owns its chain, so two parallel siblings may both proxy to the same target, while a cycle within one task's chain is still refused;
    - a step that runs the document body publishes every completed provider run, as a `retry` does, so a proxy from `success` leaves the source's entry and the target's.
- **`--dry-run`** never traverses a dynamic proxy route: the check fires no lifecycle event, so `initialize` never runs and no `proxy` control can be produced. A dry run always reports the document named on the command line. See [Dry Run](#dry-run).

### Backward compatibility

The authoring surface is additive: short-form `proxy: target.md` and long-form `proxy: { target: target.md }` both hand off, caller overrides continue to survive every handoff, cycle protection and hop limits are unchanged, and action parameters other than `proxy.with` and `retry.with` still reject direct mapping values.

> Reader note: the runtime refactor intentionally corrects behavior that
> depended on the router path. A proxied target may now execute additional loop
> iterations, select its authored provider/model, request approval for its own
> shell actions, or surface the typed error already produced by direct
> invocation. Those are compatibility fixes required by the equivalence
> contract, not preserved route quirks.

All four fixes named in that note are live today: a proxied target may execute additional loop iterations, select its authored provider/model, request approval for its own shell actions, and surface the same typed error direct invocation produces. Each is a compatibility fix required by the equivalence contract, not a preserved route quirk.

## Migrating from the Retired Harness DSL

Earlier Claudine releases let composed documents declare `pre_checks`, `post_checks`, `handle_*` handlers, a programmatic `handle`, and `deviate` recovery commands in their frontmatter. That validation-and-handler DSL has been **removed**. Its gating, verification, and recovery roles are now expressed through the [lifecycle stack](flow-control/lifecycle.md): `when:` guards plus the `error` / `skip` / `proxy` / `retry` / `resume` / `defer` lifecycle actions and `shell` actions.

A document that still declares any of these keys fails composition with a typed `RemovedValidationKey` diagnostic that names the offending key and points at its replacement surface:

| Removed key | Replacement |
|-------------|-------------|
| `pre_checks` | the `initialize` or `start` lifecycle stack |
| `post_checks` | the `success` or `finalize` lifecycle stack |
| `handle_<event>` (e.g. `handle_timeout`, `handle_inline_body_unchanged`) | the `failure` lifecycle recovery actions (`blocked` reports, but cannot recover) |
| `handle` | a lifecycle `shell` action or other lifecycle action |
| `deviate` | a lifecycle `shell` action plus a recovery action (`retry`, `resume`, etc.) |

The scan runs before lifecycle event blocks are parsed, so the diagnostic names the removed DSL key rather than falling through to generic unknown-field handling. Like every frontmatter-rooted composition error, it appends a focused, syntax-highlighted excerpt of the frontmatter around the removed key under a TTY.

**Verification** that the agentic loop actually did the work it claimed (the old `post_checks` role) now belongs in the `success` or `finalize` stack: guard a `when:` clause and raise an `Error` lifecycle action when the contract is unmet. **Recovery** (the old `handle_*` role) belongs in a `failure` stack — or another event's, such as `success` or `finalize` — via `retry`, `resume`, or `proxy`. `blocked` cannot recover; see [Lifecycle — How Failures Route](flow-control/lifecycle.md#how-failures-route). See [Flow Control](flow-control/flow-control.md) for the full directive catalog.

## Timeouts

Claudine supports two timeout properties — `timeout` (wall-clock) and
`step_timeout` (stream-silence) — that share the same human-readable
duration grammar and the same termination path. Both are settable via
markdown frontmatter, CLI flags (`--timeout`, `--step-timeout`), and
env-var defaults (`CLAUDINE_TIMEOUT`, `CLAUDINE_STEP_TIMEOUT`), with
precedence CLI > frontmatter > env > built-in default.

```yaml
timeout: 10m          # opt-in hard ceiling on total runtime
step_timeout: 45s     # kill the child if it goes silent for 45s
```

Both timeouts surface as the same timeout failure and route to the
`failure` lifecycle event, where a `Retry` or `Resume` action can recover.

**Relational validation.** When both properties are present,
`step_timeout` must be less than or equal to `timeout`. Documents that
violate this invariant fail parse-time validation with
`HarnessError::InvalidTimeout`.

**Streaming-only.** `step_timeout` requires structured streaming. If the
selected provider runs in capture or passthrough mode (the non-streaming
Goose wrapper is the primary example), Claudine emits a warning and
ignores the field.

See [`topics/timeouts.md`](timeouts.md) for the canonical reference,
including the full precedence table, defaults rationale, env-var knobs
(`CLAUDINE_TIMEOUT`, `CLAUDINE_STEP_TIMEOUT`, `CLAUDINE_KILL_GRACE`,
`CLAUDINE_WATCHDOG_INTERVAL`), termination path, exit reasons, and the
subagent diagnostics that ride alongside `step_timeout`.

## Timing Surface

Every composition run (whether harness-enabled or not) shares a single
user-visible timing surface rendered to stderr. Two emitters drive it:

1. **Periodic prompt-scoped header.** Emitted at `t=0` when the prompt
   begins and then at monotonic offsets from `t=0` (`t=10m`, `t=20m`,
   `t=30m`, …). Ticks are anchored on the prompt's start time, not on
   wall-clock `:00 :10 :20` boundaries.

    - The `t=0` header reads `⏱️ {HH:MM} {TZ} running the {prompt} prompt`
      (no duration segment).
    - Subsequent ticks read `⏱️ {HH:MM} {TZ} running the {prompt} prompt
      for {duration}`.
    - `{prompt}` is an OSC8 link whose visible text is the path relative
      to the repo root (falling back to CWD, `$HOME`, then absolute).

2. **Fire-once warnings** (harness frontmatter only):

    - **`timeout_warn`** — prompt-scoped. Fires once when the prompt has
      been running for this long. Message variants:
        - *With `timeout` also set:* `the {prompt} has been running for
          {elapsed}, this is longer than we'd expect it to take but we
          won't timeout this prompt until we reach {HH:MM} in
          {remaining}.`
        - *Without `timeout`:* `the {prompt} has been running for
          {elapsed}, this is longer than we'd expect it to take. Press
          CTRL+C to terminate this prompt if you're convinced that the
          prompt has hung.`
    - **`step_timeout_warn`** — step-scoped, fires once per stall episode
      using the same silence clock as `step_timeout`. Message variants:
        - *With `step_timeout` also set:* `the {prompt} has not produced
          output for {silence}, this is longer than we'd expect, but we
          won't abort this step until we reach {HH:MM} in {remaining}.`
        - *Without `step_timeout`:* `the {prompt} has not produced output
          for {silence}, this is longer than we'd expect. Press CTRL+C to
          terminate this prompt if you're convinced that the prompt has
          hung.`

```yaml
timeout: 10m
timeout_warn: 5m         # warn at 5m; still kill at 10m
step_timeout: 45s
step_timeout_warn: 20s   # warn at 20s silence; still kill at 45s silence
```

**Duration rendering.** All user-visible durations use a single format:
`{N}s` under 60 seconds (e.g. `45s`), `{N}m` between 1 and 59 minutes
(e.g. `12m`), `{H}h {M}m` at 60 minutes or more (e.g. `1h 30m`, `2h 5m`).
No zero-padding, no colon-separated forms.

**Preflight validation.** Each `*_warn` must be strictly less than its
corresponding hard threshold when both are present. `timeout_warn >=
timeout` or `step_timeout_warn >= step_timeout` is rejected at parse
time with `HarnessError::InvalidTimeout`. `*_warn` values `<= 0` are
also rejected (the underlying duration parser requires positive values).
A warn set without its corresponding hard threshold is legal — the
"without hard threshold" message variant applies.

### Watchdog and Exit Reasons

The wrapper enforces `timeout` and `step_timeout` via a unified watchdog
ticker. On breach, the synthesised `session_end` JSONL summary records
`error_kind: "timeout"` or `"step_timeout"`, and the rendered `Agent
Error` `BlockQuote` enumerates any outstanding subagents (id, name,
elapsed since last progress) so the operator knows which workers
stalled. While `step_timeout` is enabled, the live stderr surface also
emits at most one ` ⏳ Awaiting subagent: <name-or-id> (<elapsed>)`
diagnostic line per active subagent per silence window.

See [`topics/timeouts.md`](timeouts.md) for the full env-var table,
precedence chain, termination path, and worked examples.

### Output that did not arrive in full

Each attempt's outcome (`claudine::harness::AttemptOutcome`) carries an
`output_status` beside the provider's result. Lifecycle stacks do not see it
yet. It says what Claudine could not collect or show, and it never
changes the exit code, `error_kind`, or whether the attempt counts as a
failure:

| Field | Set when | Example |
|---|---|---|
| `partial_capture` | A capture reader panicked or outlived its bound, so the response and stderr hold only what it had collected | A tool the agent started keeps stdout open after the agent exits |
| `delivery_incomplete` | Some output never reached the terminal: a forwarder could not write, the terminal stopped accepting the response or trailer, or it refused a write with an error | The terminal is under XOFF flow control when the trailer is queued, or stdout is a pipe whose reader has exited |
| `warnings` | One message per problem, in the order found | `Claudine could not forward the agent's stdout to the terminal: terminal went away` |

An attempt whose provider exited 0 with `delivery_incomplete` set still
succeeds. An attempt whose provider exited 3 is still that provider's
failure, with the forwarding problem reported beside it rather than as its
cause. A structured attempt also writes the same reader warnings and delivery
loss to its `session_end` record; see
[A terminal that stops accepting output](timeouts.md#a-terminal-that-stops-accepting-output).

### Recovery

Recovery is expressed through the lifecycle stacks, not a separate handler DSL. `failure` is its natural home, but recovery is **not limited to it**, so a `success` stack can `resume` an agent that finished cleanly without producing what it promised, and a `finalize` stack can `retry` an error the terminal event downgraded. `blocked` is the exception: it refuses every recovery (see [Lifecycle — How Failures Route](flow-control/lifecycle.md#how-failures-route)). The available recovery actions are:

- **`retry`** — re-run the prompt with a fresh provider attempt. Its re-entry point is derived from whether the provider had launched, not from the event that asked for it.
- **`resume`** — resume the agent session with its context intact and a follow-up message (provider must support session resume; pre-launch there is no session, and it surfaces `ResumeWithoutSession`).
- **`proxy`** — hand off to a different prompt document at its own `initialize`, optionally parameterized with a `with:` overlay. See [Document Handoffs](#document-handoffs-and-the-equivalence-contract).
- **`defer`** — re-run this prompt later as a fresh scheduled run. **Not implemented**: it surfaces a typed `LifecycleDeferNotImplemented` until its rendezvous backend lands.

See [Flow Control](flow-control/flow-control.md) for the full recovery-action reference and the [migration table](#migrating-from-the-retired-harness-dsl) for the mapping from the removed `handle_*` keys.

**Planned completion-delay handling:** a provider may have finished its work
while Claudine still lacks a confirmed completion verdict. The internal
`claudine_completion_delayed` outcome exists, but its populated lifecycle
diagnostic is not yet available. The planned
[lifecycle contract](flow-control/lifecycle.md#planned-delayed-completion-diagnostic)
lets a handler inspect retained response data before choosing recovery.
`retry` repeats the provider transaction, including side effects that may
already have happened. Printing an answer will not make the failed step
successful. To continue after optional work fails, place it in a one-leg group
with `fail_fast: false`. That group handles leg failure and can report it
through `group.failed`; a sequence otherwise stops on an unhandled failure.

### Shell Policy

All shell commands — `::shell` directives in the template, top-level frontmatter `$(cmd)` expressions, and lifecycle `shell` stack actions — are approved upfront during the pre-flight phase, before the provider session starts. Each is approved with the bytes it will execute with, including a command in a transcluded partial that interpolates a value its parent supplies. A later preparation with different state — a `proxy` target, a `retry` or `resume`, a loop iteration — audits the commands that state produces; after the first attempt that audit is deny-only, so an approval never covers a changed command. See [Pre-Flight Shell Approval](pre-flight-checks.md) for the full flow. A command in a transcluded partial that fails without a fallback fails the composition exactly as it would written inline, so moving facts into a shared partial never lets a stage launch without them (see [Block Transclusion](../../../darkmatter/docs/transclusion/block-transclusion.md#when-an-included-file-fails)).

## Retired Interfaces

The following interfaces have been removed and replaced by the two canonical commands above:

| Removed | Replacement |
|---------|-------------|
| `claudine <agent> --compose <file>` | `claudine compose --<agent> <file>` |
| `claudine <agent> --frontmatter-prompt <file>` | `claudine inline-compose --<agent> <file>` |
| `claudine compose inline <file>` | `claudine inline-compose <file>` |
| `claudine compose-inline <file>` | `claudine inline-compose <file>` |
| `AGENT` environment variable | `--claude`, `--codex`, etc. flags or `agent` frontmatter |

**Removed without replacement:**

| Removed | Reason |
|---------|--------|
| `claudine <agent> --prompt-file <file>` | Sent file content verbatim as a prompt. `claudine compose` performs full Markdown composition (frontmatter, template substitution, `::shell` directives) so it is not a drop-in replacement. Callers that need raw prompt delivery should use the provider CLI directly. |

## Sequence Composition

Sequences use one unified step/task model. A task can declare a prompt file reference, shell command, side effect, group, nested sequence, or task file reference. A top-level step with no executable composes the invocation's prompt, including any authored sections, even when a separate file supplies its row. A nested step with no executable composes its enclosing sequence document.

Execution has two phases:

1. **Static preflight** walks the complete task graph before any task runs. Dynamic sources resolve once, referenced documents load transitively with cycle detection, schemas collect into one validation pass, and every reachable shell command is audited. First-position commands with known values can be approved byte-for-byte; later tasks, late values, and container terminal-event placeholders require typed shape approval. Retries and newly prepared sources must stay within the invocation’s original approval set.
2. **Just-in-time execution** captures each step's (or group leg's) own environment, then re-reads and composes each task when its turn begins, so prior inline writes and runtime mutations are visible. A task whose approved command resolves to different text under its own environment is refused before it runs (see [One Environment per Document](#one-environment-per-document)).

`seq.outputs` holds committed native child results: strings for primitive tasks, arrays for nested sequences, and dictionaries keyed by group leg name. Groups run concurrently with optional `max_parallel`; ordered work uses `sequence:`. Each leg has a private in-memory snapshot and mutations merge in declaration order. Default group `fail_fast: true` withholds leg results and mutations on failure; `false` handles leg failures and publishes after successful finalization. **This is not a filesystem transaction:** siblings share files, and performed shell/provider work is never rolled back. Groups reject inline write-back collisions during preflight. Groups and sequences loop like documents ([Composition Looping](flow-control/looping.md)); persisted checkpoint/resume remains planned.

A root `prompt` property selects inline closure behavior for the final active target. Step/task `prompt` values are file references; the two meanings occur at different levels. External YAML uses `sequence:` directly or kinded `task`/`group` documents. The retired external `kind: sequence` plus `list:` form is not accepted.

See [Sequences](flow-control/sequences.md) for the complete authoring and execution contract.

### Agent output inside a sequence task

A sequence task frames the agent's streamed output with a bar gutter on the left. The Markdown renderer is told about that gutter up front: it wraps prose, code blocks, and tables to the terminal width minus the gutter, so no rendered line overflows once the bar is prepended. The same narrowed width applies to the agent's final message, which is rendered separately after the stream ends (Codex's answer file is one) and carries the same gutter; both paths use the terminal they were given rather than re-detecting the host's width.

Text that streams in a few words at a time is held until its line is complete and then rendered, rather than shown word by word. A fragment shown raw would never be folded, and the terminal's own wrap would put its continuation at column 0, outside the gutter. The task's frames hold an incomplete line anyway, so nothing appears later than it otherwise would. A single code line wider than the narrowed width is not folded, so it can still run past the pane edge.

```
terminal 80 columns, gutter 2      rendered Markdown wraps at 78
terminal narrower than the gutter  width saturates at 1 column, never 0
output is not a terminal           plain text, no inset applied
```

## Architecture

Both commands share canonical preparation. Live staged entry uses this order; direct documents without `initialize` retain eager preparation:

```
Resolve → Shell-free bootstrap → Initialize → Stabilized reread → Full audit / Prepare → Start → Launch → (Success | Blocked | Failure) → Finalize → Loop
```

- **Resolve**: canonical commands use `composition::resolve_composition_source_in_context()` with the invocation's launch `FileResolutionContext`, then derive one `SourceContext` from the resolved path
- **Bootstrap and initialize**: `prepare_bootstrap()` produces only the effective frontmatter/lifecycle surface. The coordinator rejects initialization shell actions and bootstrap shell expansion, dispatches `initialize` once, and rereads before full body discovery; `skip` exits before reading the body. Provider selection supplies early-binding context before composition.
- **Pre-Flight**: `composition::resolve_shell_approvals()` discovers every shell command in the document graph — template `::shell` directives, top-level frontmatter `$(...)` expressions, and lifecycle `shell` stack actions — checks the captured permissions, and prompts the user to approve any unapproved commands before proceeding (see [Pre-Flight Shell Approval](pre-flight-checks.md))
- **Prepare**: `composition::prepare::service::prepare_document()` — the canonical preparation service every entry reason routes through (direct, proxy target, retry, resume, loop iteration) — composes through Darkmatter via `prepare_direct()` / `prepare_inline()` with the pre-approved command set and produces a `PreparedComposition` with `effective_frontmatter`. There is exactly one composer per mode; see [Document Handoffs](#document-handoffs-and-the-equivalence-contract)
- **Start**: `LifecycleRunGuard::emit_start_once()` fires the `start` lifecycle event after schema validation and shell audit pass
- **Select**: `composition::select_provider()` applies the precedence chain
- **Launch**: `wrap::composition::execute_composition_request()` runs the provider through the full wrapper pipeline (env, MCP, harness, streaming)
- **Terminal**: `LifecycleRunGuard::emit_terminal()` fires `success`, `blocked`, or `failure`
- **Finalize**: `LifecycleRunGuard::emit_finalize_once()` fires `finalize` once per iteration
- **Loop**: the post-`finalize` gate evaluates `loop:` lifecycle concerns, the `while`/`until` condition, and applies per-iteration mutations when continuing
- **Verdict**: `composition::completion::complete_active_document()` runs for both modes immediately before the terminal event and chooses `success` or `failure` (see [Completion Verdict](#completion-verdict))
- **Closure**: `composition::closure::reconcile_inline_artifact()` reads the agent's document back and reconciles it for inline mode; direct mode outputs to stdout

The original six-stage summary (`Resolve → Pre-Flight → Prepare → Select Provider → Launch → Closure`) describes the functional pipeline; lifecycle events are the hooks that run at the boundaries between those stages.

### Request-Owned Context

The `claudine` binary reads its process exactly once, when it dispatches a command: Darkmatter's `RequestSnapshot::from_process()` records the launch directory, HOME, and the launched document's environment, and every later step works from that snapshot; a later document captures only its own environment (see [One Environment per Document](#one-environment-per-document)). Canonical wrappers and composition commands create one `InvocationContext` from it before resolving the first source. It freezes the launch CWD, HOME, launch repository evidence, and launch `FileResolutionContext`, holds the current document's environment, then projects the existing launch, workspace, and event context types from those facts. Once a file reference resolves, a `SourceContext` carries that document's base directory, repository/package roots, repository observation, and source-derived `FileResolutionContext` through preparation, preflight, lifecycle evaluation, sequences, system prompts, and harness materialization.

Every file-resolution context comes from Darkmatter's builder or is derived from one built context. Claudine registers its prompt conventions (`prompts/`, `.claudine/`, and the user-tier `~/.claudine` rows) as extra `@` roots on the snapshot, so the builder adds them to every context:

```mermaid
flowchart LR
    P[claudine process] -->|"from_process(), once"| S[RequestSnapshot]
    S -->|"+ prompt @ roots"| B["Darkmatter builder"]
    B --> L[launch context]
    B -->|"at_request_dir(source dir)"| X[source in another repository]
    L -->|"for_source / for_cwd"| D[source context]
    D --> R["ComposeRequest (one per compose)"]
    X --> R
```

A context is never optional. Preparation, preflight, lifecycle and loop expressions, sequence sources, hook `when` conditions, completion, and system prompts all take one, and a compose runs on a `ComposeRequest` that pairs the options with it. The variables a run layers onto `ctx` (`AGENT`, `MODEL`, `YOLO`) are added to that request's environment, so an expression, `env.*`, and a `{{VAR}}` file reference read the same values. No step falls back to the process directory, HOME, or environment.

Darkmatter scans each document for its required `ctx.*` groups and receives the matching evidence from the invocation owner. Canonical paths therefore reuse the document's environment and the invocation's repository facts instead of recapturing ambient CWD, HOME, Git, or topology downstream; evidence the owner could not supply remains a partial-capture diagnostic rather than an ambient probe. Content is still reread at retry, resume, and sequence JIT boundaries; only immutable request and repository evidence is reused.

Repository observations are request-local, not a process-global cache, and are keyed per worktree identity — the worktree root plus its worktree-specific Git directory, so linked worktrees stay distinct — with topology initialized once per distinct repository even when parallel sequence tasks enter it together. Same-repository sources reuse launch topology; multiple sources in one sibling worktree share one additional observation and topology probe; exact non-repository directories cache explicit absence, and a typed discovery failure is likewise retained rather than retried. Retained `RepoInfo` reaches file-reference scopes only through Darkmatter's `repository_scope_catalog` adapter, never by copying Sniff's package paths or rebuilding topology inside Claudine. File resolution remains source-aware because every compose receives the selected source's retained `FileResolutionContext`.

Shell execution follows workspace intent rather than source location. Composition documents and system prompts run `::shell` from the launch repository root; for a launch outside a repository, the explicit launch CWD is used. A prompt or harness stored in another directory or repository does not move the agent's shell working directory.

A sequence task’s primary `side_effect` action derives its `SourceContext` from the document that authored the task. File-touching effects therefore target files next to that origin document, including when an externalized `task:` or `group:` file is referenced from another repository. Task `setup:`/`teardown:` are removed grammar; prompt documents or inline containers own lifecycle work. Prompt-task `with` values retain that same authoring origin when the target schema selects a file value; immutable CLI caller records remain a separate, higher-precedence layer with the invocation's launch origin.

## Performance Reporting

Composition commands (and the provider wrappers) support an opt-in `--perf` flag that prints a performance breakdown to stderr after execution completes. The report is a single **reconciling tree** rooted at the `Performance` headline:

```text
Performance                         384.0ms  100%
├─ pre-dispatch                       29.1ms    8%
│  ├─ arg parsing                     20.3ms    5%
│  ├─ tracing init                     3.5ms   <1%
│  └─ config loading                  23.3ms    6%
├─ prep phase                        204.3ms   53%
│  ├─ frontmatter load                33.7ms    9%
│  ├─ schema validation                4.1ms    1%
│  ├─ shell approval                  12.3ms    3%
│  ├─ composition                      4.0ms    1%
│  │  └─ shell expansion                33µs   <1%  ×2
│  └─ unattributed                   150.2ms   39%
├─ environment setup                  85.7ms   22%
│  ├─ launch discovery                 8.0ms    2%
│  ├─ system prompt                   30.0ms    8%
│  │  ├─ lookup                         2.0ms   <1%
│  │  ├─ runtime capture                8.0ms    2%
│  │  ├─ primary compose               10.0ms    3%
│  │  ├─ appendix compose               5.0ms    1%
│  │  └─ delivery                       5.0ms    1%
│  ├─ child env build                 15.0ms    4%
│  │  ├─ env sanitize                   1.0ms   <1%
│  │  └─ provider overlay              13.0ms    3%
│  │     └─ repo root detect            1.0ms   <1%
│  ├─ mcp composition                  5.0ms    1%
│  ├─ harness eligibility              3.0ms   <1%
│  ├─ harness materialization         20.0ms    5%
│  └─ unattributed                     4.7ms    1%
├─ agent execution                        —       —  (dry run)
└─ unattributed                       64.9ms   17%
```

The model and its invariants:

- **Headline is true wall-clock.** The `Performance` total is sampled once at report-build from a single process-start baseline, so it can never disagree with the body the way a mid-flight timer could.
- **Structural buckets reconcile.** Every `Structural` node's children (plus a synthetic `unattributed` remainder) sum back to the node's own total. The top-level buckets (`pre-dispatch`, `prep phase`, `environment setup`, `agent execution`) therefore sum back to the headline. A debug assertion enforces this at runtime; a unit test (TR-4) enforces it for every command shape.
- **Breakdown rows itemize without double-counting.** Darkmatter composition stages, system-prompt internals, child-environment internals, and the `pre-dispatch`/agent sub-rows are `Breakdown` children — shown and percentaged, but excluded from the reconciliation sum so no cost appears twice. Single-shot `compose`/`inline-compose` nest the `composition` subtree under `prep phase`; sequence composition appears under the step where it ran.
- **`prep phase` ends where provider setup begins.** It runs from the command's entry until the execution request is built. For a document with `initialize`, that includes the event itself and the reread that follows it, so the composition of the rewritten document sits inside the window; the event's own time is part of `prep → unattributed`.
- **Direct-wrapper setup is attributed.** `environment setup` structurally separates launch discovery, system prompt, child environment, MCP composition, harness eligibility, and enabled-harness materialization. System prompt expands into `lookup`, `runtime capture`, `primary compose`, `appendix compose`, and provider `delivery`; child environment may expand into `env sanitize` and `provider overlay → repo root detect`. Harness materialization is omitted when eligibility finds no enabled harness.
- **Percent column** shows each row's share of wall-clock (`100%` at the root, `<1%` for sub-one-percent slivers).
- **`HOT` marker** flags the single dominant leaf when it clears the materiality floor (≥20% of wall-clock).
- **Run counts** (`×N`) appear on a composition stage that ran more than once.
- **A provider wrapper's dry run** (`claudine claude --dry-run …`) renders `agent execution` as an `—` leaf annotated `(dry run)`; the agent never launches.

For `sequence`, the report is aggregated across all steps: launches and total execution time are summed, first-response latencies are averaged (with the minimum shown in a note), and composition metrics are merged. The report appears exactly once at the end of the run, after the sequence summary.

`--perf` is a stderr-only artifact — it never writes to stdout, so it does not interfere with piped composition output. It is emitted unconditionally when passed, even alongside `--silent` or `--quiet`, because it is an explicit opt-in.

> **Note:** `provider_api_duration` is only populated for structured-streaming providers. Legacy providers (e.g., Goose) omit this line.

## Module Structure Audit (Phase 2.12)

`composition/mod.rs` declares a mix of `pub mod` and `mod` (private) children. The private modules (`error`, `guardrails`, `prepare`, `resolve`, `select`, `types`) are re-exported via `pub use` where their items are part of the public API surface (e.g., `CompositionError`, `prepare_direct`, `resolve_composition_source`). This is an intentional design: the module tree is private, but the public types surface through targeted `pub use` re-exports. No widening of privacy was needed during the Phase 2 audit.
