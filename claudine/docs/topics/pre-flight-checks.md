---
kind: canonical-documentation
---

# Pre-Flight Shell Approval

Before any Claudine wrapper session launches a provider, it needs to know that every shell command the session might execute has been authorized. This is what the pre-flight check does: it scans all possible shell commands, resolves their approval status, and asks the user to approve anything the captured `permissions` do not already pre-approve. Once the pre-flight completes, the session runs without further shell-related prompts.

## Why This Exists

Shell commands can appear in these places during a Claudine session:

1. **Template `::shell` and `::shell-block` directives** — Darkmatter's compose pipeline executes these during document composition. A prompt like `commit.md` might contain `::shell sniff repo packages` to inject dynamic content.
2. **Frontmatter `$(cmd)` expressions** — top-level frontmatter string values of the form `$(command arg ...)` are evaluated by Darkmatter's frontmatter shell expansion phase, with the command's trimmed `stdout` written back into the frontmatter. Example: `today: $(date +%Y-%m-%d)`.
3. **Lifecycle `shell` stack actions** — short-form `shell: "…"`, long-form `shell: { command: "…" }`, and call `shell('…')` actions declared in any reachable lifecycle stack (`initialize`, `start`, `success`, `blocked`, `failure`, `finalize`, `loop`), in both the `then` and `else` bodies of every `when` guard, and every command a lifecycle `set` value written as a whole-value `$( … )` can run (both branches of a ternary). Some are conditional (guarded by `when:` or reachable only on a recovery path) but they still need pre-authorization because there is no opportunity to prompt the user mid-session. A `set` value's command is approved under its bare bytes: `set: { clean: "$(git diff --quiet)::ok" }` approves `git diff --quiet`.

4. **Sequence `shell:` tasks** — primary commands in the root sequence, nested sequences, and group legs, plus their container lifecycle commands. Their approval mode depends on task position and whether they read values produced by the run; see [Sequence Execution](#sequence-execution).

Without pre-flight, a shell command no permission covers would either block the process waiting for interactive approval that will never come (in a non-interactive session) or fail with a confusing error deep inside the composition pipeline. The pre-flight eliminates both problems by resolving all approvals upfront.

## How It Works

The pre-flight runs as part of every wrapper command — `claudine compose`, `claudine inline-compose`, `claudine claude`, `claudine codex`, and all other provider wrappers. It sits between prompt resolution and provider launch:

```
Prompt resolved → Pre-flight shell approval → Provider launches
```

### Initialization before body discovery

Live `compose` and `inline-compose` documents with an authored `initialize`
key use a shell-free frontmatter-only bootstrap. Initialization shell actions
and bootstrap shell expansion are forbidden regardless of approvals. Early
catch handlers also cannot execute shells before successful preflight reaches
`start`. The stabilized reread then discovers body dependencies and audits
their commands plus the remaining lifecycle surface. This permits initialization to create an
include without weakening condition-blind discovery: commands in false
branches still require approval. Newly adopted proxy targets use staged boot
as well; a missing include after initialization still blocks launch.

Direct documents without `initialize` retain the eager discovery described
below. Dry runs do not initialize or traverse dynamic proxies. Sequences keep
static graph preflight, so their includes must exist before the sequence starts.
See [initialization ordering](composition.md#documents-that-declare-initialize).

### Two-Phase Discovery (eager preparation)

Claudine discovers shell commands in two phases because lifecycle stack properties can only be read from the **effective (composed) frontmatter**, which is not available until after Darkmatter composition runs. But composition itself needs the pre-approved command set to execute `::shell` directives. This creates a dependency:

```
Phase 1: Discover template ::shell directives
         → approve them
         → pass approved set to Darkmatter composition
         → composition produces effective frontmatter

Phase 2: Parse lifecycle stacks from effective frontmatter
         → discover lifecycle shell commands
         → approve them (reusing the shared approval cache)
```

Both phases share an **approval cache** keyed by execution mode and policy
root, with exact bytes or a typed shape. Repeating the same authorized site
skips a duplicate prompt. A shape decision cannot manufacture an exact
decision, and changed declarations must still match the rule. Command-result
caching is separate: changed filled arguments require a fresh result, and
runtime validation and blacklist checks still precede reuse.

The `claudine claude` / `claudine codex` passthrough path uses only phase 2 because it has no template composition step — it parses the lifecycle stacks directly from the source file's frontmatter and preflights their shell commands in a single pass.

The `claudine sequence` orchestrator runs both phases **per step** during its upfront discovery loop, so every template and lifecycle command across every step is approved before any provider session starts. See [Sequence Execution](#sequence-execution) below.

### Phase 1: Template Directives

Claudine asks Darkmatter to walk the full document graph and return every
shell site with its source file and location. Discovery retains authored
placeholders alongside any eligible resolved bytes; it never launches a shell
to obtain a value. Transclusion paths must be knowable during this walk.

The walk covers the text the run composes, and nothing else. `compose`
composes the document's body. `inline-compose` composes the document's
`prompt` property and never its body, so for an inline run Claudine walks the
`prompt` (with the same frontmatter), not the body. The same holds for a
sequence step whose document declares `prompt`, and for a retried, resumed,
or proxied inline attempt:

```md
---
agent: goose
prompt: |
  Update the body.

  ::shell git log -1 --format=%s
---
# Body

::shell echo never-run
```

`claudine inline-compose doc.md` asks about `git log -1 --format=%s`, which the
delivered prompt runs, and never about `echo never-run`, which an inline run
never composes.

A command in the `prompt` is reported at the document and its `prompt`
property, without a line number: the approval prompt shows
`doc.md:frontmatter.prompt`, a refusal says the command at
``doc.md (frontmatter `prompt`)`` requires approval (with `err.location.line`
`null` and `err.detail.property` `"prompt"`), and a command that fails names
`doc.md` with `Origin: frontmatter.prompt` and no body excerpt. The run
composes the `prompt` text as a separate body, so a line counted there is not a
line of the file, and Claudine does not guess which line of the YAML text holds
the command. A composition warning about the `prompt` text (such as an
unknown `::file` option) is printed without a line for the same reason.

This holds however the `prompt` text was rewritten before the failure: after
`{{ … }}` values were filled in, after a `::block` was removed, and for a
command whose own text was interpolated (`::shell mkdir {{ word }}`). It also
holds for every `::shell-block` failure and for a malformed directive:

```md
---
agent: goose
prompt: |
  Update the body.
  ::shell-block timeout=bad
  mkdir build
  ::end-block
---
# Body
```

This run stops before the agent starts with a `prompt directive failed` error
whose source is ``doc.md (frontmatter `prompt`)`` and whose message is the
reason alone (`Invalid timeout value 'bad'. Expected a number of seconds.`).
The same error, with a reason such as
`` `::shell-block` is never closed with `::end-block` ``, reports an unclosed block, an unmatched `::end-block`, a
`::block` or `::file` `when=` condition that does not parse, and a malformed
`::file` directive. A command that fails inside a `::shell-block` is reported
like a `::shell` command: `doc.md`, `Origin: frontmatter.prompt`, its exit
code and stderr, and no block or command line. These errors keep the code
(the typed cause classification) the same directive has in a body.

`::map` and `::filter` regions follow the same rule. A source that cannot be
iterated, a callback or `when=` gate that fails while the region repeats its
body, and a pairing mistake (an unmatched `::end-map`, or a closer that meets
another open region) are each a `prompt directive failed` error at
``doc.md (frontmatter `prompt`)``. When the failure happened in one repeated
copy, the message ends with that copy's items rather than a line:

```text
Message: callback failed: invalid file path: ./missing.md at items[0]
```

A command that fails inside a repeated copy is reported like any other
command in the `prompt`: `doc.md`, `Origin: frontmatter.prompt`.

Commands, failures, and warnings in a file the `prompt` transcludes keep that
file's place (line 3 of `child.md`), and a frontmatter `$( … )` value keeps its own
line. A remote (`https://…`) child's failure keeps the child's own text and
line; it is never reported at the document's `prompt`.

`::toc-linking` and `::file-links` directives follow it too. A directive that
cannot be read (`level=h9`, `cleanup=bogus`, `--depth x`) or a `::toc-linking`
target that does not exist stops the run with a `prompt directive failed`
error at ``doc.md (frontmatter `prompt`)``:

```text
Message: invalid `::file-links` directive: '--depth' expects a non-negative integer, got 'x'
```

A failure the composition tolerates, such as a `filter=` glob that does not
compile or a `--dir` folder that does not exist, is a warning instead, and
that warning names no line either. The same failure in a transcluded file
keeps that file's line.

For resolved-byte approval, **the discovered bytes are the bytes that run**.
For shape approval, the authored argument structure and declared validators
travel to execution instead. Discovery builds its compose options with the
same function the preparation that executes the document uses:

- the document's own frontmatter defaults and derived values;
- the immediate `proxy` `with:` overlay of a handed-off document;
- caller values (`--set`, `key=value`) and run-produced values (loop values, lifecycle `set`, `seq.outputs`);
- the lexical sequence roots (`seq`, `group`, and `loop`), when available; sequence preflight records run-dependent reads without evaluating them;
- the same document environment and the same source-relative base directory (see [Composition — One Environment per Document](composition.md#one-environment-per-document)).

A transcluded partial is discovered with the state composition hands it: its parent's composed values as defaults, overlaid by the directive's own `set.*` values. A partial nested two levels deep inherits through its parent the same way.

```md
<!-- router.md -->
---
start:
  - proxy: {target: './target.md', with: {base: main}}
---

<!-- target.md -->
---
$schema:
  base: string(required)
---
::file ./part.md

<!-- part.md -->
::shell-block when_error="(unavailable)"
git rev-parse --short {{ base }}
::end-block
```

The partial's command is approved as `git rev-parse --short main`, exactly what runs. Commands inside a `when=`-false block or a `::file … when=` that is false are still discovered and approved (discovery is condition-blind), but they do not run.

Some values have no knowable bytes until the command runs: a shell probe such as `has_alias(…)` (discovery never launches the login shell), `as_markdown(…)` content, a lazy `current.*` read, and a frontmatter `$(…)` value that has not been expanded yet. A command built from one of these, directly or through a frontmatter value that reads one (in the same document or inherited by a partial), fails pre-flight with a `shell/malformed` error ("Shell Command Shape Is Not Known Before the Run") naming the value, instead of being approved in a shape it will not run in. A caller override of such a value makes the command approvable again.

Approval discovery also needs the target of a `prologue:` or `epilogue:`
before it can check the commands in the section. If it reads a frontmatter
command, such as `prologue: '{{ section_path }}'` with
`section_path: '$(echo ./intro.md)'`, pre-flight stops and identifies the
dependency. Supply `prologue: ./intro.md` so the target can be checked. A dry
run also reports the skipped command and leaves its dependent read unchecked.


A retired loop-value read (`_loop_count` and the other four `_loop_*` names) that only a transcluded partial introduces is met first by this discovery walk. It fails with the same `RemovedGrammar` error, naming the `loop.*` replacement, that composition would raise (its `path` is `render`), not with the generic `PreFlightDiscoveryFailed`.

Each command is checked against shell policy (the built-in blacklist, the captured `permissions.shell-commands`, the approval cache) and, if not already approved, the user is prompted. Once all template commands are approved, the approved set is passed to Darkmatter as `pre_approved_commands` on the `ComposeOptions` and composition proceeds.

### Missing Values

A shell command never runs with a missing value. A placeholder whose expression evaluates to `null` (an absent property reads as `null`) fails pre-flight before anything runs, on every surface: `::shell`, `::shell-block`, frontmatter `$( … )`, a lifecycle `shell` action, and a lifecycle `set` value written as `$( … )`.

The one exception is a placeholder that a guard enclosing its command proves present: a lifecycle item's `when:` (for its `then:` and the actions beside the `when:`; the negation for its `else:`), or a sequence task's `when:` (for its `shell:` command). Such a command is approved only by its shape and reads the value when its guard has selected it; if the value is `null` then, that action fails with `MissingValue` and none of it launches. A `when: msg` excuses only `msg`, never another placeholder, and a lifecycle `set` of `msg` earlier in the same branch ends the excuse. The excuse never carries over to another event, loop pass, retry, resume, or proxy target, which check their guards again. Pre-flight reads a `file_exists(x)` guard without touching the filesystem: it proves only that `x` is a present string, because today's `file_exists` accepts nothing else, never that the file exists. See [What a guard proves to the actions it selects](flow-control/lifecycle.md#what-a-guard-proves-to-the-actions-it-selects), [Task guards](flow-control/sequences.md#task-guards-when), and Darkmatter's [Guarded values](../../../darkmatter/docs/inline/preflight-checks.md#guarded-values).

```yaml
success:
  - when: "ctx.dirty_files && commit_message"
    then:
      - shell: git commit -m "{{commit_message}}"   # approved by its shape; skipped when the guard is false
```

```md
---
target: null
start:
  - shell: "git init --quiet ran"
---
::shell ls {{ target }}
```

`claudine compose doc.md` stops at pre-flight, naming `ls {{ target }}` and `target`, and the `start` shell never runs. An empty string, `0`, `false`, and a fallback that yields a value (`{{ target || 'src' }}`) are present. Outside shell commands, `null` still renders as an empty string.

### Phase 2: Lifecycle Shell Commands

Shell actions in `initialize` are validation errors, including false branches;
no permission or cached approval can allow them. The error is
`lifecycle/not-allowed/shell`, also when a `proxy` overlay installed the action.

After composition, Claudine walks every reachable lifecycle stack in the effective frontmatter and discovers its `shell` actions — short-form `shell: "…"`, long-form `shell: { command: "…" }`, and call `shell('…')` actions, in every `then` and `else` body, across `start`, `success`, `blocked`, `failure`, `finalize`, and `loop` — and the commands of every `set` value written as a whole-value `$( … )`. Resolved-byte approval fixes early-binding bytes; shape approval retains the template and validator for execution; see [Reading a Command's Result](flow-control/lifecycle.md#reading-a-commands-result).

These commands flow through the same `resolve_shell_approvals` function and the same shared approval cache. Any command already approved in phase 1 is a cache hit. Only genuinely new commands trigger additional prompts.

A lifecycle command with a placeholder is also offered, and matched, by its shape, exactly like a document command. What approved it decides how it runs:

| Approved by | The action runs |
|---|---|
| an `exact` rule, a cached decision for its bytes, a `prefix` rule, or the exact, prefix, or once choice | the bytes pre-flight resolved, through the system shell, as before |
| a `template` rule, a cached decision for its shape, or the "command shape" choice | its template: each placeholder is read when the action executes, checked against its declared type, and passed as one argument to a program started directly |

```yaml
---
target: src
start:
  - shell: "git add {{ target }}"
---
```

With `template git add {{ string }}` in your `permissions.shell-commands`, the action runs `git` with the two arguments `add` and whatever `target` holds when `start` fires, even if an earlier action in the same event changed it, and even if it holds a space or a `;`. With `exact git add src` instead, it runs the pre-flight bytes `git add src`. An exact approval wins when both match. A quoted empty word stays in the bytes: with `commit_message: ""`, `git commit -m "{{ commit_message }}"` is shown and approved as `exact git commit -m ""` and passes `git` an empty argument; `exact git commit -m` approves only the unquoted `git commit -m {{ commit_message }}`.

Approved bytes run through the host's shell: `sh -c` on macOS, Linux, and WSL2, and `cmd.exe /D /C` on native Windows. The exact key is spelled with POSIX quoting either way, so `''` and `""` both appear in it as `""`. `cmd.exe` has no single quotes, though. On native Windows, `git commit -m ''` is approved as `exact git commit -m ""` but passes `git` the two characters `''` rather than an empty argument. Write an empty argument as `""` in a command that must behave the same on Windows; `sh` and `cmd.exe` both pass it as an empty argument.

A value that inserts command syntax (`;`, a pipe, an unbalanced quote) leaves no readable bytes, so such a command can then be approved only by its shape.

A `shell` action written as a call, `shell('git add ' + target)`, is the exception to shape approval. Its command is an expression, resolved once here into bytes, and only the first row of the table covers it: a `template` rule or the "command shape" choice never does, because a string built with `+` has no argument boundaries to check. The action runs those bytes even if `target` changes before it runs. A call whose command reads a value that has none yet (`err`, `timing`, `current`, a sequence's `seq`, or a value a `when:` guard proves present only when its branch runs) is refused with `lifecycle/not-allowed/shell-call`; write it as `shell: "git add {{ target }}"` to approve it by shape. See [Lifecycle — `set` and `shell` calls](flow-control/lifecycle.md#set-and-shell-calls). See [Lifecycle → Shell actions approved by their shape](flow-control/lifecycle.md#shell-actions-approved-by-their-shape) for what a template-mode action reads and how it fails.

### Re-Audits: Handoffs, Retries, and Loop Iterations

An approval covers the bytes it was granted for, never a changed command. Every time a document is prepared again with different state, its commands are discovered again with that state and audited:

- **A `proxy` target** gets its own full audit, as if it were invoked directly.
- **A `retry` or `resume`** re-reads the document and audits its template commands with the attempt's state.
- **A loop iteration** audits the template commands and the lifecycle `shell` commands its own state produces (`loop.*`, carried values, lifecycle `set`). A command such as `::shell echo run-{{ n }}` is a new command on every iteration. Before the first iteration `loop` has no value, so a body command reading it is neither run nor audited until an iteration supplies one, and pre-flight does not report its placeholder as missing.

The approval handler is frozen after the first attempt, so these re-audits never prompt behind a running agent: a command already in the approval cache or pre-approved by the permissions passes, and a new one is refused with the same "requires approval" error pre-flight gives. The first loop iteration is the exception; nothing has launched yet, so it may still prompt. A `proxy` target reopens the approval window for its own commands.

An approval by shape is what lets a changing command pass a frozen re-audit:

```md
---
counter: 0
loop:
  until: "loop.count >= 3"
  action: increment(counter)
---
::shell record run-{{ loop.count }}
```

Approved as **this command shape** (`template record run-{{ string }}`), the command runs on all three iterations, receiving `run-1`, `run-2`, and `run-3` as one argument each, without another prompt. Approved as **this exact command** (`exact record run-1`), iteration 2 is refused, because `record run-2` is a new command. An exact approval never covers a shape, and a shape approval never covers other bytes.

In the passthrough wrapper path (`claudine claude`, `claudine codex`), the harness loop re-audits on every attempt by scanning the raw source text for directives, since there is no template composition step.

### Approval Policy

Every command is decided in the same order `md compose` uses, from the
`permissions` Claudine captured for the document at the start of the
invocation (see Darkmatter's [Permissions](../../../darkmatter/docs/topics/permissions.md)):

1. **The built-in blacklist refuses first.** Dangerous commands (`rm`, `dd`,
   `chmod`, …) are refused before anything else is consulted: no rule,
   cached decision, or "allow once" overrides it.
2. **An exclusion asks.** A `!` entry in `permissions.shell-commands` that
   matches the command removes its pre-approval, so it is asked about (or
   fails without a terminal). An exclusion never refuses on its own.
3. **An allow pre-approves.** A command is approved without asking when every
   segment of it is allowed by the user's rules, or by the repository's rules
   as both committed at `HEAD` and in the working copy.
4. **Otherwise it is asked about**: a decision already made in this run
   answers, else the [prompt](#user-prompt) decides when stdin and stderr
   are both terminals. Without a terminal the command is refused.

YOLO (`--yolo`, `-y`, `CLAUDINE_YOLO=true`, or `yolo: true`) takes no part in
this order. It asks the provider to skip its own tool permissions and never
approves a Claudine shell command; see
[YOLO and unattended runs](#yolo-and-unattended-runs).

```yaml
# ~/.darkmatter.yaml
permissions:
    shell-commands:
        - prefix git
        - "!exact git push --force-with-lease"
```

With this file, `git status` runs without a prompt, `git push
--force-with-lease` is asked about, and `git reset --hard` is refused by the
built-in blacklist whatever you answer.

The permissions are captured once per document: each document reads the
configuration of its own repository (a prompt in another repository gets that
repository's rules), and nothing reloads the file while a session runs.
**An invalid `permissions` block fails every command** that reaches a policy
decision with the configuration error (`config/invalid-value`); Claudine never
substitutes an empty or default policy. The built-in blacklist still refuses
first.

A document command with a placeholder is also matched by its shape. When no `exact` rule covers its bytes but a `template` rule covers its shape, the command is approved by that shape: an `exact` rule wins, then a `template` rule, then a `prefix` rule. Its bytes are still checked against the built-in blacklist, and a `!` entry matching them withholds the rule's approval. A document command (`::shell`, `::shell-block`, or a frontmatter `$( … )`) approved by its shape runs as a template: each placeholder is checked against its declared type and fills exactly one argument, the filled command meets the built-in blacklist and the `!` entries again before it starts, and its program must run without a shell. See Darkmatter's [Running a command as a template](../../../darkmatter/docs/inline/preflight-checks.md#running-a-command-as-a-template). A lifecycle `shell` action or `set` value approved by its shape runs as a template the same way (see [Phase 2](#phase-2-lifecycle-shell-commands)). Sequence task commands and container lifecycle commands use the same template validation. Late holes are checked at task entry and retained for dispatch, while ordinary holes read current task state at command entry. Structured task dispatch retains process-tree ownership, output capture, timeout, cancellation, and runaway guards.

A command whose value is produced later in the run has no bytes at pre-flight and is approved only by its shape: a `template` rule, `prefix` rules for each of its programs, or a decision for that shape. An `exact` rule or an earlier exact decision never covers it. Discovery reports such a command when its host declares the late root to Darkmatter (`ComposeOptions::with_deferred_shell_roots`); a sequence declares `seq.outputs`, `loop`, and `group` this way (see [Sequence Execution](#sequence-execution)).

### Shape Matching and Dispatch

Shapes match parsed argument positions, literals, chain operators, and ordered
redirections. Quoting and whitespace variants match; extra arguments or moved
holes do not. Only bare properties (`out`, `fm.out`) inherit the owning
document's effective schema declaration. Expressions and untyped properties
use `string`. A `string` rule covers every declaration while retaining its
validator; a narrower string-like rule covers only declarations within that
type. For example, `alphanumeric(allow-slashes)` covers `alphanumeric`, while
`alphanumeric` does not cover `string` or a numeric declaration. Numeric and
union declarations disclose `string (validated as …)` and persist `string`.
See Darkmatter's [policy format](../../../darkmatter/docs/inline/preflight-checks.md#file-format)
for canonical syntax, escaping, and rejected rule lines.

Template dispatch permits fixed program words, arguments, `&&`/`||`, and the
four curated redirections. Pipes, semicolons, background execution,
append/input redirects, and variable programs or redirect targets are refused,
even with prefix or once approval. Special characters inside values remain
data. The built-in blacklist outranks every approval.

### User Prompt

Any command not already pre-approved or decided in this run is presented to the user one at a time, when stdin and stderr are both terminals. Claudine installs Darkmatter's `md` prompt, so the two look and behave the same (see Darkmatter's [Interactive Approval](../../../darkmatter/docs/inline/preflight-checks.md#interactive-approval)). The user sees the source file and line, the command, and a numbered list of only the choices that command is eligible for:

| Choice | Listed when | Saves |
|--------|-------------|-------|
| **Allow this exact command** | resolved-byte approval is eligible and every value is known at pre-flight | `exact <resolved command>` to your `permissions.shell-commands` |
| **Allow this command shape** | the command has a placeholder and valid template grammar | `template <shape>` to your `permissions.shell-commands` |
| **Allow this program with any arguments** | every program word is fixed | `prefix <program>` for each distinct program of the chain, all listed in the prompt |
| **Allow once** | always | nothing; this session only (for a command with no exact choice, its shape for this session) |
| **Deny for this run** | always | nothing; the session aborts, and the command is asked about again next time |

The "always allow" choices save to the user scope: `~/.darkmatter.yaml`, or
the file its `permissions` reference names (`~/.claudine/config.yaml` once
Claudine is set up). They never edit a repository's file. The rule also
applies to the rest of this run. There is no permanent deny: to keep a
command from running without a prompt, add a `!` entry yourself.

If an authored program contains a placeholder, such as `{{ tool }} probe` or
`git --version && {{ tool }} probe`, an eligible first-task or standalone
lifecycle command offers exact, once, and deny only. It cannot
save an unrestricted program rule, even when the program resolves to a known
executable. Fixed programs with argument placeholders retain program approval.

A document command with a placeholder shows each placeholder as `{{ name: type }}`, plus its resolved bytes when they are known:

```text
  Command:  just clean --out {{ out: string }}/build
  Resolved: just clean --out dist/build
```

Choosing **Allow this command shape** for it saves `template just clean --out {{ string }}/build`. A placeholder whose declared type is not string-like is saved as `string` and the prompt says so: `{{ count: string (validated as number) }}`. A command whose value is produced later in the run has no `Resolved:` line and no exact choice; its unknown value is never shown as an empty string. A number that names no listed choice is refused and the prompt is asked again, and a choice a request did not offer is treated as a denial.

Without a terminal there is no prompt: an unapproved command fails pre-flight as `shell/not-approved/non-interactive` ("The shell command `…` needs approval, and this run could not ask for it, so the command did not run."), and nothing is written or launched.

If the user denies any command, Claudine stops. No provider session is started. The error message states exactly which command was denied and confirms that nothing was executed.

A rule that cannot be saved (the file changed shape, a `!` entry still matches the command, there is no home, or the write failed) still approves this run, and Claudine warns with `system/file/not-writable` naming the file and the reason.

### YOLO and unattended runs

Two separate permission checks are at work when Claudine runs a document. The
provider (Claude Code, Codex, Goose, …) asks before its agent uses a tool
during the session. Claudine asks before it runs a shell command the document
contains. YOLO addresses only the provider's check:

| Setting | Requests provider permission bypass | Grants Claudine shell approval |
| --- | --- | --- |
| `--yolo` or `-y` | Yes, for the invocation's provider launches | No |
| `CLAUDINE_YOLO=true` | Yes, for the invocation's provider launches | No |
| `yolo: true` | Yes, for a launch from that document and from the documents it calls | No |

```mermaid
flowchart LR
    Y["--yolo, -y, CLAUDINE_YOLO=true, yolo: true"] --> P["provider launch:<br/>native permission bypass"]
    C["::shell, $( … ), lifecycle shell and set,<br/>sequence shell: tasks and sources"] --> A["approval policy:<br/>blacklist, exclusions, rules,<br/>decisions, prompt"]
```

Every Claudine shell command therefore goes through the
[approval policy](#approval-policy) whether or not YOLO is on. The provider's
own support is unchanged: where a provider or session mode has no bypass, YOLO
does nothing there, and the run still reports whether the provider received
it. A sequence made only of `shell:` tasks launches no provider, so YOLO has no
effect on it. Frontmatter `yolo: true` passes down to the documents a document
calls; see [Provider auto-approval with `yolo`](composition.md#provider-auto-approval-with-yolo).

#### Preparing an unattended run

A run with no terminal on stdin and stderr (CI, a scheduled job, a script)
cannot ask, so every command it reaches must already be approved. There are
two ways to get there:

1. **Approve on a terminal first.** Run the document interactively once and,
   for each command, choose a saved approval such as **Allow this exact
   command** or **Allow this command shape** (see [User Prompt](#user-prompt)).
   **Allow once** lasts only for that run.
2. **Write the rules yourself.** Add them to the user configuration:
   `~/.darkmatter.yaml` when it holds the `permissions` mapping, or the file it
   points to, typically `~/.claudine/config.yaml` after Claudine setup (see
   [Darkmatter's permissions](configuration.md#darkmatters-permissions)).

This sequence asks for the provider bypass and runs one shell task:

```yaml
# sequence.yaml
kind: sequence
yolo: true
sequence:
    - name: version
      shell: "git --version"
```

Run outside any repository with no saved rules, `claudine sequence
sequence.yaml </dev/null` fails before the task starts with
`shell/not-approved/non-interactive`, and so do the same command with `--yolo`
and with `CLAUDINE_YOLO=true`. With this rule saved, all three run the task:

```yaml
permissions:
    shell-commands:
        - exact git --version
```

Choose the rule for what the run actually reaches:

- **A command whose values change** needs a rule that covers its shape. A
  later sequence task whose command has a placeholder is approved only by its
  shape, so it may need a `template` rule even when today's text matches an
  `exact` rule (see [The first task and later tasks](#the-first-task-and-later-tasks)).
- **A matching `!` exclusion** removes the rule's approval, so that command
  still needs a decision, which an unattended run cannot give.
- **A repository rule** counts only when the document's repository allows the
  command both in its committed configuration and in the working copy.

A sequence's known commands, including those of nested sequences, group
members, referenced prompt documents, and every branch of their lifecycle
events, are approved before its first task starts. A command found after that
(a target a task resolves at its turn, or a list a nested source produces)
uses only the approvals already recorded: one they do not cover is refused
with `shell/failed` and `err.detail.reason == 'approval_closed'` before it or
its task's `initialize` runs, even on a terminal. A refused command never runs,
and neither does the provider launch that depended on it.

### Shared Approval Cache

The approval cache is an in-memory `HashMap<ApprovalKey, CachedApprovalDecision>` wrapped in `Arc<Mutex<...>>`. Each key records its execution mode (the command's resolved bytes, or a template shape with its placeholder types), so a decision for bytes never answers for a shape and a shape with a different placeholder type is a different key. A decision is one of this run's and answers for every document of the invocation. It serves three purposes:

1. **Cross-phase deduplication**: A command approved during template discovery (phase 1) is not re-prompted during harness discovery (phase 2).
2. **Cross-step reuse for sequences**: The sequence orchestrator builds a fresh `ShellApprovalOptions` per step but clones the same `Arc` cache into each one. An "allow once" approval from step 1 carries forward to step 5 without re-prompting.
3. **Freeze enforcement**: After pre-flight completes, composition modes remove the interactive approval handler from the `ShellApprovalOptions`. The cache remains, so previously approved commands still pass, but new uncached commands are denied without prompting. This enforces the contract that all shell approvals are resolved before the provider session starts.

## The Claudine/Darkmatter Boundary

Claudine and Darkmatter each have shell approval infrastructure, but they serve different roles during pre-flight:

**Darkmatter's role is discovery.** It knows how to walk the document graph — following transclusions, resolving interpolation, parsing `::shell` directives, and scanning top-level frontmatter values for `$(...)` shell expressions. It exposes a function (`collect_shell_commands`) that returns every shell command in the document tree. It does not check any policy files or make any approval decisions during this call.

**Claudine's role is authorization.** It takes the list from Darkmatter, combines it with commands from the harness, decides everything with Darkmatter's evaluated permissions (the same rules `md` applies), and prompts the user for anything that is missing.

**During composition**, Darkmatter receives the pre-approved set (`ShellPreApprovals`: resolved bytes and template shapes) instead of making another policy or interactive approval decision. Each command must first prove membership: its resolved bytes are in the exact set, or its authored shape is in the template set. Execution never adds newly filled bytes to that set. A template member still validates every value, checks the filled chain against the built-in blacklist and the `!` entries, and verifies every direct target before dispatch or result-cache reuse. Pre-approval supplies authorization, not an exemption from runtime checks.

This separation ensures that:

- Claudine never needs to understand transclusion, interpolation, or the document graph
- Darkmatter never needs to understand the harness, interactive prompting, or session lifecycle
- There is exactly one place where shell approval decisions are made (Claudine)
- There is exactly one place where shell commands are discovered in templates (Darkmatter)

## Error Messages

Every shell failure is a classified event. Its message is written by the
event's template from typed facts, so the wording below is the same in the
terminal, in a JSON report, and in `err.message`. A lifecycle `failure`
handler does not read the message: it matches the code and the
`err.detail.reason` token, and reads the command from `err.detail.command`
(the command as authored, never with filled values).

| What happened | Code | `err.detail.reason` |
| --- | --- | --- |
| The user denied the command at the prompt | `shell/not-approved/rejected` | `denied` |
| The command is on the built-in list of dangerous commands | `shell/not-approved/rejected` | `blacklisted` |
| The command needs approval and there is no terminal to ask on | `shell/not-approved/non-interactive` | `approval_required` |
| A sequence command's text changed after it was approved | `shell/not-approved/non-interactive` | `approval_changed` |
| A sequence command first appeared after approval closed | `shell/failed` | `approval_closed` |
| A command could not be prepared from what was approved | `shell/failed` | `resolution_failed` |
| The command ran and exited with a failure status | `shell/failed` | `execution_failed` |
| The command's program was not found, or could not be started | `shell/failed` | `command_not_found`, `spawn_failed` |
| The command ran past its time limit | `shell/timed-out` | `timeout` |
| The command cannot be read, or its shape cannot be approved | `shell/malformed` | `parse_directive`, `template_grammar`, `template_target`, … |

The examples below show the message body. The terminal entry also has a title
(for example "Shell Command Was Denied") and the source line the command was
written on, which a handler reads as `err.location`. The full list of tokens
and facts is in
[Match shell, file, network, and internal failures](darkmatter/docs/errors/user-events.md#match-shell-file-network-and-internal-failures).

### Command Denied During Pre-Flight

The user chose to deny a command, or the command is one that can never be
approved. No provider session is started.

A denial (`shell/not-approved/rejected`, `reason: denied`):

```text
The shell command `git push --force` was denied when approval was asked for, so it did not run. Approve it on the next run, or remove the command.
```

A command on the built-in blacklist (`shell/not-approved/rejected`,
`reason: blacklisted`):

```text
The shell command `rm -rf /` is on the built-in list of dangerous commands, so it never runs. No setting or approval overrides that list; remove the command, or do the work another way.
```

### Command Needs Approval and Nothing Can Ask

Without a terminal there is no prompt, so an unapproved command stops
pre-flight (`shell/not-approved/non-interactive`, `reason: approval_required`):

```text
The shell command `sniff repo packages` needs approval, and this run could not ask for it, so the command did not run.

Run interactively to approve the command.
```

When the rules that would approve the command are known, the message lists
them instead of the last line, and `err.detail.suggested_rules` holds the same
alternatives:

```text
To approve it ahead of the run, add the rules of one of these alternatives to `permissions.shell-commands` in `/home/dev/.darkmatter.yaml`:

- `exact sniff repo packages`
- `prefix sniff`
```

When the run asked for the provider's permission bypass and the refusal comes
from a check that already knows that request (a document's own preflight and
lifecycle audit before its provider launches), the error also carries
`err.detail.provider_bypass_requested: true`, and the message adds a line
after the first:

```text
The shell command `sniff repo packages` needs approval, and this run could not ask for it, so the command did not run.

YOLO applies to the provider's tool permissions. Claudine requires separate approval for this command.
```

The remedy that follows is unchanged. A refusal made before the launch is
known, such as a sequence's audit of its whole task graph or its root shell
source, keeps the ordinary guidance and has no `provider_bypass_requested`,
even when YOLO was requested. Every other refusal (a denial, the blacklist,
`approval_changed`, `approval_closed`, a dry run) also keeps its own guidance.
The field is optional, so a handler that matches the code and reason works
either way; see [Handling a missing approval](#handling-a-missing-approval).

### Command Not Pre-Approved at Runtime

A shell command met during composition or harness execution did not belong to
the pre-approved set. The run refuses the command rather than granting new
approval during execution.

It is always a hard failure of the composition: nothing absorbs it. A `when_error` fallback applies only to a command that ran and failed, a transcluded partial that fails for this reason is not replaced by a "could not transclude" notice, an `as_markdown(…) || fallback` does not fall back, and a lifecycle `no_error` does not suppress it.

There are three cases, and each has its own token.

A sequence command whose text is no longer the text that was approved
(`shell/not-approved/non-interactive`, `reason: approval_changed`). The
approved and current text are `err.detail.approved` and `err.detail.resolved`,
and `err.detail.changed` lists the values that differ:

```text
The shell command `deploy --env $TARGET` was approved before the run as `deploy --env staging`, but it now reads `deploy --env production`. An approval covers only the exact text that was approved, so the command did not run. Write the command so that its text is fixed before the run.

These values changed since the approval:

- `TARGET`
```

A sequence command that first appears after approval closed (`shell/failed`,
`reason: approval_closed`):

```text
The shell command `sniff repo packages` first appeared after sequence approval closed, so no approval covers it and it did not run. Shell commands are approved once, before the first task; write the command where it can be read before the run.
```

Any other command that composition reaches without finding it in the
pre-approved set, because discovery did not see it or its bytes are not the
bytes that were approved. It is reported as `internal/bug`, which has no
`reason`: `err.detail.invariant` is `shell_not_pre_approved` and
`err.detail.command` is the command.

```text
Claudine reached a state it should never reach: its `shell_not_pre_approved` check failed during `shell`. This is a defect in the tool, not in your document.

It concerns the command `sniff repo packages`.

Report it to the maintainers with the command and input that produced it and the name of the check above. Running again with the same input is likely to fail the same way.
```

### Command Execution Failure

A pre-approved command was executed but failed.

A non-zero exit (`shell/failed`, `reason: execution_failed`). The status is
`err.detail.exit_code`, and what the command wrote to stderr is quoted in
`err.detail.stderr`:

```text
The shell command `sniff repo packages` ran and exited with status 2.

The command wrote to stderr: error: not inside a repository

Run the command yourself to see why it fails, then correct it or the values it reads.
```

A timeout (`shell/timed-out`, `reason: timeout`). The limit is
`err.detail.timeout_ms`:

```text
The shell command `sniff repo packages` was still running after its time limit of 10000 ms, so it was stopped and its output was not used.

Make the command finish sooner, or raise its time limit.
```

A program that is not installed (`shell/failed`, `reason: command_not_found`):

```text
The shell command `sniff repo packages` names a program that was not found, so nothing ran. Install the program, or correct the command.
```

### Handling a Shell Failure

Match the code and the token, never the message text:

```yaml
failure:
  - when: "err.code == 'shell/failed' && err.detail.reason == 'execution_failed'"
    warn: "`{{ err.detail.command }}` exited with status {{ err.detail.exit_code }}"
  - when: "err.code == 'shell/timed-out'"
    warn: "`{{ err.detail.command }}` ran past {{ err.detail.timeout_ms }} ms"
  - when: "err.type == 'shell' && err.subtype == 'not-approved'"
    warn: "`{{ err.detail.command }}` was not approved ({{ err.detail.reason }})"
```

#### Handling a missing approval

A command that needed approval with nobody to ask is
`shell/not-approved/non-interactive` with reason `approval_required`, whether
or not YOLO was requested. Match those two and read the command from
`err.detail.command`:

```yaml
failure:
    - when: "err.code == 'shell/not-approved/non-interactive' && err.detail.reason == 'approval_required'"
      warn: "Review shell approval for {{ err.detail.command }} before running again."
```

Where the refusal arrives depends on where the command is:

- **The document's own command.** Preflight refuses it before any provider
  launches, so the document's `blocked` handler receives it (see
  [Which event a failure selects](flow-control/lifecycle.md#which-event-a-failure-selects)).
  Put the same entry under `blocked:` to handle it there.
- **A command in a document this one calls** (a sequence task's prompt, a
  nested sequence, a `prep` target). The call fails, and the caller's
  `failure` handler receives the refusal with the same `err.code` and
  `err.detail`, so the selector above matches there too.

Add `&& err.detail.provider_bypass_requested == true` to treat a refusal
differently when the check that made it knew the run asked for YOLO. That
selector misses a YOLO run refused before its launch settings were known
(see [Command needs approval and nothing can ask](#command-needs-approval-and-nothing-can-ask)),
so do not read the field's absence as "YOLO was off".

## Interaction with Existing Features

### Saved Approvals

The pre-flight reads the same `permissions.shell-commands` that `md` reads.
Commands the user approves with "this exact command", "this command shape", or
"this program with any arguments" are saved to the user's
`permissions.shell-commands`, so they will not require approval again in
future sessions. The old `.darkmatter-shell-whitelist` and
`.darkmatter-shell-blacklist` files are migrated into the configuration once
and are no longer read; a whitelist or blacklist beside a document never was
part of the configuration and is ignored.

### Non-Interactive Sessions

Pre-flight is especially important for non-interactive sessions where there is no terminal available for mid-session prompts. But it runs on all wrapper commands — including interactive sessions started with a prompt — because the shell commands in the template and lifecycle stacks execute before the interactive session begins. A run with no terminal must have its commands approved ahead of time; `--yolo` does not stand in for that (see [Preparing an unattended run](#preparing-an-unattended-run)).

### Lifecycle Shell Actions

Shell actions declared anywhere in the lifecycle stacks (short-form `shell: "…"`, long-form `shell: { command: "…" }`, and call `shell('…')` actions, in either branch of a `when` guard) are included in the pre-flight scan. This means all shell commands across the entire session lifecycle are authorized upfront, not just those in the template.

### Sequence Execution

When running `claudine sequence <file>`, static preflight walks the task graph,
referenced prompt documents, transclusions, and both branches of lifecycle
stacks before any task or provider starts. It resolves approval-time inputs,
records each authored site's position and schema, and approves bytes or shapes
under one shared approval cache. Discovery performs no shell work. A bad
template, missing approval-time value, or denied approval aborts before step 1.

#### Checking agents throughout the sequence

Claudine follows explicit and generic prompt calls, nested sequences,
inline and referenced groups and their legs, group catalog entries, and
referenced tasks. It uses the same defined values and `default-values`
that each call receives. A cycle reports the chain of active references.
Reusing the same file in a later branch is allowed.

A task without a statically known agent can rely on its own or an
ancestor's `initialize` stack or on an earlier sequential
`side_effect: {set: {agent: claude}}`. The assignment must supply a usable
agent. A later assignment or a parallel sibling's write cannot supply it.
Because the eligible action can be skipped, this produces
an `agent/missing` warning with `detail.certain: false`; the task checks the
value again at launch.

A file path such as `prompt: "{{ next_prompt }}"` is checked immediately
when the expression is known. If it depends on state available only at
launch, a dry run reports `dm.check.not_checked`. When that path also
has no known agent, it reports the same uncertain `agent/missing` warning.
Claudine checks the resolved target at the task's turn. A statically
missing agent on a reachable prompt opens review when a terminal is
available. Headless and `--silent` runs fail preflight on that missing
choice.

#### When preflight stops a sequence

A real run still stops at the first problem its preflight meets, in the same
order as always: the task graph and every file it names, the root's inputs,
providers, then shell approval. When it stops there, it also runs the
`--dry-run` check in the state it stopped in (your `key=value` values and
everything the root's `initialize` wrote) and prints every error and warning
that check proves, once, instead of the single error block:

```text
Sequence preflight found 2 errors and 0 warnings; no task ran

task one (sequence[0])

  ■ Error: Missing Parameter: topic (parameters/missing)
  ┃
  ┃ `topic` (string) is required and has no value. A non-interactive run fails
  ┃ here. Pass `topic=<value>` after the file, or give it a default.
  ┃
  ┃ needs.md

task two (sequence[1])

  ■ Error: Sequence Target Is Missing: ./missing.md (sequence/missing-file)
  ┃
  ┃ The `prompt:` reference `./missing.md` names no document. Create the
  ┃ document before a real run, or correct the reference.
  ┃
  ┃ seq.yaml
  ┃
  ┃ ▶     prompt: ./missing.md
  ┃               ^^^^^^^^^^^^
  ┃
  ┃ prompt: ./missing.md
  ┃ resolved to missing.md (relative to seq.yaml)
  ┃ failure: no-match

The run stopped at: <the message of the error the run returned>
```

One report pass reuses the observed source for each file. For example, when
two tasks select rows from the same JSON5 file, both can report a typo at
the same authored key. Each finding keeps its own task trail and the
coordinates come from one source index.

When `initialize` writes a value the schema refuses, the report names the
lifecycle `set` that supplied it. For example, if `set: {count: abc}`
writes to a property declared `number(required)`, the finding identifies
`count` and its supplier.

These are the points where preflight can refuse a run, in the order it
meets them, and what the report collects beside the failure:

| Where the run stops | Typical failure | Also reported |
|---|---|---|
| Sequence resolution and prompt loading | a `sequence:`, `task:`, `group:`, or `prompt:` file that does not exist or does not parse | every other task's references, keys, providers, and inputs |
| Task graph | an invalid group, a cycle, a task with two executables | the same, for every sibling task the walk can still reach |
| Transclusion discovery | a prompt's `::file` target is missing | the other prompts' references and inputs |
| Inputs | a required input with no value and no terminal to ask on | every other missing input, one entry each |
| Providers | a provider name that is unknown or not installed | the provider chain of every other task |

The report is taken only when the failure is a typed composition error and
the passive check proves at least one error or warning. Only errors and
warnings are kept: a check that could not run is left out rather than
guessed at. Because
the check runs in the state the run stopped in, an input the root's
`initialize` already wrote is not reported missing, and one it did not write
(its `set` sat in a branch the stack did not take) is reported missing like
any other: nothing the stack could have written is left for launch.

The last line names the failure the run returned; it is left out when one of
the entries already says exactly that. That failure, not the
report's first entry, is what the root's `blocked`, `failure`, and `finalize`
handlers see in `err.*`, so a `when:` clause written against it keeps
matching. A retry reruns preflight under the first attempt's approvals, and
only the failure the run finally ends with is printed. If the check finds no
error or warning, the failure prints as an ordinary error block.

A problem a task meets only at its own turn (a later prompt that composes to
nothing because an earlier task has not yet written the file it reads) is not
moved to preflight: earlier tasks and `initialize` can still make it right.
Run `claudine sequence <file> --dry-run` to see those up front.

#### Warnings before the first task

When preflight passes, the run prints, once and before the first task, the
warnings no earlier stage shows: near-miss keys in the sequence and the files
it reads (`wth:` beside `prompt:`), and a step's own `agent:` or `model:`,
which the task reads as data rather than as its provider. Inputs and providers
are settled by then, so no warning here waits on an answer you already gave.
A `--silent` run does not print them.

A step with `wth: {}` beside `prompt:` gets the same spelling advice inline
or in a referenced list. The report names the file and key to edit. If
`sequence: "./steps.yaml -> rows"` selects a list, the check reports keys
from `rows`. When `map(wth, with)` uses the original spelling to supply
`with:`, the check keeps that input spelling out of its rename advice.

At its turn, each task captures its environment and re-reads its document;
composition is just in time. Filled commands and prior composed output are
not reusable authorization. The runtime must prove membership in the upfront
approval set before executing the current bytes or filling the current shape.

#### One syntax collection per shell site

Static analysis of a sequence shell site (`SequencePreflight::prepare_site`) scans and parses the command's `{{ … }}` placeholders **once**. Darkmatter's `PreparedInterpolation` keeps every occurrence in source order — its byte range, trimmed expression text, and either the spanned syntax or the located parse failure. Every static check then reads that one collection instead of parsing the text again: the approval diagnostics, the target-identity scan, the template grammar, hole typing, late-root classification, and the guard (presence) lookups. A repeated `{{ name }}` is parsed twice because it is two occurrences; the collection is keyed by position, never by text.

```yaml
shell: "tool {{ name }} --label {{ name }}-{{ seq.outputs[0] }}"
# three occurrences -> three parses, however many checks read them
```

The collection lives on the `prepare_site` stack and is dropped when it returns. It is never stored in a template, candidate, approval record, or cache, so it cannot make a value stale: approval-time resolution, runtime fills, and presence evaluation still evaluate the authored text fresh each time. Malformed syntax is retained rather than reported early; it suppresses the approval-diagnostics result as before, while valid reads beside it are still checked for target identity and late roots.

A `set` value is a wrapper (`$( … )` plus an optional suffix). Extraction (`authored_shell_command`) finds the inner command and its byte range inside the value without parsing a template. Approval diagnostics and target identity read the whole raw value; the grammar, typing, and late-root checks read only the command's range, and a view translates each occurrence's coordinates into that range.

```mermaid
flowchart LR
    A[raw command or set value] --> B[extract inner command range]
    A --> C[PreparedInterpolation: parse each occurrence once]
    C --> D[raw view: diagnostics, target identity, fallback holes, presence]
    C --> E[command view: grammar, hole types, late roots]
    D --> F[approval-time resolution: evaluated fresh]
    E --> F
```

The text entry points (`approval_diagnostics`, `first_target_identity_root`, `parse_authored`, `project_types`, `late_roots_of`, `placeholder_guard`, `authored_shell_template`) remain for callers outside sequence preparation; each builds its own parse and shares the analysis body with its parsed counterpart (`…_prepared`, `…_expr`). Frontmatter `set` guard checks and the container, prompt, and discovery paths that bypass `prepare_site` still use the text forms.

#### The first task and later tasks

Upfront graph approval includes every task's `shell:` commands, container lifecycle `shell` actions and shell-valued `set` actions (in every branch), and the commands of every document a `prompt:` task names. How a command with a placeholder is approved depends on where its task sits:

- **The first task** — the root sequence's first task, every leg of a first-task group, or the first child recursively through first-task nested sequences — has known values resolved to bytes. Commands with valid placeholders, including task `shell:` and lifecycle `shell` or shell-valued `set` actions, offer both exact and shape approval. Exact rules retain priority; a saved shape or shape choice selects template execution. A value the document derives from its other values (`greeting: "hi {{ name }}"`) is resolved as the document prepares it (`hi ada`); one that could still change before the command runs, because it reads `env`, a `$( … )` value, `agent`/`model`, or a key a runtime `set` writes, makes its command approved by shape and filled when it runs.
- **Every later task** has each command with a placeholder approved only by its typed shape, even when its values are known now, because an earlier task may change them. "Allow this exact command" is not offered, and an `exact` rule for today's bytes does not cover it. A later command with no placeholder is approved as its literal bytes.

Known first-task lifecycle `shell` commands in referenced prompt documents retain the system shell grammar, including a configured executable (`{{ tool }} probe`) or a semicolon chain (`tool {{ out }}; tool tail` on POSIX). They can use exact approval even when no template shape exists. Later tasks and commands that read late values must satisfy template grammar. Existing restrictions on interpolated executables in document directives and shell-valued `set` still apply.

Position is static: a task that runs first only because the tasks before it were skipped, retried, or resumed past is still a later task.

```yaml
---
$schema:
    out: string -> the build directory
sequence:
    - name: build
      shell: "just build --out {{ out }}"          # approved as `just build --out dist`
    - name: clean
      shell: "just clean --out {{ out }}/build"    # approved as `just clean --out {{ string }}/build`
---
```

Run with `out=dist`, a `permissions.shell-commands` holding `exact just clean --out dist/build` does not approve `clean`: without a terminal, pre-flight fails naming `just clean --out {{ out }}/build` before `build` runs. `template just clean --out {{ string }}/build` approves it without asking.

#### Which document types a placeholder

A shape names a type for each placeholder, and that type comes from one
`$schema`: the one at the top of the **sequence document the command is
written in**. It does not matter how deep the command sits inside that
document, or which document started the run.

Here the root runs one command, then a second sequence document:

```yaml
# root.yaml, run as: claudine sequence root.yaml input=notes.md
kind: sequence
$schema:
    input: string(required)
sequence:
    - name: first
      shell: "echo first"
    - name: nested
      sequence: ./nested.yaml
```

```yaml
# nested.yaml
kind: sequence
$schema:
    input: file(required) -> any existing file
sequence:
    - name: inline
      sequence:
          - name: inner
            shell: "echo inner {{ input }}"
```

`inner` is written in `nested.yaml`, so `{{ input }}` takes that document's
`file` declaration, although the root calls the same value a `string` and
`inner` sits in an inline list two levels down. It is a later task, so it is
approved by its shape, and either of these rules approves it without asking:

```yaml
# ~/.darkmatter.yaml
permissions:
    shell-commands:
        - exact echo first
        - template echo inner {{ file }}      # the declared type
        # - template echo inner {{ string }}  # broader, and also covers it
```

The broad `string` rule does not loosen the check. Under either rule the run
records the command's own shape, `echo inner {{ file }}`, and the value is
validated as a file when `inner` runs: it reaches `echo` as one argument, the
path of `notes.md` from the repository root (`notes.md` when you run the
command there). Write `{{ absolute(input) }}` for a command that needs the
absolute path.

The document that owns a command is decided by where the command's text is
written:

| Where the command is written | Its placeholders are typed by |
| --- | --- |
| a task in a sequence document's `sequence:` list, an inline `sequence: [ … ]` or inline `group:` inside it at any depth, or one of those containers' lifecycle events | that sequence document's `$schema` |
| a row selected as data (`sequence: ./rows.yaml -> rows`) | the `$schema` of the document holding the `sequence:` key; a `$schema` in the data file checks the rows and types no command |
| a whole sequence document a task names (`sequence: ./nested.yaml`), also when the root's own `sequence:` names it | the named document's `$schema` |
| a `kind: task` file, a group file (`group: ./legs.yaml`), or a catalog group (`name@catalog.yaml`) | nothing: every placeholder is `string` |

A file in the last row can be used from several sequence documents, so no one
of them types it. Approve its commands with `string` shapes.

A `$schema` written beside an inline `sequence: [ … ]` has a different job. It
checks the values that inline sequence receives, at its turn, and decides which
of them are `isolated`. It never changes how a command is approved: the
commands inside are still typed by the document's top-level `$schema`.

```yaml
# nested.yaml
kind: sequence
$schema:
    input: file(required)             # types {{ input }} in every command below
sequence:
    - name: inline
      $schema:
          input: string(required)     # checks the value `inline` receives; types no command
      sequence:
          - name: inner
            shell: "echo inner {{ input }}"   # still `echo inner {{ file }}`
```

**The same type on every read.** Claudine reads a container's file again when
the container starts (see [Sequences](./flow-control/sequences.md#phase-2--just-in-time-composition)).
That read types each command with the same rule and the document's current
`$schema`, and it can only refuse: it never approves anything new. Each
command it finds must already be covered by an approval recorded before the
first task. Which approval that is depends on where the command sits (see
[The first task and later tasks](#the-first-task-and-later-tasks)): a later
task's command, and any command reading a late value, is covered only by its
shape; a first-task command that was approved as its exact resolved text stays
covered by that exact approval and needs no shape rule.

```mermaid
flowchart TD
    A[container starts:<br/>read its file again] --> B[type each command from<br/>its sequence document's $schema]
    B --> C{covered by an approval recorded<br/>before the first task:<br/>its shape, or a first-task<br/>command's exact text?}
    C -- yes --> D[container runs]
    C -- no --> E[shell/failed, approval_closed:<br/>the container never starts]
```

An unchanged document therefore always passes. A document that an earlier task
edited is refused when the edit adds a command, changes a command's text,
or, for a command approved by its shape, changes a declaration so that the
same text has a new shape: with `inner` approved as `echo inner {{ file }}`,
rewriting `nested.yaml` to declare `input: string(required)` makes it
`echo inner {{ string }}`, which nobody approved. The refusal is
`shell/failed` with `err.detail.reason == 'approval_closed'`, raised before
the container's `start` event or any of its tasks (see
[Handling a Shell Failure](#handling-a-shell-failure)).

**Which values a prompt document is read with.** Discovery composes each
prompt task's document with the values the task composes with: the task's
`with:`, then your setters (`key=value`, `--set`), which replace a `with:`
entry of the same key, then every write the root's `initialize` made. So the
command approved is the command that runs:

```yaml
# s.yaml, run as: claudine sequence s.yaml word=final
sequence:
    - name: review
      prompt: review.md          # holds `::shell echo {{ word }}`
      with: { word: draft }      # replaced: pre-flight approves `echo final`
```

A retried root approves against the values its first attempt approved under.

**Late values.** A placeholder reading a value an earlier step produces — `seq.outputs`, `loop`, or, inside a group, `group` — is late. It is not read at pre-flight, and its command is approved only by its shape, in any task (a `group.*` reader is a template even in a first group). Deferral follows step values and task `with` values derived from a late root: with `latest: "{{ last(seq.outputs) }}"` in the sequence's frontmatter, `{{ latest }}` is late, not missing. A prompt task's document reads such a `with` value as late too; the task's other `with` values are read now and carried into the document's discovery. `err`, `timing`, and `current` are not late values: a sequence command reading one is refused (`SequenceShellLateBinding`), even beside a late root, and so is `group` outside a group.

```mermaid
flowchart TD
    A[sequence command] --> B{placeholder?}
    B -- no --> C[approve its literal bytes]
    B -- yes --> D{reads err, timing,<br/>or current?}
    D -- yes --> E[refused at pre-flight]
    D -- no --> F{any non-late value<br/>is null?}
    F -- yes --> G[missing value:<br/>pre-flight fails before step 1]
    F -- no --> H{first task and<br/>no late value?}
    H -- yes --> I[approve resolved bytes;<br/>prompt documents also offer shape]
    H -- no --> J[approve typed shape]
    J --> K[task reached: prove membership]
    I --> P{selected execution mode}
    P -- shape --> K
    P -- bytes --> Q[task reached:<br/>verify approved bytes under task environment]
    C --> Q
    Q --> R[dispatch approved commands]
    K --> L[step-entry barrier:<br/>read and validate all late holes<br/>before dispatch]
    L --> M[task ready]
    M --> N[command entry:<br/>read ordinary holes from current state<br/>and retain checked late holes]
    N --> O[validate, check filled chain<br/>and direct targets, then dispatch]
```

**Missing values.** Every value a command reads that exists at pre-flight — the sequence's frontmatter, caller values (`key=value`, `--set`), step values, `ctx.*`, `env.*` — is checked in every task, later ones included: a `null` fails pre-flight before step 1, naming the command and the value, unless the task's `when:` proves that placeholder present. A late value is checked when its task is reached, before any of that task's commands run: a `null`, an array or object, or a value its type refuses fails the task with `SequenceShellLateValue`, which never shows the value. Effects of earlier steps stand. A group checks every member before any member command runs. A value the task's `when:` proves present is checked instead by its command once the guard has selected the task, so a member whose guard is false is skipped without failing that check. A prompt task's `with:` value written as one `{{ … }}` that its `when:` proves present, but that is missing at pre-flight, is late for the document.

Concurrent groups validate member commands at group entry and retain checked
late inputs for execution. Nested sequences and group lifecycle events are
included in transitive discovery. The late output root is `seq.outputs`;
container terminal-event placeholders and commands reading `group.*` require
templates, including in a first group. Approval remains closed across rereads,
retries, and proxy handoffs.

The sequence graph audits referenced lifecycle commands before the first task.
A referenced prompt task carries its sequence position into every lifecycle
`shell` and shell-valued `set`, including inactive branches in `blocked`,
`failure`, and `loop.gate`. For example, a later task's `start` action
`shell: "tool {{ out }}"` requires a template or prefix approval; an exact
rule for the current filled bytes does not authorize it. A value such as
`out: a b` reaches the program as one argument.

Before task setup, passive preparation checks deferred lifecycle values beside
the document's directives and frontmatter commands. Missing values and arrays
fail this boundary without running setup. The validated late values remain
frozen for lifecycle execution; ordinary values are filled when the action
runs. Group members retain their lexical `group` variables through this path.
